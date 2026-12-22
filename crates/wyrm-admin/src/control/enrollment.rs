//! Enrollment of brokers (ADR 0015): upstreams added at runtime, the CSR
//! to the upstream, the answers to a downstream that enrolls.

use super::*;
use wyrm_core::decode::{by_name, Record};

/// While an enrollment waits for Authorize, ask again this often.
const ENROLL_RETRY: Duration = Duration::from_secs(10);

/// After a refusal, this often; an unreachable endpoint doubles from 2 s
/// up to this.
const ENROLL_BACKOFF: Duration = Duration::from_secs(60);

/// Sites a downstream broker may name as relayed (`via`) in one request.
pub(super) const MAX_VIA: usize = 16;

/// A renewal the upstream site did not grant: ask again this often.
const RENEW_RETRY: Duration = Duration::from_secs(3600);

/// How often the broker's own certificates are checked for their end.
const OWN_CERT_CHECK: Duration = Duration::from_secs(3600);

/// A waiting request leaves quarantine when its broker has not asked again
/// for this long (it asks every 10 s): junk names cannot fill the 64 places.
const ENROLL_STALE_S: u64 = 600;

/// What polls of a waiting enrollment request look like, kept in memory so
/// that a broker asking every 10 s writes nothing: `(last seen, attempts,
/// requests with another key)`.
#[derive(Debug, Clone, Copy, Default)]
pub(super) struct EnrollSeen {
    pub(super) last: u64,
    pub(super) attempts: u64,
    pub(super) conflicts: u64,
}

/// One poll at `now`: the waiting key's poll keeps the request alive; one
/// with another key only counts.
pub(super) fn touch_seen(
    seen: &mut HashMap<String, EnrollSeen>,
    site: &str,
    now: u64,
    conflict: bool,
) -> EnrollSeen {
    let s = seen.entry(site.to_owned()).or_insert(EnrollSeen {
        last: now,
        ..Default::default()
    });
    if conflict {
        s.conflicts += 1;
    } else {
        s.last = now;
        s.attempts += 1;
    }
    *s
}

/// Sites whose request waits (not held) and was not asked again for `ttl`
/// seconds; a site without a record since this broker started counts from
/// `now` (it gets the whole time).
pub(super) fn stale_enrollments(
    reg: &Registry,
    seen: &mut HashMap<String, EnrollSeen>,
    now: u64,
    ttl: u64,
) -> Vec<String> {
    reg.enrollments
        .keys()
        .filter(|site| !reg.held.contains(&crate::registry::broker_cn(site)))
        .filter(|site| {
            let s = seen.entry((*site).clone()).or_insert(EnrollSeen {
                last: now,
                ..Default::default()
            });
            now.saturating_sub(s.last) > ttl
        })
        .cloned()
        .collect()
}

/// What an upstream site answered an enrollment request.
pub(super) enum Answer {
    Issued { cert: String, port: u16 },
    Pending,
    Refused(String),
}

/// Runtime upstream sites without our certificate ask for it (ADR 0015):
/// at once for a new or re-enabled one, every 10 s while it waits for
/// Authorize, every 60 s after a refusal. A certificate that ends within
/// 30 days is asked for again with the same key (security review D-1). The
/// status shows in `sys/upstream/<site>/status`. Once an hour the broker's
/// own certificates are checked too: one that is due rebuilds the broker,
/// which issues it again.
pub(super) async fn enroll_upstreams(ctl: Arc<Control>, ctx: LinkCtx) {
    let mut next: HashMap<String, std::time::Instant> = HashMap::new();
    let mut failures: HashMap<String, u32> = HashMap::new();
    let mut own_check = std::time::Instant::now() + OWN_CERT_CHECK;
    loop {
        if std::time::Instant::now() >= own_check {
            own_check = std::time::Instant::now() + OWN_CERT_CHECK;
            // a due certificate is issued here (key generation, fsync, the process-wide
            // issue lock): off the runtime's threads
            let c = Arc::clone(&ctl);
            let due = tokio::task::spawn_blocking(move || c.due_certificate())
                .await
                .unwrap_or_else(|e| {
                    warn!(error = %e, "the certificate check ended");
                    None
                });
            if let Some(name) = due {
                warn!(cert = %name, "certificate ends within 30 days: rebuilding to renew it");
                ctl.schedule_reload(Rebuild::Certificate, &name);
            }
        }
        let waiting: Vec<PeerDef> = ctl
            .registry()
            .peers
            .into_values()
            .filter(|p| {
                p.dir == PeerDir::Upstream
                    && p.enabled
                    && (p.cert_pem.is_empty() || secret::cert_due(&p.cert_pem))
                    && !p.enroll.is_empty()
            })
            .collect();
        next.retain(|site, _| waiting.iter().any(|p| &p.site == site));
        failures.retain(|site, _| waiting.iter().any(|p| &p.site == site));
        for def in waiting {
            let now = std::time::Instant::now();
            if next.get(&def.site).is_some_and(|t| *t > now) {
                continue;
            }
            let answer = ask_certificate(&ctl, &def).await;
            if answer.is_ok() {
                failures.remove(&def.site);
            }
            let (status, wait) = match answer {
                // asked to renew, and the upstream site answered with the old one (it does not
                // renew yet): ask again in an hour, keep the one we have
                Ok(Answer::Issued { cert, .. })
                    if !def.cert_pem.is_empty() && secret::cert_due(&cert) =>
                {
                    (
                        format!(
                            "certificate ends soon ({}); {} did not renew it",
                            cert_summary(&def.cert_pem),
                            def.site
                        ),
                        Some(RENEW_RETRY),
                    )
                }
                Ok(Answer::Issued { cert, port }) => {
                    let endpoint = match host_of(&def.enroll) {
                        Some(h) => format!("quic/{h}:{port}"),
                        None => continue,
                    };
                    let applied = ctl.apply(Op::SetPeerCert {
                        site: def.site.clone(),
                        endpoint,
                        cert_pem: cert.clone(),
                    });
                    if let Err(e) = applied {
                        // asked again at the next round: the certificate is not kept
                        error!(site = %def.site, error = %e, "the certificate from the upstream site is not stored");
                        continue;
                    }
                    if let Err(e) = ctl.secrets.remove_own(OwnSecret::PeerToken(&def.site)) {
                        // the token was single use: it is spent, but stays sealed in secrets.bin
                        error!(
                            site = %def.site,
                            error = %e,
                            "the used enrollment token is not removed from the secret store"
                        );
                        ctl.record(
                            "system",
                            AuditOp::PeerTokenKept,
                            &def.site,
                            Status::InternalError,
                            &format!("the used enrollment token stays sealed: {e}"),
                        );
                    }
                    let how = if def.cert_pem.is_empty() {
                        "issued"
                    } else {
                        "renewed"
                    };
                    ctl.record("system", AuditOp::PeerCert, &def.site, Status::Ok, how);
                    info!(site = %def.site, "certificate from the upstream site: connecting");
                    let k = format!("upstream/{}/certificate", def.site);
                    let _ = ctx
                        .update(&k, Value::Str(cert_summary(&cert)), Quality::Good, now_us())
                        .await;
                    ctl.schedule_reload(Rebuild::Upstream, &def.site);
                    ("issued".to_owned(), None)
                }
                Ok(Answer::Pending) => (
                    format!("pending authorization on {}", def.site),
                    Some(ENROLL_RETRY),
                ),
                Ok(Answer::Refused(why)) => (format!("refused: {why}"), Some(ENROLL_BACKOFF)),
                Err(e) => {
                    debug!(site = %def.site, "enrollment: {e}");
                    let n = failures.entry(def.site.clone()).or_default();
                    *n = n.saturating_add(1);
                    let wait = Duration::from_secs(1 << (*n).min(6)).min(ENROLL_BACKOFF);
                    (e.to_string(), Some(wait))
                }
            };
            let k = format!("upstream/{}/status", def.site);
            let _ = ctx
                .update(&k, Value::Str(status), Quality::Good, now_us())
                .await;
            match wait {
                Some(w) => next.insert(def.site.clone(), now + w),
                None => next.remove(&def.site),
            };
        }
        tokio::select! {
            _ = ctl.enroll_wake.notified() => next.clear(),
            _ = tokio::time::sleep(Duration::from_secs(1)) => {}
        }
    }
}

/// Requests whose broker stopped asking leave quarantine after 10 minutes
/// (as a DSA link that disconnects); held brokers stay.
pub(super) async fn expire_enrollments(ctl: Arc<Control>, ctx: LinkCtx) {
    loop {
        tokio::time::sleep(Duration::from_secs(60)).await;
        let reg = ctl.registry();
        if reg.enrollments.is_empty() {
            ctl.enroll_seen
                .lock()
                .unwrap_or_else(|p| p.into_inner())
                .clear();
            continue;
        }
        let stale = {
            let mut seen = ctl.enroll_seen.lock().unwrap_or_else(|p| p.into_inner());
            // nothing kept for a name that does not wait
            seen.retain(|site, _| reg.enrollments.contains_key(site));
            stale_enrollments(&reg, &mut seen, now_s(), ENROLL_STALE_S)
        };
        for site in stale {
            match ctl.apply(Op::DropEnrollment(site.clone())) {
                Ok(()) => {
                    ctl.enroll_seen
                        .lock()
                        .unwrap_or_else(|p| p.into_inner())
                        .remove(&site);
                    debug!(site = %site, "enrollment request expired");
                    let _ = ctx.remove_node(&format!("quarantine/{site}")).await;
                }
                Err(e) => {
                    // it stays in quarantine and is tried again at the next round
                    error!(site = %site, error = %e, "an expired enrollment request is not dropped");
                    ctl.record(
                        "system",
                        AuditOp::EnrollmentExpire,
                        &site,
                        Status::InternalError,
                        &format!("not dropped: {e}"),
                    );
                }
            }
        }
        // also shows the polls counted in memory since the last change
        let _ = refresh_quarantine(&ctx, &ctl).await;
    }
}

/// One enrollment request to an upstream site over its enrollment
/// endpoint (server-auth TLS with that site's CA, no client certificate):
/// its answer, or why there is none (unreachable, a bad answer).
async fn ask_certificate(ctl: &Control, def: &PeerDef) -> Result<Answer, EnrollError> {
    let sealed = ctl.secrets.own(OwnSecret::PeerKey(&def.site));
    let key = sealed
        .as_deref()
        .and_then(|k| std::str::from_utf8(k).ok())
        .ok_or(EnrollError::NoKey)?;
    let csr = secret::broker_csr(&ctl.cfg.site, key).map_err(EnrollError::Csr)?;
    let ca = ctl.peer_ca_path(&def.site);
    if let Some(dir) = ca.parent() {
        std::fs::create_dir_all(dir).map_err(EnrollError::CaFile)?;
    }
    std::fs::write(&ca, &def.ca_pem).map_err(EnrollError::CaFile)?;
    let mut zc = zenoh::Config::default();
    let tls = serde_json::json!({ "root_ca_certificate": ca, "enable_mtls": false });
    for (k, v) in [
        ("mode", r#""client""#.to_owned()),
        (
            "connect/endpoints",
            serde_json::json!([def.enroll]).to_string(),
        ),
        ("scouting/multicast/enabled", "false".to_owned()),
        ("connect/timeout_ms", "5000".to_owned()),
        ("transport/link/tls", tls.to_string()),
    ] {
        zc.insert_json5(k, &v).map_err(EnrollError::Config)?;
    }
    let session = zenoh::open(zc).await.map_err(|source| EnrollError::Open {
        enroll: def.enroll.clone(),
        source,
    })?;
    let mut request = BTreeMap::from([
        ("site".to_owned(), Value::Str(ctl.cfg.site.clone())),
        ("csr".to_owned(), Value::Str(csr)),
        (
            "via".to_owned(),
            Value::Array(
                ctl.peers()
                    .reachable()
                    .into_iter()
                    .map(Value::Str)
                    .collect(),
            ),
        ),
    ]);
    let token = ctl.secrets.own(OwnSecret::PeerToken(&def.site));
    if let Some(t) = token.as_deref().and_then(|t| std::str::from_utf8(t).ok()) {
        request.insert("token".to_owned(), Value::Str(t.to_owned()));
    }
    let client = wyrm_client::WyrmClient::new(session.clone()).with_timeout(Duration::from_secs(5));
    let answer = client
        .invoke_one(
            &format!("wy/{}/sys", def.site),
            "enroll",
            Value::Map(request),
        )
        .await;
    let _ = session.close().await;
    let answer = answer
        .map_err(EnrollError::Call)?
        .ok_or(EnrollError::NoAnswer)?;
    let mut r = Record::new(answer).map_err(EnrollError::BadAnswer)?;
    let status = r
        .req_with("status", by_name::<EnrollStatus>)
        .map_err(EnrollError::BadAnswer)?;
    match status {
        EnrollStatus::Pending => Ok(Answer::Pending),
        EnrollStatus::Refused => Ok(Answer::Refused(
            r.or("reason", String::new())
                .map_err(EnrollError::BadAnswer)?,
        )),
        EnrollStatus::Issued => {
            let cert: String = r
                .opt("certificate")
                .map_err(EnrollError::BadAnswer)?
                .ok_or(EnrollError::NoCertificate)?;
            check_issued_cert(&cert, &ctl.cfg.site, &def.key_sha256)?;
            let port = r
                .opt::<u16>("port")
                .map_err(EnrollError::BadAnswer)?
                .filter(|p| *p != 0)
                .ok_or(EnrollError::NoPort)?;
            Ok(Answer::Issued { cert, port })
        }
    }
}

wyrm_core::name_enum! {
    /// The `status` of an answer to `sys ▸ enroll`.
    enum EnrollStatus as "enroll status" {
        Pending => "pending",
        Refused => "refused",
        Issued => "issued",
    }
}

/// The sites a downstream broker says it relays, trimmed, without empty
/// names; `site` and each of them must be one segment.
pub(super) fn enroll_via(
    site: &str,
    via: Option<Vec<String>>,
) -> wyrm_link_sdk::Result<Vec<String>> {
    let via: Vec<String> = via
        .unwrap_or_default()
        .iter()
        .map(|v| v.trim().to_owned())
        .filter(|v| !v.is_empty())
        .collect();
    wyrm_core::keyspace::validate_segment(site)
        .map_err(|e| LinkError::invalid_parameter(format!("site: {e}")))?;
    // the request is anonymous: bounded before anything is kept (review ADM-2)
    if via.len() > MAX_VIA {
        return Err(LinkError::invalid_parameter(format!(
            "via: at most {MAX_VIA} sites"
        )));
    }
    for v in &via {
        wyrm_core::keyspace::validate_segment(v)
            .map_err(|e| LinkError::invalid_parameter(format!("via: {e}")))?;
    }
    Ok(via)
}

/// The answer to an enrollment that is refused: a refusal is an answer,
/// with its reason, for the asking broker.
fn enroll_refused(why: &str) -> wyrm_link_sdk::Result<Option<Value>> {
    Ok(Some(Value::Map(BTreeMap::from([
        (
            "status".to_owned(),
            Value::from(EnrollStatus::Refused.name()),
        ),
        ("reason".to_owned(), Value::from(why)),
    ]))))
}

/// The answer to an enrollment that is admitted: its certificate and the
/// port of `peers.listen`.
fn enroll_issued(cert: String, port: u16) -> wyrm_link_sdk::Result<Option<Value>> {
    Ok(Some(Value::Map(BTreeMap::from([
        (
            "status".to_owned(),
            Value::from(EnrollStatus::Issued.name()),
        ),
        ("certificate".to_owned(), Value::Str(cert)),
        ("port".to_owned(), Value::UInt(port.into())),
    ]))))
}

/// The answer to an enrollment that waits in quarantine.
fn enroll_pending() -> wyrm_link_sdk::Result<Option<Value>> {
    Ok(Some(Value::Map(BTreeMap::from([(
        "status".to_owned(),
        Value::from(EnrollStatus::Pending.name()),
    )]))))
}

impl Control {
    /// One more poll of the waiting request of `site` (in memory; only for
    /// a name that waits). A request with another key counts as a conflict
    /// and keeps nothing alive: it does not touch `last`.
    fn enroll_touch(&self, site: &str, conflict: bool) -> EnrollSeen {
        let mut seen = self.enroll_seen.lock().unwrap_or_else(|p| p.into_inner());
        touch_seen(&mut seen, site, now_s(), conflict)
    }

    /// Forget the polls of `site` (admitted, rejected, expired).
    pub(super) fn enroll_forget(&self, site: &str) {
        self.enroll_seen
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .remove(site);
    }

    pub(super) fn enroll_seen_of(&self, site: &str) -> Option<EnrollSeen> {
        self.enroll_seen
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .get(site)
            .copied()
    }
}

impl Admin {
    /// `sys/upstream ▸ Add Upstream Connection` (ADR 0015, as DSA's): that
    /// site's enrollment endpoint, its CA and an optional token. This broker
    /// makes its own key (sealed, it never leaves the site) and asks for its
    /// certificate in the background ([`enroll_upstreams`]).
    pub(super) async fn add_upstream(
        &self,
        a: AddUpstream,
        sub: &str,
    ) -> wyrm_link_sdk::Result<Option<Value>> {
        let (site, ca_pem) = (a.name.as_str(), a.ca.as_str());
        wyrm_core::keyspace::validate_segment(site)
            .map_err(|e| LinkError::invalid_parameter(format!("name: {e}")))?;
        self.check_new_site(site)?;
        if self.ctl.registry().issued_brokers.contains(site) {
            return Err(LinkError::invalid_parameter(format!(
                "site {site} was a downstream broker of ours: its certificate stays valid"
            )));
        }
        check_ca_pem(ca_pem).map_err(LinkError::from)?;
        let url = a.url.as_str();
        if !url.starts_with("quic/") || url.contains(['#', '?', ';']) || url.len() > 256 {
            return Err(LinkError::invalid_parameter(format!(
                "url {}: expected quic/<host>:<port> (its peers.enroll)",
                wyrm_core::named::shown(url)
            )));
        }
        // a pasted token: its type cut the white space, and one of white space
        // only is no token (`SecretLine`)
        let token = a.token.as_ref().and_then(|t| t.0.expose_str());
        let (enabled, allow_config) = (a.enabled, a.allow_config);
        let (key, key_sha256) =
            secret::new_broker_key().map_err(|e| LinkError::internal(e.to_string()))?;
        let store = peer_secret(site);
        let sealed = self
            .ctl
            .secrets
            .set_own(OwnSecret::PeerKey(site), key.as_bytes())
            .and_then(|_| match token {
                Some(t) => self
                    .ctl
                    .secrets
                    .set_own(OwnSecret::PeerToken(site), t.as_bytes()),
                None => Ok(()),
            });
        if let Err(e) = sealed {
            self.drop_peer_secrets(&store, site, "the upstream was not added");
            return Err(LinkError::internal(e.to_string()));
        }
        let def = PeerDef {
            site: site.to_owned(),
            dir: PeerDir::Upstream,
            endpoint: String::new(),
            ca_pem: format!("{ca_pem}\n"),
            enabled,
            created: now_s(),
            via: Vec::new(),
            cert_pem: String::new(),
            enroll: url.to_owned(),
            key_sha256,
            allow_config,
            allow_flow_config: false,
        };
        if let Err(e) = self.ctl.apply(Op::AddPeer(def.clone())) {
            self.drop_peer_secrets(&store, site, "the upstream was not added");
            return Err(rejected(e));
        }
        self.ctl.record(
            sub,
            AuditOp::PeerAdd,
            site,
            Status::Ok,
            &format!("upstream {url}"),
        );
        declare_upstream(&self.ctx, &Upstream::of(&def), true).await?;
        self.ctl.enroll_wake.notify_one();
        Ok(None)
    }

    /// Drop the sealed key and token of peer `site` (store `store`) after
    /// `why`. A failed save leaves them sealed in `secrets.bin`: logged and
    /// in the audit, never passed over.
    fn drop_peer_secrets(&self, store: &str, site: &str, why: &str) {
        if let Err(e) = self.ctl.secrets.drop_link(store) {
            error!(site, error = %e, "{why}, but its sealed key and token stay in the secret store");
            self.ctl.record(
                "system",
                AuditOp::PeerSecretsKept,
                site,
                Status::InternalError,
                &format!("{why}; its sealed key and token stay: {e}"),
            );
        }
    }

    /// A new peer site: not this broker, not a peer (either direction, from
    /// `wyrmd.json5` or the registry), not a site a peer relays.
    pub(super) fn check_new_site(&self, site: &str) -> wyrm_link_sdk::Result<()> {
        let all = self.ctl.peers();
        if site == self.ctl.cfg.site
            || self.ctl.registry().peers.contains_key(site)
            || all.upstream.iter().any(|u| u == site)
            || all.downstream.iter().any(|d| d == site)
            || all.reachable().iter().any(|r| r == site)
        {
            return Err(LinkError::invalid_parameter(format!(
                "site {site} is this broker, a peer or a site a peer relays"
            )));
        }
        Ok(())
    }

    /// The site is an upstream added at runtime; one from the config file is removed there.
    pub(super) fn runtime_upstream(&self, site: &str) -> wyrm_link_sdk::Result<()> {
        if !self
            .ctl
            .registry()
            .peers
            .get(site)
            .is_some_and(|d| d.dir == PeerDir::Upstream)
        {
            return Err(LinkError::not_supported(
                "not a runtime upstream peer; peers from wyrmd.json5 are removed there",
            ));
        }
        Ok(())
    }

    pub(super) async fn remove_upstream(
        &self,
        site: &str,
        sub: &str,
    ) -> wyrm_link_sdk::Result<Option<Value>> {
        self.runtime_upstream(site)?;
        self.ctl
            .apply(Op::RemovePeer(site.to_owned()))
            .map_err(rejected)?;
        self.drop_peer_secrets(&peer_secret(site), site, "the upstream was removed");
        // the registry entry is gone already: the files go after it, and one that
        // stays (our key for that upstream) is named in the log and the audit
        for ext in PeerFile::ALL.iter().copied() {
            self.ctl.remove_left(
                sub,
                AuditOp::PeerRemove,
                site,
                &self.ctl.peer_file(site, ext),
            );
        }
        self.ctl
            .record(sub, AuditOp::PeerRemove, site, Status::Ok, "upstream");
        self.ctx.remove_node(&format!("upstream/{site}")).await?;
        self.ctl.schedule_reload(Rebuild::Upstream, site);
        Ok(None)
    }

    /// The sites a downstream broker relays (`via`) are free here: none is
    /// this site, the broker itself, a peer or a site a peer relays.
    pub(super) fn via_free(&self, site: &str, via: &[String]) -> Result<(), ViaError> {
        let all = self.ctl.peers();
        for v in via {
            wyrm_core::keyspace::validate_segment(v).map_err(ViaError::Segment)?;
            if *v == self.ctl.cfg.site
                || *v == site
                || all.upstream.contains(v)
                || all.downstream.contains(v)
                || all.reachable().contains(v)
                || via.iter().filter(|x| *x == v).count() > 1
            {
                return Err(ViaError::Taken(v.clone()));
            }
        }
        Ok(())
    }

    /// `sys/~act/enroll` (ADR 0015, an open action: no ptok, the
    /// unverified-caller rate limit): a downstream broker asks for its
    /// certificate with `{site, csr, token, via}`. Answers `{status: issued,
    /// certificate, port}` or `{status: pending}`; a refusal is an error.
    pub(super) async fn enroll(&self, a: Enroll) -> wyrm_link_sdk::Result<Option<Value>> {
        let (site, csr) = (a.site, a.csr);
        let via = enroll_via(&site, a.via)?;
        let cfg = self.ctl.config_peers();
        let port = cfg
            .listen_port
            .ok_or_else(|| LinkError::not_supported("no peers.listen"))?;
        let key = secret::broker_csr_key(&site, &csr)
            .map_err(|e| LinkError::invalid_parameter(e.to_string()))?;
        let reg = self.ctl.registry();
        let cn = crate::registry::broker_cn(&site);
        // one reason for every name it cannot have: the endpoint is open,
        // so it does not tell peers, links or relayed sites apart
        const NOT_HERE: &str = "this name cannot be admitted here";
        if let Some(p) = reg.peers.get(&site) {
            // asked again (it lost the answer): the same key, the same answer, renewed when it
            // ends soon (security review D-1)
            if p.dir == PeerDir::Downstream && p.key_sha256 == key && !p.cert_pem.is_empty() {
                if !secret::cert_due(&p.cert_pem) {
                    return enroll_issued(p.cert_pem.clone(), port);
                }
                let cert = self
                    .ctl
                    .pki
                    .sign_broker_csr(&site, &csr)
                    .map_err(|e| LinkError::invalid_parameter(e.to_string()))?;
                self.ctl
                    .apply(Op::RenewBroker {
                        site: site.clone(),
                        cert_pem: cert.clone(),
                    })
                    .map_err(rejected)?;
                self.ctl
                    .record(&cn, AuditOp::Renew, &cn, Status::Ok, &cert_summary(&cert));
                info!(site = %site, "downstream broker certificate renewed");
                return enroll_issued(cert, port);
            }
            return enroll_refused(NOT_HERE);
        }
        if cfg.peers.downstream.contains(&site)
            || self.check_new_site(&site).is_err()
            || reg.links.contains_key(&site)
            // `downstream/scheduler` and `downstream/dql` are built-in links (ADR 0022, 0025)
            || OwnLink::builtin_id(&site)
            || reg.blocklist.contains(&cn)
        {
            return enroll_refused(NOT_HERE);
        }
        let wait = |ctl: &Control| -> wyrm_link_sdk::Result<()> {
            ctl.apply(Op::EnrollRequest {
                site: site.clone(),
                csr_pem: csr.clone(),
                key_sha256: key.clone(),
                via: via.clone(),
                seen: now_s(),
            })
            .map_err(rejected)
        };
        if reg
            .enrollments
            .get(&site)
            .is_some_and(|e| !e.key_sha256.is_empty() && e.key_sha256 != key)
        {
            // counted (in memory), shown; the waiting request stays
            let seen = self.ctl.enroll_touch(&site, true);
            if seen.conflicts == 1 {
                self.ctl.record(
                    &format!("broker:{site}"),
                    AuditOp::Enroll,
                    &cn,
                    Status::PermissionDenied,
                    "another key waits for this name",
                );
            }
            refresh_quarantine(&self.ctx, &self.ctl).await?;
            return enroll_refused(NOT_HERE);
        }
        let opts = self.ctl.options();
        // A token or allow_all_links admits the broker itself, never the sites it says it
        // relays: with `via`, it waits for Authorize, where an administrator sees the names
        // (review ADM-2: a token was enough to publish a fake `wy/<any site>/**`).
        if !reg.held.contains(&cn) && via.is_empty() {
            let token = a
                .token
                .as_ref()
                .and_then(|t| t.expose_str())
                .and_then(|t| self.ctl.token_id(t));
            if token.is_some() || opts.allow_all_links {
                let cert = self
                    .ctl
                    .pki
                    .sign_broker_csr(&site, &csr)
                    .map_err(|e| LinkError::invalid_parameter(e.to_string()))?;
                let how = match &token {
                    Some(id) => {
                        self.ctl.apply(Op::UseToken(id.clone())).map_err(rejected)?;
                        let _ = self.ctx.remove_node(&format!("tokens/{id}")).await;
                        declare_tokens(&self.ctx, &self.ctl).await?;
                        AuditOp::EnrollToken
                    }
                    None => AuditOp::AutoInstall,
                };
                self.admit_broker(
                    &site,
                    via,
                    key,
                    cert.clone(),
                    &format!("broker:{site}"),
                    how,
                )
                .await?;
                return enroll_issued(cert, port);
            }
        }
        if !opts.enable_quarantine && !reg.held.contains(&cn) {
            return enroll_refused("not admitted (quarantine is off)");
        }
        // Written only when it changes (a new name, key or via, or the
        // first request of a held broker); a poll every 10 s writes nothing.
        let changed = reg
            .enrollments
            .get(&site)
            .is_none_or(|e| e.key_sha256 != key || e.via != via || e.csr_pem.is_empty());
        if changed {
            wait(&self.ctl)?;
            // counted once it waits (a refused name leaves no trace)
            self.ctl.enroll_touch(&site, false);
            self.ctl.record(
                &format!("broker:{site}"),
                AuditOp::Quarantine,
                &cn,
                Status::PermissionDenied,
                "enrollment",
            );
            info!(site = %site, "downstream broker waits in quarantine");
            refresh_quarantine(&self.ctx, &self.ctl).await?;
        } else {
            self.ctl.enroll_touch(&site, false);
        }
        enroll_pending()
    }

    pub(super) async fn enable_peer(
        &self,
        site: &str,
        on: bool,
        sub: &str,
    ) -> wyrm_link_sdk::Result<()> {
        if !self
            .ctl
            .registry()
            .peers
            .get(site)
            .is_some_and(|d| d.dir == PeerDir::Upstream)
        {
            return Err(LinkError::not_supported(
                "not a runtime upstream peer; peers from wyrmd.json5 are changed there",
            ));
        }
        self.ctl
            .apply(Op::SetPeerEnabled {
                site: site.to_owned(),
                on,
            })
            .map_err(rejected)?;
        self.ctl
            .record(sub, AuditOp::PeerEnable, site, Status::Ok, &on.to_string());
        self.ctl.enroll_wake.notify_one();
        self.ctx
            .update(
                &format!("upstream/{site}/enabled"),
                Value::Bool(on),
                Quality::Good,
                now_us(),
            )
            .await?;
        self.ctl.schedule_reload(Rebuild::Upstream, site);
        Ok(())
    }

    /// `upstream/<site>/allow_flow_config` of a runtime upstream site (ADR 0075): this
    /// broker's trust in that site's flow key follows on the rebuild, while `allow_config` is
    /// on too.
    pub(super) async fn allow_flow_config(
        &self,
        site: &str,
        on: bool,
        sub: &str,
    ) -> wyrm_link_sdk::Result<()> {
        self.ctl
            .apply(Op::SetPeerAllowFlowConfig {
                site: site.to_owned(),
                on,
            })
            .map_err(|e| {
                LinkError::not_supported(format!(
                    "{e}: not a runtime upstream peer; peers from wyrmd.json5 are changed there"
                ))
            })?;
        self.ctl.record(
            sub,
            AuditOp::PeerAllowFlowConfig,
            site,
            Status::Ok,
            &on.to_string(),
        );
        self.ctx
            .update(
                &format!("upstream/{site}/allow_flow_config"),
                Value::Bool(on),
                Quality::Good,
                now_us(),
            )
            .await?;
        self.ctl.schedule_reload(Rebuild::Upstream, site);
        Ok(())
    }

    /// `upstream/<site>/allow_config` of a runtime upstream site: the ACL
    /// and the admin's trust follow on the rebuild (ADR 0018).
    pub(super) async fn allow_config(
        &self,
        site: &str,
        on: bool,
        sub: &str,
    ) -> wyrm_link_sdk::Result<()> {
        self.ctl
            .apply(Op::SetPeerAllowConfig {
                site: site.to_owned(),
                on,
            })
            .map_err(|_| {
                LinkError::not_supported(
                    "not a runtime upstream peer; peers from wyrmd.json5 are changed there",
                )
            })?;
        self.ctl.record(
            sub,
            AuditOp::PeerAllowConfig,
            site,
            Status::Ok,
            &on.to_string(),
        );
        self.ctx
            .update(
                &format!("upstream/{site}/allow_config"),
                Value::Bool(on),
                Quality::Good,
                now_us(),
            )
            .await?;
        self.ctl.schedule_reload(Rebuild::Upstream, site);
        Ok(())
    }
}
