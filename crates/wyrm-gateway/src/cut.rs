//! A session for one project (ADR 0078 §4): what `POST /api/viewer-session` gives a browser
//! tab that a person opens on a viewer server. It reaches a list of keys at `read`, or
//! `write` when asked, and nothing else; what the person's roles give now bounds it at each
//! request. [`Rights`] is the one place both meet: every check of the proxy asks it, never
//! the grants of the roles alone.
//!
//! The sessions are kept in memory ([`Cuts`]): each ends with the session it was made from,
//! on a stop of the gateway, and is found by the hash of its token.

use crate::client::ClientAddr;
use crate::http::{
    body_map, cbor, field, map, required, text, ApiError, ApiResult, AppState, Auth,
};
use crate::{Amr, AuditEvent, Gateway, Grants, Principal, SessionClaims};
use axum::body::Bytes;
use axum::extract::{DefaultBodyLimit, State};
use axum::http::StatusCode;
use axum::routing::post;
use axum::Router;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine;
use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex, MutexGuard};
use wyrm_core::{Perm, Status, Value};
use zenoh::key_expr::keyexpr;

/// How a token of such a session begins: `.` is in no other session's token.
const PREFIX: &str = "viewer.";
/// Longest life; the session it comes from may end earlier.
const TTL_S: u64 = 12 * 3600;
const PER_PERSON: usize = 8;
const IN_ALL: usize = 256;
const MAX_KEYS: usize = 512;
const MAX_KEY: usize = 512;
const MAX_PROJECT: usize = 128;
const MAX_BODY: usize = 128 * 1024;

/// The levels a cut holds, from the highest down.
const LEVELS: [Perm; 3] = [Perm::Write, Perm::Read, Perm::List];

/// The keys a session for one project reaches.
#[derive(Debug, PartialEq, Eq)]
pub struct Cut {
    /// The entry of [`Cuts`].
    id: [u8; 32],
    project: String,
    /// As asked for, without repeats.
    keys: Vec<String>,
    /// Nodes alone, and nodes with all below them (without the `/**`): a key is looked up
    /// by itself and by its parents, so a value costs no walk over the keys.
    nodes: HashSet<String>,
    trees: HashSet<String>,
    write: bool,
}

/// Why a key is not one a cut can hold.
#[derive(Debug, PartialEq, Eq, thiserror::Error)]
enum CutKeyError {
    #[error("{0}: a node wy/<site>/<section>/…, or <node>/**")]
    Form(String),
    #[error("{0}: {1}")]
    Key(String, crate::ws::KeyRefused),
}

/// The node of a request key: up to its `~` suffix.
fn node_of(key: &str) -> &str {
    key.split_once("/~").map_or(key, |(node, _)| node)
}

impl Cut {
    fn new(
        gw: &Gateway,
        id: [u8; 32],
        project: String,
        keys: Vec<String>,
        write: bool,
    ) -> Result<Self, CutKeyError> {
        let mut c = Self {
            id,
            project,
            keys: Vec::with_capacity(keys.len()),
            nodes: HashSet::new(),
            trees: HashSet::new(),
            write,
        };
        for key in keys {
            let (node, set) = match key.strip_suffix("/**") {
                Some(n) => (n, &mut c.trees),
                None => (key.as_str(), &mut c.nodes),
            };
            // `wy/<site>` alone is a whole site: name the section
            if key.len() > MAX_KEY || node.split('/').count() < 3 {
                return Err(CutKeyError::Form(key.chars().take(MAX_KEY).collect()));
            }
            crate::ws::check_key(gw.site(), &gw.as_own(node), false)
                .map_err(|e| CutKeyError::Key(key.clone(), e))?;
            if set.insert(node.to_owned()) {
                c.keys.push(key);
            }
        }
        Ok(c)
    }

    pub fn project(&self) -> &str {
        &self.project
    }

    /// The highest level the cut gives on `key`, a full key of a request; asks nothing of
    /// the person's roles.
    pub fn level(&self, key: &str) -> Perm {
        let node = node_of(key);
        if self.nodes.contains(node) || self.in_tree(node) {
            self.on(node)
        } else {
            Perm::None
        }
    }

    /// `node` or a node above it is held with all below it.
    fn in_tree(&self, node: &str) -> bool {
        let mut at = node;
        loop {
            if self.trees.contains(at) {
                return true;
            }
            match at.rsplit_once('/') {
                Some((above, _)) => at = above,
                None => return false,
            }
        }
    }

    /// The level on a key the cut holds: the broker's own section is never written.
    fn on(&self, key: &str) -> Perm {
        if self.write && key.split('/').nth(2) != Some("sys") {
            Perm::Write
        } else {
            Perm::Read
        }
    }

    /// Some key of `pattern` (its node part) is held at `need`.
    fn any(&self, pattern: &str, need: Perm) -> bool {
        let Ok(p) = keyexpr::new(node_of(pattern)) else {
            return false;
        };
        self.keys
            .iter()
            .any(|k| self.on(k) >= need && keyexpr::new(k).is_ok_and(|k| k.intersects(p)))
    }

    /// Every key of `pattern` is held at `need`.
    fn covers(&self, pattern: &str, need: Perm) -> bool {
        let Ok(p) = keyexpr::new(node_of(pattern)) else {
            return false;
        };
        self.keys
            .iter()
            .any(|k| self.on(k) >= need && keyexpr::new(k).is_ok_and(|k| k.includes(p)))
    }
}

/// What a session may do: the grants of the person's roles now, and for a session of one
/// project its cut. Every method takes the key of the request itself; a downstream site's
/// key is held against the grants as the own site's ([`Gateway::as_own`]) and against the
/// cut as it is.
#[derive(Debug, Clone, PartialEq)]
pub struct Rights {
    grants: Grants,
    cut: Option<Arc<Cut>>,
}

impl From<Grants> for Rights {
    /// A full session: all the roles give.
    fn from(grants: Grants) -> Self {
        Self { grants, cut: None }
    }
}

impl Rights {
    /// The grants of the roles, which a cut may narrow: for what tells or signs them, never
    /// for a check.
    pub fn role_grants(&self) -> &Grants {
        &self.grants
    }

    pub fn cut(&self) -> Option<&Arc<Cut>> {
        self.cut.as_ref()
    }

    /// The highest level on any key.
    pub fn max(&self) -> Perm {
        match &self.cut {
            None => self.grants.max,
            Some(c) => self
                .grants
                .max
                .min(if c.write { Perm::Write } else { Perm::Read }),
        }
    }

    pub fn perm(&self, gw: &Gateway, key: &str) -> Perm {
        self.perm_as(&gw.as_own(key), key)
    }

    /// [`Rights::perm`] with the key as the own site's at hand.
    pub(crate) fn perm_as(&self, own: &str, key: &str) -> Perm {
        let cut = self.cut_level(key);
        if cut == Perm::None {
            return Perm::None;
        }
        self.grants.perm(own).min(cut)
    }

    /// What the cut leaves on `key` (`config` without one).
    pub(crate) fn cut_level(&self, key: &str) -> Perm {
        self.cut.as_ref().map_or(Perm::Config, |c| c.level(key))
    }

    /// Some part of `pattern` may be reachable at `need` ([`Grants::any`]); each key is
    /// checked after.
    pub fn any(&self, gw: &Gateway, pattern: &str, need: Perm) -> bool {
        self.cut.as_ref().is_none_or(|c| c.any(pattern, need))
            && self.grants.any(&gw.as_own(pattern), need)
    }

    /// All of `pattern` is at `need` or more ([`Grants::covers`]).
    pub fn covers(&self, gw: &Gateway, pattern: &str, need: Perm) -> bool {
        self.cut.as_ref().is_none_or(|c| c.covers(pattern, need))
            && self.grants.covers(&gw.as_own(pattern), need)
    }

    /// The keys of the cut with the highest level held on some part of each: its `grants`
    /// in `/api/me`.
    pub(crate) fn cut_grants(&self, gw: &Gateway) -> Vec<(String, Perm)> {
        let Some(c) = &self.cut else {
            return Vec::new();
        };
        let held = |key: &str, need: Perm| {
            let on = |suffix: &str| self.any(gw, &format!("{key}/{suffix}"), need);
            on("~meta") || on("~val") || on("~set") || on("~act/*")
        };
        c.keys
            .iter()
            .map(|k| {
                let level = LEVELS.iter().copied().find(|p| held(k, *p));
                (k.clone(), level.unwrap_or(Perm::None))
            })
            .collect()
    }
}

struct Entry {
    /// The session it was made from: this one lives while that one does.
    parent: SessionClaims,
    claims: SessionClaims,
    cut: Arc<Cut>,
    /// Order of making.
    n: u64,
}

/// The live sessions for one project, by the SHA-256 of their token.
#[derive(Default)]
pub(crate) struct Cuts(Mutex<Table>);

#[derive(Default)]
struct Table {
    by_token: HashMap<[u8; 32], Entry>,
    made: u64,
}

impl Cuts {
    fn lock(&self) -> MutexGuard<'_, Table> {
        self.0.lock().unwrap_or_else(|p| p.into_inner())
    }
}

/// `token` has the form of a session for one project; whether one lives is not asked.
pub(crate) fn is_cut_token(token: &str) -> bool {
    token.starts_with(PREFIX)
}

/// Why no session was made.
#[derive(Debug, thiserror::Error)]
enum CutError {
    #[error(transparent)]
    Key(#[from] CutKeyError),
    #[error("too many viewer sessions")]
    Full,
    #[error(transparent)]
    Random(#[from] crate::rng::NoRandomness),
}

impl From<CutError> for ApiError {
    fn from(e: CutError) -> Self {
        match e {
            CutError::Key(e) => Self::bad(e.to_string()),
            e => Self::new(StatusCode::SERVICE_UNAVAILABLE, Status::Busy, e.to_string()),
        }
    }
}

impl Gateway {
    /// Make a session for `project` from the full session `p`; its token and end.
    fn cut_session(
        &self,
        p: &Principal,
        project: String,
        keys: Vec<String>,
        write: bool,
    ) -> Result<(String, u64), CutError> {
        let token = format!(
            "{PREFIX}{}",
            URL_SAFE_NO_PAD.encode(crate::rng::bytes::<32>()?)
        );
        let id = wyrm_core::hex::sha256(&token);
        let cut = Arc::new(Cut::new(self, id, project, keys, write)?);
        let now = wyrm_core::clock::now_s();
        let claims = SessionClaims {
            jti: crate::session::new_jti()?,
            iat: now,
            exp: (now + TTL_S).min(p.claims.exp),
            amr: Amr::Viewer,
            // nobody proved anything for it
            auth_at: 0,
            ..p.claims.clone()
        };
        let exp = claims.exp;
        self.drop_dead_cuts(now);
        let mut t = self.cuts.lock();
        let mut mine: Vec<(u64, [u8; 32])> = t
            .by_token
            .iter()
            .filter(|(_, e)| e.parent.sub == p.name)
            .map(|(id, e)| (e.n, *id))
            .collect();
        mine.sort_unstable();
        // a new one ends the person's oldest
        let over = (mine.len() + 1).saturating_sub(PER_PERSON);
        for (_, id) in mine.iter().take(over) {
            t.by_token.remove(id);
        }
        if t.by_token.len() >= IN_ALL {
            return Err(CutError::Full);
        }
        t.made += 1;
        let n = t.made;
        t.by_token.insert(
            id,
            Entry {
                parent: p.claims.clone(),
                claims,
                cut,
                n,
            },
        );
        Ok((token, exp))
    }

    /// Forget the sessions that ended; with the table full also those whose parent did.
    fn drop_dead_cuts(&self, now: u64) {
        let parents: Vec<([u8; 32], SessionClaims)> = {
            let mut t = self.cuts.lock();
            t.by_token.retain(|_, e| now < e.claims.exp);
            if t.by_token.len() < IN_ALL {
                return;
            }
            let all = t.by_token.iter();
            all.map(|(id, e)| (*id, e.parent.clone())).collect()
        };
        for (id, parent) in parents {
            if self.resolve(parent).is_none() {
                self.cuts.lock().by_token.remove(&id);
            }
        }
    }

    /// The principal of the cut session `id`: its parent as it is now, narrowed.
    fn cut_principal(&self, id: &[u8; 32]) -> Option<Principal> {
        let (parent, claims, cut) = {
            let t = self.cuts.lock();
            let e = t.by_token.get(id)?;
            (e.parent.clone(), e.claims.clone(), e.cut.clone())
        };
        if wyrm_core::clock::now_s() >= claims.exp {
            return None;
        }
        let p = self.resolve(parent)?;
        Some(Principal {
            rights: Rights {
                cut: Some(cut),
                ..p.rights
            },
            claims,
            ..p
        })
    }

    /// The principal of `token`, a full session or one for one project: for the routes
    /// that serve both. Every other one asks [`Gateway::authenticate`].
    pub(crate) fn authenticate_any(&self, token: &str) -> Option<Principal> {
        if is_cut_token(token) {
            self.cut_principal(&wyrm_core::hex::sha256(token))
        } else {
            self.authenticate(token)
        }
    }

    /// `p` as it is now: its session may have ended, its roles changed.
    pub(crate) fn again(&self, p: &Principal) -> Option<Principal> {
        match p.rights.cut() {
            Some(c) => self.cut_principal(&c.id),
            None => self.resolve(p.claims.clone()),
        }
    }

    /// End the session for one project `p` is.
    pub(crate) fn end_cut(&self, p: &Principal, cut: &Cut, ip: ClientAddr) {
        if self.cuts.lock().by_token.remove(&cut.id).is_some() {
            self.audit(AuditEvent::ViewerSession {
                user: p.name.clone(),
                project: cut.project.clone(),
                keys: cut.keys.len(),
                write: cut.write,
                change: "ended",
                ip,
            });
        }
    }
}

impl Principal {
    /// The session opens a WebSocket: a person's own, or one for one project made from it.
    pub(crate) fn opens_socket(&self) -> bool {
        self.is_person() || self.rights.cut().is_some()
    }
}

/// `viewer` of `/api/me`: only a session for one project has it.
pub(crate) fn me_field(p: &Principal) -> Option<Value> {
    let c = p.rights.cut()?;
    Some(map([
        ("project", Value::from(c.project())),
        ("write", Value::Bool(c.write)),
    ]))
}

wyrm_core::name_enum! {
    /// The paths that take a session for one project; every other one refuses it.
    pub(crate) enum CutPath as "path open to a viewer session" without codec {
        Info => "/api/info",
        Me => "/api/me",
        SignOut => "/api/me/sign-out",
        Ticket => "/api/ws-ticket",
        Socket => "/api/ws",
    }
}

/// The refusal of every other path.
pub(crate) fn not_here() -> ApiError {
    ApiError::coded(
        StatusCode::FORBIDDEN,
        Status::PermissionDenied,
        "viewer_session",
        "a session for one project does not open this",
    )
}

pub(crate) fn routes() -> Router<AppState> {
    Router::new().route(
        "/api/viewer-session",
        post(create).layer(DefaultBodyLimit::max(MAX_BODY)),
    )
}

/// `POST /api/viewer-session {project, keys, write?}` → `{session, exp}`.
async fn create(
    State(st): State<AppState>,
    from: ClientAddr,
    Auth(p): Auth,
    body: Bytes,
) -> ApiResult {
    if !p.is_person() {
        return Err(ApiError::not_a_person());
    }
    let mut m = body_map(&body)?;
    let project = text(&mut m, "project")?;
    let keys: Vec<String> = required(&mut m, "keys", "array of text required")?;
    let write: bool = field(&mut m, "write", "bool")?.unwrap_or(false);
    if project.trim().is_empty()
        || project.chars().count() > MAX_PROJECT
        || project.chars().any(char::is_control)
    {
        return Err(ApiError::bad("project: 1 to 128 characters"));
    }
    if !(1..=MAX_KEYS).contains(&keys.len()) {
        return Err(ApiError::bad("keys: 1 to 512"));
    }
    let count = keys.len();
    let (session, exp) = st.gw.cut_session(&p, project.clone(), keys, write)?;
    st.gw.audit(AuditEvent::ViewerSession {
        user: p.name,
        project,
        keys: count,
        write,
        change: "created",
        ip: from,
    });
    Ok(cbor(
        StatusCode::OK,
        &map([("session", Value::Str(session)), ("exp", Value::UInt(exp))]),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use wyrm_core::ptok::Grant;

    fn gateway(name: &str) -> (Arc<Gateway>, std::path::PathBuf) {
        let dir = std::env::temp_dir().join(format!("wyrm-gw-cut-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let mut cfg = crate::GatewayConfig::new("s", &dir, "127.0.0.1:0".parse().unwrap());
        cfg.downstream_sites = vec!["edge".into()];
        (Gateway::open(cfg, b"test state key").unwrap(), dir)
    }

    fn cut(gw: &Gateway, keys: &[&str], write: bool) -> Result<Cut, CutKeyError> {
        let keys = keys.iter().map(|k| (*k).to_owned()).collect();
        Cut::new(gw, [0; 32], "p".into(), keys, write)
    }

    fn rights(grants: &[(&str, Perm)], c: Cut) -> Rights {
        let list = grants.iter().map(|(k, p)| Grant {
            k: (*k).into(),
            p: *p,
        });
        Rights {
            grants: Grants::new(list.collect()),
            cut: Some(Arc::new(c)),
        }
    }

    #[test]
    fn keys_of_a_cut_are_nodes_or_trees() {
        let (gw, dir) = gateway("keys");
        for good in [
            "wy/s/downstream/plc/t",
            "wy/s/downstream/plc/**",
            "wy/s/storage/**",
            "wy/s/dataflows",
            "wy/edge/downstream/plc/t",
        ] {
            assert!(cut(&gw, &[good], false).is_ok(), "{good}");
        }
        for bad in [
            "",
            "**",
            "wy/**",
            "wy/s",
            "wy/s/**",
            "wy/*/downstream/plc",
            "wy/s/*/plc/**",
            "wy/s/downstream/*/t",
            "wy/s/downstream/pl$*/t",
            "wy/s/downstream/**/t",
            "wy/s/downstream/plc/**/**",
            "wy/s/downstream/plc/~val",
            "wy/s/downstream/plc/~act/x",
            "wy/s/downstream/plc/",
            "wy/s//plc",
            "/wy/s/downstream",
            "wy/other/downstream/plc",
            "wx/s/downstream/plc",
        ] {
            assert!(cut(&gw, &[bad], false).is_err(), "{bad}");
        }
        let long = format!("wy/s/downstream/{}", "a".repeat(MAX_KEY));
        assert!(cut(&gw, &[&long], false).is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Every pair of roles and cut gives the lower of the two on every key and nothing
    /// outside the cut, and a pattern is never told more than its keys hold.
    #[test]
    fn a_cut_is_never_wider_than_the_roles_or_itself() {
        let (gw, dir) = gateway("model");
        let nodes = [
            "wy/s/downstream/plc",
            "wy/s/downstream/plc/t",
            "wy/s/downstream/plc/t/x",
            "wy/s/downstream/plc2",
            "wy/s/downstream",
            "wy/s/storage/a",
            "wy/s/sys/links/plc",
            "wy/edge/downstream/plc/t",
            "wy/edge/storage/a",
            "wy/other/downstream/plc/t",
        ];
        let suffixes = ["~meta", "~val", "~set", "~act/go"];
        let roles: [&[(&str, Perm)]; 5] = [
            &[("wy/s/**", Perm::Config)],
            &[("wy/s/downstream/**", Perm::Read)],
            &[
                ("wy/s/downstream/plc/t/**", Perm::None),
                ("wy/s/**", Perm::Write),
            ],
            &[("wy/s/downstream/plc/**", Perm::List)],
            &[],
        ];
        // (keys, the nodes among `nodes` they hold)
        let cuts: [(&[&str], &[usize]); 5] = [
            (&["wy/s/downstream/plc"], &[0]),
            (&["wy/s/downstream/plc/**"], &[0, 1, 2]),
            (&["wy/edge/downstream/**", "wy/s/storage/a"], &[7, 5]),
            (&["wy/s/sys/**", "wy/s/downstream/plc/t"], &[6, 1]),
            (&["wy/s/downstream/**"], &[0, 1, 2, 3, 4]),
        ];
        for grants in roles {
            for (keys, held) in cuts {
                for write in [false, true] {
                    let r = rights(grants, cut(&gw, keys, write).unwrap());
                    let full = Rights::from(r.grants.clone());
                    for (i, node) in nodes.iter().enumerate() {
                        for suffix in suffixes {
                            let key = format!("{node}/{suffix}");
                            let sys = node.contains("/sys/");
                            let bound = match (held.contains(&i), write && !sys) {
                                (false, _) => Perm::None,
                                (true, true) => Perm::Write,
                                (true, false) => Perm::Read,
                            };
                            let got = r.perm(&gw, &key);
                            assert_eq!(
                                got,
                                full.perm(&gw, &key).min(bound),
                                "{key} {keys:?} {write} {grants:?}"
                            );
                            assert!(got <= r.max());
                            for pattern in ["wy/s/**", "wy/s/downstream/**", "wy/edge/**"] {
                                let p = format!("{pattern}/{suffix}");
                                let within = keyexpr::new(pattern)
                                    .unwrap()
                                    .includes(keyexpr::new(*node).unwrap());
                                if within && got > Perm::None {
                                    assert!(r.any(&gw, &p, got), "{p} hides {key}");
                                }
                                if within && r.covers(&gw, &p, Perm::Read) {
                                    assert!(got >= Perm::Read, "{p} promises {key}");
                                }
                            }
                        }
                    }
                }
            }
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_grants_a_cut_tells_are_its_keys() {
        let (gw, dir) = gateway("told");
        let r = rights(
            &[
                ("wy/s/downstream/plc/secret/**", Perm::None),
                ("wy/s/downstream/**", Perm::Write),
            ],
            cut(
                &gw,
                &[
                    "wy/s/downstream/plc/**",
                    "wy/s/downstream/plc/secret",
                    "wy/s/storage/a",
                    "wy/edge/downstream/plc/t",
                    "wy/s/storage/a",
                ],
                true,
            )
            .unwrap(),
        );
        let told: Vec<_> = r.cut_grants(&gw).into_iter().map(|(_, p)| p).collect();
        assert_eq!(told, [Perm::Write, Perm::None, Perm::None, Perm::Write]);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
