//! Requests from upstream sites (ADR 0018): the keys this broker signs
//! requests with, published for the sites below it, and the keys of each
//! upstream site, followed and trusted at the levels this broker allows.
//!
//! Keys travel in sets, `{write: {<site>: [hex…]}, config: {…}, flow_config: {…}}`: a
//! broker passes on to `config` only its own keys and those of upstream
//! sites it allows `config`, so a site below never trusts at `config` a key
//! that some hop on the way does not. `flow_config` (ADR 0075) holds flow keys: its own while
//! one of its flows has config targets below, and those of upstream sites it allows
//! `allow_flow_config`; a site below trusts them at `config` on its `sys`, `downstream`,
//! `storage` and `dataflows` only (ADR 0075, amendment 2026-12-21), and only from an upstream it
//! allows the same.

use super::*;
use crate::registry::{check_signers, MAX_SIGNER_KEYS, MAX_SIGNER_SITES};
use wyrm_core::decode::{self, DecodeError, Record};

/// How often each upstream site is asked for its keys.
const FOLLOW_EVERY: Duration = Duration::from_secs(10);

/// The pause before the next round when an upstream site gave no answer; it doubles up to
/// [`FOLLOW_EVERY`]. The first round of a broker comes before its link to the upstream is
/// up, and a round can meet the upstream's own rebuild: neither may cost a whole
/// [`FOLLOW_EVERY`], or a key takes that much longer on every hop of a chain.
const ASK_AGAIN_FIRST: Duration = Duration::from_millis(250);

/// The pauses between the rounds of [`follow_signers`].
struct Pace {
    again: Duration,
}

impl Pace {
    fn new() -> Self {
        Self {
            again: ASK_AGAIN_FIRST,
        }
    }

    /// The pause after a round; `silent`: an upstream site gave no answer in it.
    fn after(&mut self, silent: bool) -> Duration {
        if !silent {
            self.again = ASK_AGAIN_FIRST;
            return FOLLOW_EVERY;
        }
        let pause = self.again;
        self.again = (pause * 2).min(FOLLOW_EVERY);
        pause
    }
}

/// Signing site → keys (hex).
type KeySet = BTreeMap<String, Vec<String>>;

/// What one upstream site publishes.
#[derive(Debug, Default, PartialEq)]
struct Signers {
    write: KeySet,
    config: KeySet,
    flow_config: KeySet,
}

fn parse_key(h: &str) -> Option<VerifyingKey> {
    let raw: [u8; 32] = hex::decode(h).ok()?.try_into().ok()?;
    VerifyingKey::from_bytes(&raw).ok()
}

impl Control {
    /// Our admin keys and gateway key, and those `learned` from our
    /// upstream sites (never under our own site's name). Cut to what a
    /// downstream accepts.
    fn key_set<'a>(&self, learned: impl Iterator<Item = &'a KeySet>) -> KeySet {
        let own: Vec<VerifyingKey> = self
            .cfg
            .admin_keys
            .iter()
            .chain(&self.cfg.control_keys)
            .copied()
            .collect();
        self.key_set_of(&own, learned)
    }

    /// [`Control::key_set`] with `own` as this site's keys.
    fn key_set_of<'a>(
        &self,
        own: &[VerifyingKey],
        learned: impl Iterator<Item = &'a KeySet>,
    ) -> KeySet {
        let mut all: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
        all.entry(self.cfg.site.clone())
            .or_default()
            .extend(own.iter().map(|k| hex::encode(k.to_bytes())));
        for (site, keys) in learned.flatten() {
            if *site != self.cfg.site {
                all.entry(site.clone())
                    .or_default()
                    .extend(keys.iter().cloned());
            }
        }
        all.into_iter()
            .filter(|(_, k)| !k.is_empty())
            .take(MAX_SIGNER_SITES)
            .map(|(s, k)| (s, k.into_iter().take(MAX_SIGNER_KEYS).collect()))
            .collect()
    }

    /// The keys requests to sites below this broker may be signed with:
    /// for `write`, ours and all our upstream sites publish; for `config`,
    /// ours and the `config` keys of upstream sites we allow `config`.
    fn signing_keys(&self) -> Signers {
        let peers = self.peers();
        let reg = self.registry();
        let up = |map: &BTreeMap<String, KeySet>, from: Option<&[String]>| -> Vec<KeySet> {
            peers
                .upstream
                .iter()
                .filter(|u| from.is_none_or(|f| f.contains(u)))
                .filter_map(|u| map.get(u).cloned())
                .collect()
        };
        let flow_from = flow_config_from(&peers);
        let own_flow: Vec<VerifyingKey> = self.flow_config_key().into_iter().collect();
        Signers {
            write: self.key_set(up(&reg.signers, None).iter()),
            config: self.key_set(up(&reg.config_signers, Some(&peers.config_from)).iter()),
            flow_config: self.key_set_of(
                &own_flow,
                up(&reg.flow_config_signers, Some(&flow_from)).iter(),
            ),
        }
    }

    /// The flow keys of upstream sites trusted on our `section` (ADR 0075, amendment
    /// 2026-12-21): only `sys`, `downstream`, `storage` and `dataflows`, at `config`, scoped to
    /// `wy/<site>/<section>`, and only the `flow_config` keys of upstream sites with both
    /// `allow_config` and `allow_flow_config` (a relayed site's key reaches us only if every hop
    /// passed it on). Apart from [`Control::upstream_trust`], which the engine's proof keys and
    /// the readers of `auth` also take: a flow key from above reaches the admin, the links, the
    /// storage and the engine's own actions, never a deploy proof or a caller's `auth`. Each is
    /// bound to the subjects of flows (`flow:…`): its token with another `sub` is refused.
    pub fn upstream_flow_trust(&self, section: &str) -> Vec<wyrm_link_sdk::LimitedKey> {
        if SectionOfFlowConfig::from_name(section).is_none() {
            return Vec::new();
        }
        let peers = self.peers();
        let from = flow_config_from(&peers);
        let scope = format!("wy/{}/{section}", self.cfg.site);
        let reg = self.registry();
        from.iter()
            .filter_map(|u| reg.flow_config_signers.get(u))
            .flat_map(|m| m.values().flatten().cloned())
            .collect::<BTreeSet<String>>()
            .into_iter()
            .filter_map(|h| parse_key(&h))
            .map(|key| wyrm_link_sdk::LimitedKey {
                key,
                cap: Perm::Config,
                scopes: vec![scope.clone()],
                // a flow key signs for flows alone: a token of it that names anyone else
                // is refused by every responder that trusts it (ADR 0046, amendment
                // 2026-12-21)
                subject: wyrm_link_sdk::Subject::flows(),
            })
            .collect()
    }

    /// Upstream keys trusted on our `section`: the `config` keys of upstream
    /// sites with `allow_config` at `config` on every section (as the group
    /// of a DSA upstream connection); the `write` keys of all upstream sites
    /// at `write`, except on `sys`. Never admin keys: each is capped and
    /// scoped to `wy/<site>/<section>`.
    pub fn upstream_trust(&self, section: &str) -> Vec<wyrm_link_sdk::LimitedKey> {
        let peers = self.peers();
        let scope = format!("wy/{}/{section}", self.cfg.site);
        let reg = self.registry();
        let keys = |map: &BTreeMap<String, BTreeMap<String, Vec<String>>>, config: bool| {
            peers
                .upstream
                .iter()
                .filter(|u| !config || peers.config_from.contains(u))
                .filter_map(|u| map.get(u))
                .flat_map(|m| m.values().flatten().cloned())
                .collect::<BTreeSet<String>>()
        };
        let config = keys(&reg.config_signers, true);
        let write = if section == "sys" {
            BTreeSet::new()
        } else {
            &keys(&reg.signers, false) - &config
        };
        let limited = |set: BTreeSet<String>, cap: Perm| {
            set.into_iter()
                .filter_map(|h| parse_key(&h))
                .map(|key| wyrm_link_sdk::LimitedKey {
                    key,
                    cap,
                    scopes: vec![scope.clone()],
                    // an upstream's admin and gateway keys come in one set, and an
                    // admin key signs for any subject: not bound
                    subject: wyrm_link_sdk::Subject::Any,
                })
                .collect::<Vec<_>>()
        };
        let mut out = limited(config, Perm::Config);
        out.extend(limited(write, Perm::Write));
        out
    }
}

wyrm_core::name_enum! {
    /// The sets of `sys/signing_keys` (spec 01).
    enum KeySetName as "signing key set" without codec {
        Write => "write",
        Config => "config",
        FlowConfig => "flow_config",
    }
}

wyrm_core::name_enum! {
    /// The sections of this site where an upstream's flow key is trusted (ADR 0075; `storage`
    /// and `dataflows` since the amendment of 2026-12-21).
    enum SectionOfFlowConfig as "flow config section" without codec {
        Sys => "sys",
        Downstream => "downstream",
        Storage => "storage",
        Dataflows => "dataflows",
    }
}

/// The upstream sites whose flow keys this broker takes: `allow_flow_config` in force only with
/// `allow_config` (`flow_config_from` within `config_from`).
fn flow_config_from(peers: &acl::Peers) -> Vec<String> {
    peers
        .flow_config_from
        .iter()
        .filter(|u| peers.config_from.contains(u) && peers.upstream.contains(u))
        .cloned()
        .collect()
}

fn set_value(set: KeySet) -> Value {
    Value::Map(
        set.into_iter()
            .map(|(s, ks)| (s, Value::Array(ks.into_iter().map(Value::Str).collect())))
            .collect(),
    )
}

fn keys_value(ctl: &Control) -> Value {
    let s = ctl.signing_keys();
    Value::Map(BTreeMap::from([
        (KeySetName::Write.name().to_owned(), set_value(s.write)),
        (KeySetName::Config.name().to_owned(), set_value(s.config)),
        (
            KeySetName::FlowConfig.name().to_owned(),
            set_value(s.flow_config),
        ),
    ]))
}

/// Answer `wy/<site>/sys/signing_keys/~val` for the sites below: a
/// queryable on that one key, which the ACL lets through to them (the
/// router's `~val` storage and the admin's `sys/**` do not cross).
pub(super) async fn serve_signing_keys(ctl: Arc<Control>, session: Session) {
    let key = acl::signing_keys_key(&ctl.cfg.site);
    let declared = wyrm_client::queryable::bounded(&key, super::ADMIN_QUERY_QUEUE)
        .complete(true)
        .declare(&session)
        .await;
    let (_q, mut rx) = match declared {
        Ok(d) => d,
        Err(e) => {
            warn!("signing keys queryable: {e}");
            return;
        }
    };
    while let Some(query) = rx.recv().await {
        let sample = wyrm_core::Sample {
            v: keys_value(&ctl),
            q: Quality::Good,
            t: now_us(),
        };
        match wyrm_core::codec::to_vec(&sample) {
            Ok(bytes) => {
                if let Err(e) = query.reply(&key, bytes).await {
                    debug!("signing keys reply: {e}");
                }
            }
            Err(e) => warn!("signing keys: {e}"),
        }
    }
}

/// `sys/signing_keys`, at each admin start (a key change rebuilds).
pub(super) async fn publish_signing_keys(
    ctx: &LinkCtx,
    ctl: &Control,
) -> wyrm_link_sdk::Result<()> {
    ctx.declare_node(
        "signing_keys",
        NodeMeta::leaf(TypeCode::Map).attr(
            "description",
            "Keys that sign requests to the sites below this broker, by level and site (ADR 0018).",
        ),
    )
    .await?;
    ctx.update("signing_keys", keys_value(ctl), Quality::Good, now_us())
        .await
}

/// `sys/signing_keys` again when it differs from `shown`: the own flow key comes and goes
/// with the flows that have config targets, which rebuild nothing (ADR 0075). Called on
/// the metrics tick; the sites below read the live queryable, not this node.
pub(super) async fn refresh_signing_keys(ctx: &LinkCtx, ctl: &Control, shown: &mut Option<Value>) {
    let v = keys_value(ctl);
    if shown.as_ref() == Some(&v) {
        return;
    }
    if ctx
        .update("signing_keys", v.clone(), Quality::Good, now_us())
        .await
        .is_ok()
    {
        *shown = Some(v);
    }
}

/// `true` when the keys `got` from an upstream site change a trust list of this broker, which
/// only a rebuild puts in force. Its flow keys (ADR 0075) are in no list unless this broker
/// takes them from it (`flows`: `allow_config` and `allow_flow_config`): stored for the day
/// it does (that switch rebuilds), they cost no rebuild now. An upstream's flow key comes
/// and goes with its flows, and a rebuild closes every session of this broker.
fn changes_trust(stored: &Signers, got: &Signers, flows: bool) -> bool {
    stored.write != got.write
        || stored.config != got.config
        || (flows && stored.flow_config != got.flow_config)
}

/// Ask every upstream site for its signing keys; a change is stored and, when it changes a
/// trust list ([`changes_trust`]), rebuilds the broker (every trust list follows), the same
/// keys again change nothing.
pub(super) async fn follow_signers(ctl: Arc<Control>, ctx: LinkCtx) {
    let mut refused: HashMap<String, String> = HashMap::new();
    let mut pace = Pace::new();
    loop {
        let mut silent = false;
        for u in ctl.peers().upstream {
            let Some(got) = ask(&ctx, &u).await else {
                debug!(site = %u, "no signing keys from the upstream: asked again soon");
                silent = true;
                continue;
            };
            if let Err(e) = check_signers(&got.write)
                .and_then(|_| check_signers(&got.config))
                .and_then(|_| check_signers(&got.flow_config))
            {
                let e = e.to_string();
                if refused.insert(u.clone(), e.clone()).as_ref() != Some(&e) {
                    warn!(site = %u, "upstream signing keys refused: {e}");
                }
                continue;
            }
            refused.remove(&u);
            let reg = ctl.registry();
            let stored = Signers {
                write: reg.signers.get(&u).cloned().unwrap_or_default(),
                config: reg.config_signers.get(&u).cloned().unwrap_or_default(),
                flow_config: reg.flow_config_signers.get(&u).cloned().unwrap_or_default(),
            };
            if stored == got {
                continue;
            }
            let flows = flow_config_from(&ctl.peers()).contains(&u);
            let rebuild = changes_trust(&stored, &got, flows);
            match ctl.apply(Op::SetSigners {
                upstream: u.clone(),
                keys: got.write,
                config: got.config,
                flow_config: got.flow_config,
            }) {
                Ok(()) => {
                    ctl.record("system", AuditOp::Signers, &u, Status::Ok, "");
                    if rebuild {
                        info!(site = %u, "upstream signing keys changed: rebuilding");
                        ctl.schedule_reload(Rebuild::UpstreamKeys, &u);
                    } else {
                        debug!(site = %u, "upstream flow keys stored: not taken here, no rebuild");
                    }
                }
                Err(e) => warn!(site = %u, "upstream signing keys: {e}"),
            }
        }
        tokio::time::sleep(pace.after(silent)).await;
    }
}

/// A key set at `path`: each site with its keys (hex, read in lower case).
fn parse_set(path: &str, v: Value) -> Result<KeySet, DecodeError> {
    Ok(decode::map_of::<Vec<String>>(path, v)?
        .into_iter()
        .map(|(site, keys)| (site, keys.iter().map(|k| k.to_ascii_lowercase()).collect()))
        .collect())
}

/// The sets of `wy/<u>/sys/signing_keys`; another version's extra names are left.
fn parse_signers(v: Value) -> Result<Signers, DecodeError> {
    let mut r = Record::new(v)?;
    let mut set = |k: KeySetName| -> Result<Option<KeySet>, DecodeError> {
        let name = k.name();
        r.opt::<Value>(name)?
            .map(|v| parse_set(&r.path_of(name), v))
            .transpose()
    };
    let missing = |k: KeySetName| DecodeError::new(k.name(), decode::Fault::Missing);
    Ok(Signers {
        write: set(KeySetName::Write)?.ok_or_else(|| missing(KeySetName::Write))?,
        config: set(KeySetName::Config)?.ok_or_else(|| missing(KeySetName::Config))?,
        // a broker before ADR 0075 publishes no such set: none of its flows reaches below
        flow_config: set(KeySetName::FlowConfig)?.unwrap_or_default(),
    })
}

/// The value `wy/<u>/sys/signing_keys` holds; `None` without an answer.
async fn ask(ctx: &LinkCtx, u: &str) -> Option<Signers> {
    // Only the upstream's queryable for that one key is complete: the local
    // `~val` storage, which never holds it, is not asked.
    let replies = ctx
        .client()
        .get(acl::signing_keys_key(u))
        .target(zenoh::query::QueryTarget::AllComplete)
        .timeout(Duration::from_secs(3))
        .await
        .ok()?;
    let reply = replies.recv_async().await.ok()?;
    let s = reply.result().ok()?;
    let sample: wyrm_core::Sample = wyrm_core::codec::from_slice(&s.payload().to_bytes()).ok()?;
    parse_signers(sample.v)
        .map_err(|e| warn!(site = %u, "upstream signing keys: {e}"))
        .ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The sets of an upstream of another version: an extra name is left, `flow_config` of a
    /// broker before ADR 0075 is none, keys read in lower case, a wrong type is refused with
    /// its path.
    #[test]
    fn signers_of_another_version() {
        let set = |site: &str, k: &str| {
            Value::Map(BTreeMap::from([(
                site.to_owned(),
                Value::Array(vec![Value::from(k)]),
            )]))
        };
        let mut m = BTreeMap::from([
            ("write".to_owned(), set("a", "AB")),
            ("config".to_owned(), set("b", "cd")),
            ("later".to_owned(), Value::UInt(1)),
        ]);
        let s = parse_signers(Value::Map(m.clone())).unwrap();
        assert_eq!(s.write["a"], ["ab"]);
        assert!(s.flow_config.is_empty());
        m.insert("flow_config".to_owned(), set("c", "ef"));
        assert_eq!(
            parse_signers(Value::Map(m.clone())).unwrap().flow_config["c"],
            ["ef"]
        );
        m.insert("config".to_owned(), set("b", "x"));
        m.insert(
            "write".to_owned(),
            Value::Map(BTreeMap::from([("a".to_owned(), Value::from("ab"))])),
        );
        let e = parse_signers(Value::Map(m.clone())).unwrap_err();
        assert_eq!(e.to_string(), "write.a: expected a list");
        m.remove("write");
        assert_eq!(
            parse_signers(Value::Map(m)).unwrap_err().to_string(),
            "write: required"
        );
    }
    use crate::control::tests::control;
    use crate::registry::{PeerDef, PeerDir};

    /// Only a change of a trust list rebuilds: the flow keys of an upstream that this broker
    /// does not take flow keys from are stored without one.
    #[test]
    fn flow_keys_not_taken_rebuild_nothing() {
        let set = |flow: Option<u8>| Signers {
            write: one("central", key(40)),
            config: one("central", key(40)),
            flow_config: flow.map(|k| one("central", key(k))).unwrap_or_default(),
        };
        // the upstream's flow key comes, changes, goes
        for (a, b) in [(None, Some(41)), (Some(41), Some(42)), (Some(41), None)] {
            assert!(!changes_trust(&set(a), &set(b), false), "{a:?} {b:?}");
            assert!(changes_trust(&set(a), &set(b), true), "{a:?} {b:?}");
        }
        assert!(!changes_trust(&set(Some(41)), &set(Some(41)), true));
        // the keys of people rebuild whatever the flow switch says
        let mut other = set(None);
        other.write = one("central", key(43));
        assert!(changes_trust(&set(None), &other, false));
        let mut other = set(None);
        other.config = one("central", key(43));
        assert!(changes_trust(&set(None), &other, false));
    }

    /// A round without an answer is asked again soon, each time later up to the usual
    /// period; an answer puts the short pause back.
    #[test]
    fn a_silent_upstream_is_asked_again_soon() {
        let mut pace = Pace::new();
        assert_eq!(pace.after(false), FOLLOW_EVERY);
        let ms = |p: &mut Pace| p.after(true).as_millis();
        let pauses: Vec<u128> = (0..8).map(|_| ms(&mut pace)).collect();
        assert_eq!(pauses, [250, 500, 1000, 2000, 4000, 8000, 10_000, 10_000]);
        assert_eq!(pace.after(false), FOLLOW_EVERY);
        assert_eq!(ms(&mut pace), 250);
    }

    fn key(seed: u8) -> VerifyingKey {
        ed25519_dalek::SigningKey::from_bytes(&[seed; 32]).verifying_key()
    }

    fn upstream(site: &str, allow_config: bool, allow_flow_config: bool) -> PeerDef {
        PeerDef {
            site: site.into(),
            dir: PeerDir::Upstream,
            endpoint: "quic/x:1".into(),
            ca_pem: String::new(),
            enabled: true,
            created: 0,
            via: Vec::new(),
            cert_pem: String::new(),
            enroll: String::new(),
            key_sha256: String::new(),
            allow_config,
            allow_flow_config,
        }
    }

    fn one(site: &str, k: VerifyingKey) -> KeySet {
        BTreeMap::from([(site.to_owned(), vec![hex::encode(k.to_bytes())])])
    }

    /// ADR 0075: a broker's own flow key is published under `flow_config` only while a flow
    /// uses it; an upstream's flow keys are passed on and trusted only with `allow_config` and
    /// `allow_flow_config` on that upstream, at `config`, on `sys`, `downstream`, `storage` and
    /// `dataflows` alone.
    #[test]
    fn flow_keys_from_above_need_both_switches() {
        let ctl = control("flow-config-trust", false, |_| {});
        // a relayed site's flow key comes in the set of the upstream that passes it on
        let (central_flow, top_flow) = (key(21), key(22));
        let mut set = one("central", central_flow);
        set.extend(one("top", top_flow));
        ctl.apply(Op::AddPeer(upstream("central", true, false)))
            .unwrap();
        ctl.apply(Op::SetSigners {
            upstream: "central".into(),
            keys: one("central", key(20)),
            config: one("central", key(20)),
            flow_config: set,
        })
        .unwrap();
        let trusted = |section: &str| -> Vec<VerifyingKey> {
            ctl.upstream_flow_trust(section)
                .into_iter()
                .map(|k| k.key)
                .collect()
        };
        // allow_config alone: no flow key is trusted or passed on
        for section in ["sys", "downstream", "storage", "dataflows"] {
            assert!(trusted(section).is_empty(), "{section}");
        }
        assert!(ctl.signing_keys().flow_config.is_empty());
        // both switches: trusted at config, scoped to this site's sys, downstream, storage and
        // dataflows
        ctl.apply(Op::SetPeerAllowFlowConfig {
            site: "central".into(),
            on: true,
        })
        .unwrap();
        for section in ["sys", "downstream", "storage", "dataflows"] {
            let keys = ctl.upstream_flow_trust(section);
            assert_eq!(keys.len(), 2, "{section}");
            for k in &keys {
                assert_eq!(k.cap, Perm::Config);
                assert_eq!(k.scopes, [format!("wy/s/{section}")]);
                // only for the subjects of flows
                assert_eq!(k.subject, wyrm_link_sdk::Subject::flows());
            }
            // the keys of people from above sign for any subject
            assert!(ctl
                .upstream_trust(section)
                .iter()
                .all(|k| k.subject == wyrm_link_sdk::Subject::Any));
        }
        // never on another section, never as a deploy proof (the engine's proof keys are
        // `upstream_trust`) or a reader of `auth` (`section_keys`)
        for section in ["upstream", "pub", "", "storage/x", "dataflows/f"] {
            assert!(trusted(section).is_empty(), "{section}");
        }
        for section in ["sys", "downstream", "dataflows", "storage"] {
            assert!(
                !ctl.upstream_trust(section)
                    .iter()
                    .any(|k| k.key == central_flow || k.key == top_flow),
                "{section}"
            );
        }
        for id in ["x", crate::control::SCHEDULER_LINK] {
            assert!(!ctl
                .section_keys(
                    id,
                    &[
                        ("wy/s/dataflows".into(), Perm::Config),
                        ("wy/s/storage".into(), Perm::Config)
                    ]
                )
                .iter()
                .any(|k| k.key == central_flow || k.key == top_flow));
        }
        // the links' trust and the admin's take them
        assert!(ctl.link_trust().1.iter().any(|k| k.key == central_flow));
        // passed on below: the upstream's flow keys (every hop allows them so far); no own key
        // while no flow has config targets
        let published = ctl.signing_keys().flow_config;
        assert_eq!(published.keys().collect::<Vec<_>>(), ["central", "top"]);
        let own = key(23);
        ctl.set_flow_config_key(Arc::new(move || Some(own)));
        assert_eq!(
            ctl.signing_keys().flow_config["s"],
            [hex::encode(own.to_bytes())]
        );
        ctl.set_flow_config_key(Arc::new(|| None));
        assert!(!ctl.signing_keys().flow_config.contains_key("s"));
        // allow_config off again: allow_flow_config alone gives nothing
        ctl.apply(Op::SetPeerAllowConfig {
            site: "central".into(),
            on: false,
        })
        .unwrap();
        for section in ["sys", "downstream", "storage", "dataflows"] {
            assert!(trusted(section).is_empty(), "{section}");
        }
        assert!(ctl.signing_keys().flow_config.is_empty());
    }

    /// The same switches from `wyrmd.json5` (`PeerConfig`, merged with the runtime peers).
    #[test]
    fn flow_keys_from_above_by_the_config_file() {
        let ctl = control("flow-config-json5", false, |_| {});
        let flow = key(31);
        let conf = |flow_config_from: Vec<String>| crate::control::PeerConfig {
            peers: acl::Peers {
                upstream: vec!["central".into()],
                config_from: vec!["central".into()],
                flow_config_from,
                ..Default::default()
            },
            ..Default::default()
        };
        ctl.set_peers(conf(Vec::new()));
        ctl.apply(Op::SetSigners {
            upstream: "central".into(),
            keys: one("central", key(30)),
            config: one("central", key(30)),
            flow_config: one("central", flow),
        })
        .unwrap();
        assert!(ctl.upstream_flow_trust("sys").is_empty());
        ctl.set_peers(conf(vec!["central".into()]));
        let keys = ctl.upstream_flow_trust("sys");
        assert_eq!(keys.iter().map(|k| k.key).collect::<Vec<_>>(), [flow]);
        assert_eq!(
            ctl.signing_keys().flow_config.keys().collect::<Vec<_>>(),
            ["central"]
        );
    }
}
