//! What a link trusts and holds: limited keys, grants, requester keys, the
//! embedded apps' keys, its directories, certificates and tokens.

use super::*;

wyrm_core::name_enum! {
    /// The site sections where a link reads its callers' rights
    /// ([`Control::section_keys`]).
    enum ActsOn as "site section" without codec {
        Dataflows => "dataflows",
        Storage => "storage",
    }
}

impl Control {
    /// Keys a link verifies `ptok`s with: the admin keys, and capped keys
    /// (`link_keys` plus the signing key of every agent link, at `write`).
    pub(super) fn link_trust(&self) -> (Vec<VerifyingKey>, Vec<wyrm_link_sdk::LimitedKey>) {
        let mut limited = self.cfg.link_keys.clone();
        limited.extend(self.agent_limited_keys());
        limited.extend(self.requester_limited_keys());
        limited.extend(self.scheduler_limited_key());
        limited.extend(self.dql_limited_key());
        limited.extend(self.uplink_limited_key());
        limited.extend(self.upstream_trust("downstream"));
        (self.cfg.admin_keys.clone(), limited)
    }

    /// The embedded scheduler's requester key: `write` on this site's
    /// `downstream` only, bound to the subject `link:scheduler` (ADR 0022).
    pub(super) fn scheduler_limited_key(&self) -> Option<wyrm_link_sdk::LimitedKey> {
        if !self.scheduler_runs() {
            return None;
        }
        Some(wyrm_link_sdk::LimitedKey {
            key: self.requester_key_of(SCHEDULER_LINK)?,
            cap: Perm::Write,
            scopes: vec![format!("wy/{}/downstream", self.cfg.site)],
            subject: Some(format!("link:{SCHEDULER_LINK}")),
        })
    }

    /// The embedded DQL link's requester key, for its sinks: `write` on this site's `downstream`
    /// only, bound to the subject `link:dql` (ADR 0025).
    pub(super) fn dql_limited_key(&self) -> Option<wyrm_link_sdk::LimitedKey> {
        if !self.dql_runs() {
            return None;
        }
        Some(wyrm_link_sdk::LimitedKey {
            key: self.requester_key_of(DQL_LINK)?,
            cap: Perm::Write,
            scopes: vec![format!("wy/{}/downstream", self.cfg.site)],
            subject: Some(format!("link:{DQL_LINK}")),
        })
    }

    /// The embedded uplink's requester key, for the commands of Home Assistant upstreams:
    /// `write` on this site's `downstream` only, bound to the subject `link:uplink` (ADR 0070).
    /// The uplink sends a command only within its upstream's author's rights.
    pub(super) fn uplink_limited_key(&self) -> Option<wyrm_link_sdk::LimitedKey> {
        if !self.uplink_runs() {
            return None;
        }
        Some(wyrm_link_sdk::LimitedKey {
            key: self.requester_key_of(UPLINK_LINK)?,
            cap: Perm::Write,
            scopes: vec![format!("wy/{}/downstream", self.cfg.site)],
            subject: Some(format!("link:{UPLINK_LINK}")),
        })
    }

    /// The link config of a link the broker runs in-process (an embedded
    /// registry link or a built-in one): the links' trust, its secrets,
    /// its private `data_dir` and `grants`.
    pub fn embedded_link_config(
        &self,
        id: &str,
        grants: Vec<(String, Perm)>,
    ) -> Result<LinkConfig, LinkError> {
        let mut lcfg = LinkConfig::new(self.cfg.site.clone(), id);
        let (admin_keys, mut limited_keys) = self.link_trust();
        if BUILTIN_LINKS.contains(&id) {
            // R21: its own writes never reach its own nodes (no schedule or query writes the
            // link itself in a loop); the app cannot tell its own subtree from a point key
            let own = self.requester_key_of(id);
            limited_keys.retain(|k| Some(k.key) != own);
        }
        limited_keys.extend(self.section_keys(id, &grants));
        // a file-store link the host named takes the broker's `send`
        limited_keys.extend(self.backup_sender_key(id));
        lcfg.admin_keys = admin_keys;
        lcfg.limited_keys = limited_keys;
        lcfg.secrets = self.link_secrets(id);
        lcfg.data_dir = Some(self.link_data_dir(id)?);
        lcfg.grants = grants;
        Ok(lcfg)
    }

    /// The keys trusted on this site's `dataflows` and `storage` by a link that acts with its
    /// callers' rights there: a built-in app (a watch, a query, an upstream keeps its author's
    /// `auth`, ADR 0029) on both, another link on the sections its grants reach (an OPC UA
    /// mirror checks who defines it, ADR 0066). The verifier caps `auth` to what a signer is
    /// trusted with, so the keys trusted there already (the storage link and the flow engine
    /// trust them: the gateway's at config, the upstream brokers' as `upstream_trust` says) are
    /// trusted on those sections here too; the flow and agent keys are not. The link answers
    /// only under `downstream/<id>`, so these entries widen no request it accepts, only the
    /// `auth` it reads.
    pub(super) fn section_keys(
        &self,
        id: &str,
        grants: &[(String, Perm)],
    ) -> Vec<wyrm_link_sdk::LimitedKey> {
        let reached = |scope: &str| {
            BUILTIN_LINKS.contains(&id)
                || grants.iter().any(|(g, _)| {
                    g.strip_prefix(scope)
                        .is_some_and(|r| r.is_empty() || r.starts_with('/'))
                })
        };
        let sections: Vec<(&str, String)> = ActsOn::ALL
            .iter()
            .map(|s| (s.name(), format!("wy/{}/{}", self.cfg.site, s.name())))
            .filter(|(_, scope)| reached(scope))
            .collect();
        if sections.is_empty() {
            return Vec::new();
        }
        let scopes: Vec<String> = sections.iter().map(|(_, scope)| scope.clone()).collect();
        let mut out: Vec<wyrm_link_sdk::LimitedKey> = self
            .cfg
            .control_keys
            .iter()
            .map(|&key| wyrm_link_sdk::LimitedKey {
                key,
                cap: Perm::Config,
                scopes: scopes.clone(),
                subject: None,
            })
            .collect();
        for (section, _) in &sections {
            out.extend(self.upstream_trust(section));
        }
        out
    }

    /// The requester key of a link with grants, one limited key per grant:
    /// trusted up to that grant's level, under that grant's path.
    fn requester_limited_keys(&self) -> Vec<wyrm_link_sdk::LimitedKey> {
        let reg = self.registry();
        let mut out = Vec::new();
        for d in reg.links.values().filter(|d| !d.grants.is_empty()) {
            let Some(key) = self.requester_key_of(&d.id) else {
                continue;
            };
            for g in &d.grants {
                out.push(wyrm_link_sdk::LimitedKey {
                    key,
                    cap: g.perm,
                    scopes: vec![g.path.replace("{site}", &self.cfg.site)],
                    subject: Some(format!("link:{}", d.id)),
                });
            }
        }
        out
    }

    /// The requester keys of the links whose grants lie under `root` (this
    /// site's `storage`, ADR 0046): what the embedded storage link trusts
    /// besides the admin, the gateway, the flow engine and upstream sites.
    pub fn requester_keys_under(&self, root: &str) -> Vec<wyrm_link_sdk::LimitedKey> {
        self.requester_limited_keys()
            .into_iter()
            .filter(|k| {
                k.scopes
                    .iter()
                    .any(|s| s == root || s.strip_prefix(root).is_some_and(|r| r.starts_with('/')))
            })
            .collect()
    }

    /// The requester key of each history sink's link, trusted at `read` on
    /// its sink's node only (`next`, ADR 0026), for the subject `link:<id>`.
    pub(super) fn sink_limited_keys(&self) -> Vec<wyrm_link_sdk::LimitedKey> {
        let reg = self.registry();
        reg.historian
            .sinks
            .iter()
            // only an installed link's key (the registry drops the sinks of a
            // removed or deauthorized link; this is the last line)
            .filter(|(_, def)| reg.links.contains_key(&def.link))
            .filter_map(|(name, def)| {
                Some(wyrm_link_sdk::LimitedKey {
                    key: self.requester_key_of(&def.link)?,
                    cap: Perm::Read,
                    scopes: vec![crate::history::sink_key(&self.cfg.site, name)],
                    subject: Some(format!("link:{}", def.link)),
                })
            })
            .collect()
    }

    /// The grants of a link for the link itself: `(path, permission)`, the
    /// `{site}` placeholder expanded. (A grant with an unknown code never
    /// gets here: the registry does not open with one.)
    ///
    /// A history sink's link also gets `read` on its sink's node (ADR 0026),
    /// so its host lets `next` out and its token carries the grant; it is
    /// never stored as a grant (link grants never reach `sys`).
    pub fn link_grants(&self, def: &LinkDef) -> Vec<(String, Perm)> {
        let mut out: Vec<(String, Perm)> = def
            .grants
            .iter()
            .map(|g| (g.path.replace("{site}", &self.cfg.site), g.perm))
            .collect();
        out.extend(
            self.registry()
                .historian
                .sinks
                .iter()
                .filter(|(_, s)| s.link == def.id)
                .map(|(name, _)| (crate::history::sink_key(&self.cfg.site, name), Perm::Read)),
        );
        out
    }

    pub(super) fn requester_key_of(&self, id: &str) -> Option<VerifyingKey> {
        let secrets = self.secrets.for_link(id);
        let raw = secrets.get(wyrm_link_sdk::REQUESTER_KEY)?;
        let seed: [u8; 32] = raw[..].try_into().ok()?;
        Some(ed25519_dalek::SigningKey::from_bytes(&seed).verifying_key())
    }

    /// A link with grants gets its requester key as a link secret, created
    /// once (it goes away with the link's secrets).
    pub(super) fn ensure_requester_key(&self, def: &LinkDef) -> Result<(), Error> {
        if def.grants.is_empty() {
            return Ok(());
        }
        self.ensure_requester_seed(&def.id)
    }

    /// The requester key secret of `id`, created once.
    pub(super) fn ensure_requester_seed(&self, id: &str) -> Result<(), Error> {
        let name = wyrm_link_sdk::REQUESTER_KEY;
        if self.secrets.names(id).iter().any(|n| n == name) {
            return Ok(());
        }
        let mut seed = zeroize::Zeroizing::new([0u8; 32]);
        wyrm_core::rand::fill(&mut seed[..]).map_err(|e| e.to_string())?;
        self.secrets.set(id, name, &seed[..])?;
        info!(link = %id, "requester key created");
        Ok(())
    }

    /// The embedded scheduler's keys, made once. Keys the admin cannot save do not fail the
    /// broker's start (R22): it is logged at `error` and the broker runs without the scheduler.
    pub fn prepare_scheduler(&self) {
        let ok = self.cfg.scheduler
            && match self.ensure_builtin_keys(SCHEDULER_LINK) {
                Ok(()) => true,
                Err(e) => {
                    error!("scheduler: its keys are not saved ({e}): the broker runs without it");
                    false
                }
            };
        self.scheduler_keys
            .store(ok, std::sync::atomic::Ordering::SeqCst);
    }

    /// The embedded DQL link's keys, made once; as [`Self::prepare_scheduler`] (R22).
    pub fn prepare_dql(&self) {
        let ok = self.cfg.dql
            && match self.ensure_builtin_keys(DQL_LINK) {
                Ok(()) => true,
                Err(e) => {
                    error!("dql: its keys are not saved ({e}): the broker runs without it");
                    false
                }
            };
        self.dql_keys.store(ok, std::sync::atomic::Ordering::SeqCst);
    }

    /// The embedded DQL link runs: it is on and its keys are saved ([`Self::prepare_dql`]).
    pub fn dql_runs(&self) -> bool {
        self.dql_keys.load(std::sync::atomic::Ordering::SeqCst)
    }

    /// The embedded alarm link's keys (its store key), made once; as
    /// [`Self::prepare_scheduler`] (R22).
    pub fn prepare_alarm(&self) {
        let ok = self.cfg.alarm
            && match self.ensure_builtin_keys(ALARM_LINK) {
                Ok(()) => true,
                Err(e) => {
                    error!("alarm: its keys are not saved ({e}): the broker runs without it");
                    false
                }
            };
        self.alarm_keys
            .store(ok, std::sync::atomic::Ordering::SeqCst);
    }

    /// The embedded alarm link runs: it is on and its keys are saved ([`Self::prepare_alarm`]).
    pub fn alarm_runs(&self) -> bool {
        self.alarm_keys.load(std::sync::atomic::Ordering::SeqCst)
    }

    /// The embedded uplink's keys (its store key), made once; as [`Self::prepare_scheduler`].
    pub fn prepare_uplink(&self) {
        let ok = self.cfg.uplink
            && match self.ensure_builtin_keys(UPLINK_LINK) {
                Ok(()) => true,
                Err(e) => {
                    error!("uplink: its keys are not saved ({e}): the broker runs without it");
                    false
                }
            };
        self.uplink_keys
            .store(ok, std::sync::atomic::Ordering::SeqCst);
    }

    /// The embedded uplink runs: it is on and its keys are saved ([`Self::prepare_uplink`]).
    pub fn uplink_runs(&self) -> bool {
        self.uplink_keys.load(std::sync::atomic::Ordering::SeqCst)
    }

    /// The embedded scheduler runs: it is on and its keys are saved ([`Self::prepare_scheduler`]).
    pub fn scheduler_runs(&self) -> bool {
        self.scheduler_keys
            .load(std::sync::atomic::Ordering::SeqCst)
    }

    /// A built-in link (not in the registry, [`SCHEDULER_LINK`]) gets its
    /// requester key and store key as link secrets, each created once.
    fn ensure_builtin_keys(&self, id: &str) -> Result<(), Error> {
        self.ensure_requester_seed(id)?;
        self.ensure_store_key(id)
    }

    /// The link's store key (32 random bytes, secret `.store_key`): it seals
    /// the framework tree the link keeps in its `data_dir`. Created once; it
    /// goes away with the link's secrets.
    pub(super) fn ensure_store_key(&self, id: &str) -> Result<(), Error> {
        let name = wyrm_link_sdk::driver::persist::STORE_KEY;
        if self.secrets.names(id).iter().any(|n| n == name) {
            return Ok(());
        }
        let mut key = zeroize::Zeroizing::new([0u8; 32]);
        wyrm_core::rand::fill(&mut key[..]).map_err(|e| e.to_string())?;
        self.secrets.set(id, name, &key[..])
    }

    /// Secrets of one link for the SDK (embedded start, `hello` reply).
    fn link_secrets(&self, id: &str) -> wyrm_link_sdk::SecretStore {
        self.secrets
            .for_link(id)
            .into_iter()
            .map(|(k, v)| (k, wyrm_link_sdk::Secret::new(v.to_vec())))
            .collect()
    }

    /// `data_dir/links/<id>`; refuses ids that could leave that directory.
    pub(super) fn link_dir(&self, id: &str) -> Result<PathBuf, LinkError> {
        crate::registry::validate_link_id(id).map_err(LinkError::from)?;
        Ok(self.cfg.data_dir.join("links").join(id))
    }

    /// `data_dir/links/<id>/data`: the link's own private directory (mode
    /// 0700), created on demand and removed with the link. Embedded and
    /// process links get it; external links keep their state themselves.
    pub(super) fn link_data_dir(&self, id: &str) -> Result<PathBuf, LinkError> {
        crate::registry::validate_link_id(id).map_err(LinkError::from)?;
        let rel = Path::new("links").join(id).join("data");
        secret::create_missing_private(&self.cfg.data_dir)
            .and_then(|()| secret::private_dir(&self.cfg.data_dir, &rel))
            .map(|d| d.path().to_path_buf())
            .map_err(|e| LinkError::internal(e.to_string()))
    }

    /// Certificate for a remote link (CN = id) under `links/<id>/`.
    pub fn link_cert(&self, id: &str) -> Result<CertFiles, Error> {
        self.pki.issue(id, &[], false, &self.link_dir(id)?, "link")
    }

    /// Certificate for an operator tool (CN = `cn`) under `operators/`.
    pub fn operator_cert(&self, cn: &str) -> Result<CertFiles, Error> {
        self.pki
            .issue(cn, &[], false, &self.cfg.data_dir.join("operators"), cn)
    }

    /// The remote link `id`, when `token` is its token (`hello`).
    ///
    /// The check is an argon2id hash, tens of milliseconds of one core (most of a second
    /// in a debug build). It runs on the blocking pool: on the caller's worker it kept
    /// every task queued on that worker waiting, the answer of the admin's previous
    /// action among them. The caller still waits here, so `hello` keeps its place among
    /// the admin's requests; what other tasks changed meanwhile is read again, and a
    /// link that was removed or whose token was replaced during the check is refused.
    pub(crate) async fn link_of_token(&self, id: &str, token: &[u8]) -> Option<LinkDef> {
        let remote = |reg: Registry| reg.links.get(id).filter(|d| d.mode.is_remote()).cloned();
        let def = remote(self.registry())?;
        let (hash, token) = (
            def.token_hash.clone(),
            zeroize::Zeroizing::new(token.to_vec()),
        );
        let ok = tokio::task::spawn_blocking(move || secret::verify_token(&token, &hash))
            .await
            .unwrap_or(false);
        if !ok {
            return None;
        }
        remote(self.registry()).filter(|d| d.token_hash == def.token_hash)
    }

    /// Issue the token of a remote link into `links/<id>/token` (0600);
    /// external links also get it back once.
    pub(super) fn new_token_for(
        &self,
        id: &str,
        mode: Mode,
    ) -> Result<(String, Option<String>), LinkError> {
        if !mode.is_remote() {
            return Ok((String::new(), None));
        }
        let token = secret::new_token().map_err(|e| LinkError::internal(e.to_string()))?;
        let hash = secret::hash_token(&token).map_err(|e| LinkError::internal(e.to_string()))?;
        // 0600 file: the supervisor passes it to a process link; for an
        // external link the operator copies it to the device.
        secret::write_private(&self.link_dir(id)?.join("token"), token.as_bytes())
            .map_err(|e| LinkError::internal(e.to_string()))?;
        if mode == Mode::Process {
            return Ok((hash, None));
        }
        Ok((hash, Some(token.to_string())))
    }
}
