//! The one-time setup code of a new broker (ADR 0051 §3 "First admin").
//!
//! A board image carries only the hash of a setup code, never the code: the
//! first person who presents the code makes the first admin, and the code is
//! used up. The code is 16 random bytes shown as RFC 4648 base32 without
//! padding (26 characters) in groups of four; its hash is SHA-256 over
//! [`LABEL`] and the 16 bytes. The pending hash is the file [`FILE`] in the
//! gateway's directory (0600), as lowercase hex.
//!
//! The code also proves the server to the client (ADR 0051, answer 3 of the owner:
//! the first trust goes through the code). While a setup is pending, `GET /api/info`
//! carries [`setup_proof`]: HMAC-SHA-256 keyed with the hash over [`PROOF_LABEL`] and
//! the DER of the CA it presents as `ca`. A client computes the hash from the typed code
//! and checks the proof against that CA ([`verify_setup_proof`]) before it sends the
//! code, then pins the CA. Only who holds the hash (the device, and the image it came
//! from) can make a proof for a CA, so the hash is kept like a secret of the image.
//!
//! The code, its hash and the proof are `wyrm_core::setup` (pure, shared with
//! `wyr image build` and the clients) and are re-exported here; this module keeps what
//! belongs to the gateway: the pending file, the refusals and the OS randomness.
//!
//! Neither the code nor its hash is ever logged.

use crate::client::ClientAddr;
use crate::http::{body_map, text, ApiError, ApiResult, AppState};
use crate::users::MAX_PASSWORD;
use crate::{rng, setup, write_private, AuditEvent, Error, Gateway, LoginError};
use axum::body::Bytes;
use axum::extract::State;
use axum::http::StatusCode;
use axum::response::IntoResponse;
use axum::routing::post;
use axum::Router;
use std::path::PathBuf;
use std::sync::atomic::Ordering;
use tracing::{info, warn};
use zeroize::Zeroizing;

pub use wyrm_core::setup::{
    code_hash, setup_proof, verify_setup_proof, CODE_BYTES, CODE_CHARS, LABEL, PROOF_LABEL,
};

/// The pending setup in the gateway's directory: the hash as lowercase hex.
pub const FILE: &str = "setup.hash";

/// Longest setup code a person may type (26 characters with spaces or `-` between the
/// groups); `setup::code_hash` refuses anything longer too.
const MAX_SETUP_CODE: usize = 128;

/// Why a setup step was refused.
#[derive(Debug, thiserror::Error)]
pub enum SetupError {
    /// No setup is pending: no setup file, or a user exists already.
    #[error("no setup is pending")]
    NoSetup,
    /// The code is not the pending one (or no code at all).
    #[error("wrong setup code")]
    WrongCode,
    /// The user or the setup hash was refused (name, password rules, hex).
    #[error("{0}")]
    Rejected(String),
    /// The user store or the setup file failed.
    #[error(transparent)]
    Store(#[from] Error),
}

impl SetupError {
    /// The wire code of the refusal (`code` of the reply), when it has one of its own;
    /// `Rejected` answers as the gateway's other refusals, `Store` as an internal error.
    pub fn code(&self) -> Option<&'static str> {
        match self {
            SetupError::NoSetup => Some("no_setup"),
            SetupError::WrongCode => Some("setup_code_wrong"),
            SetupError::Rejected(_) | SetupError::Store(_) => None,
        }
    }
}

/// A new setup code: 16 bytes from the OS, in groups of four characters joined by `-`,
/// and its hash. Fails when the OS gives no randomness.
pub fn new_code() -> Result<(String, [u8; 32]), rng::NoRandomness> {
    let bytes = Zeroizing::new(rng::bytes::<CODE_BYTES>()?);
    Ok(wyrm_core::setup::code_of(&bytes))
}

/// The pending hash in `text` (the setup file or an import): 64 hex digits of either
/// case, white space around them ignored.
pub(crate) fn read_hash(text: &str) -> Option<[u8; 32]> {
    wyrm_core::hex::decode_array::<32>(text.trim())
}

/// Equal hashes, compared in constant time.
pub(crate) fn same(a: &[u8; 32], b: &[u8; 32]) -> bool {
    use subtle::ConstantTimeEq;
    bool::from(a[..].ct_eq(&b[..]))
}

impl Gateway {
    /// A new broker waits for its first admin (ADR 0051 §3): `setup: true`, and with the CA
    /// it presents as `ca` the proof that the server holds the setup hash
    /// ([`setup::setup_proof`] over the same bytes): a client checks it before it sends
    /// the code.
    pub(crate) fn insert_setup(
        &self,
        m: &mut std::collections::BTreeMap<String, wyrm_core::Value>,
        ca: Option<&[u8]>,
    ) {
        use wyrm_core::Value;
        let Some(hash) = self.pending_now() else {
            return;
        };
        m.insert("setup".into(), Value::Bool(true));
        if let Some(ca) = ca {
            let proof = setup::setup_proof(&hash, ca);
            m.insert("setup_proof".into(), Value::Bytes(proof.to_vec()));
        }
    }

    /// Store the hash of a setup code (64 hex digits) as the pending setup
    /// (ADR 0051 §3), in place of one pending before: `false`, and nothing
    /// written, when a user exists.
    pub fn import_setup(&self, hash_hex: &str) -> Result<bool, SetupError> {
        let Some(hash) = setup::read_hash(hash_hex) else {
            return Err(SetupError::Rejected(
                "setup hash: expected 64 hex digits".into(),
            ));
        };
        let _held = self.setup.lock().unwrap_or_else(|p| p.into_inner());
        if self.any_user() {
            return Ok(false);
        }
        write_private(&self.setup_file(), wyrm_core::hex::encode(hash).as_bytes())
            .map_err(Error::Io)?;
        info!("gateway: setup code imported");
        Ok(true)
    }

    /// A setup is pending: its file holds a hash and no user exists. A file that cannot be
    /// read is logged with its path (never its content), once until it is read again, and
    /// is no setup; a damaged one is [`Gateway::settle_setup`]'s to report, once at start.
    pub fn setup_pending(&self) -> bool {
        self.pending_now().is_some()
    }

    /// The pending hash as [`Gateway::setup_pending`] sees it.
    fn pending_now(&self) -> Option<Zeroizing<[u8; 32]>> {
        if self.any_user() {
            return None;
        }
        match self.pending_setup() {
            Ok(p) => {
                self.setup_unreadable.store(false, Ordering::Relaxed);
                p.map(Zeroizing::new)
            }
            Err(SetupError::Store(Error::Io(e))) => {
                if !self.setup_unreadable.swap(true, Ordering::Relaxed) {
                    warn!(
                        path = %self.setup_file().display(),
                        error = %e,
                        "gateway: the setup file cannot be read (told once until it is read again)"
                    );
                }
                None
            }
            // the file was read: a damaged one is `settle_setup`'s to report, and the next
            // read error is told again
            Err(_) => {
                self.setup_unreadable.store(false, Ordering::Relaxed);
                None
            }
        }
    }

    /// At start, before the gateway serves (ADR 0051 §3): `true` when a setup is pending.
    /// A setup file beside a user (a restored backup, a crash between the admin and the
    /// removal of the file) is void and removed, whatever it holds. With no user, a file
    /// that is not a setup hash, or cannot be read, is the error, naming the file and
    /// never its content: the broker logs it, and the file stays for the operator.
    pub fn settle_setup(&self) -> Result<bool, SetupError> {
        let _held = self.setup.lock().unwrap_or_else(|p| p.into_inner());
        if self.any_user() {
            self.drop_setup("a user exists");
            return Ok(false);
        }
        Ok(self.pending_setup()?.is_some())
    }

    /// `POST /api/setup` from `ip`: [`Gateway::complete_setup`] within the budget of
    /// `/api/login` for `user` and `ip` (one limiter: a wrong code is a failed login, and
    /// failed logins lock the setup). Audited: a wrong code as a failed login
    /// (`setup_code_wrong`), the first admin as a user added by `setup`. Blocking (argon2).
    pub(crate) fn setup_from(
        &self,
        code: &str,
        user: &str,
        password: &str,
        ip: ClientAddr,
    ) -> Result<(), SetupRefused> {
        // again on this thread: requests in flight at once all passed the handler's check
        self.check_limit(user, ip).map_err(SetupRefused::Login)?;
        match self.complete_setup(code, user, password) {
            Ok(()) => {
                self.limiter.succeeded(user, ip);
                self.audit(AuditEvent::UserChanged {
                    by: "setup".into(),
                    user: user.into(),
                    change: "add",
                });
                Ok(())
            }
            Err(SetupError::WrongCode) => {
                self.limiter.failed(user, ip);
                self.audit(AuditEvent::LoginFailed {
                    user: user.into(),
                    ip,
                    reason: "setup_code_wrong",
                });
                Err(SetupRefused::Setup(SetupError::WrongCode))
            }
            Err(e) => Err(SetupRefused::Setup(e)),
        }
    }

    /// Make the first admin `user` with `password` when `code` is the pending
    /// setup code, and use the code up (ADR 0051 §3). A refused user name or
    /// password leaves the setup pending. Blocking (argon2).
    ///
    /// The check "no user yet" and the new admin are under the `setup` lock only, not
    /// under the users store's lock. That is safe because no other path makes a user
    /// without an admin while the gateway serves: the HTTP `add_user` needs an admin's
    /// session (so a user exists, and this answers `NoSetup`), `ensure_admin` runs at
    /// bootstrap before the gateway serves, `wyrmd user add` runs in another process that
    /// cannot open the store this gateway holds, and a broker restore replaces the users
    /// store only at the next start, before any store opens. A new path that makes a user
    /// with no admin before it must take the `setup` lock.
    pub fn complete_setup(&self, code: &str, user: &str, password: &str) -> Result<(), SetupError> {
        let _held = self.setup.lock().unwrap_or_else(|p| p.into_inner());
        if self.any_user() {
            // a restored backup, or a crash between the admin and the removal: void,
            // whatever the file holds
            self.drop_setup("a user exists");
            return Err(SetupError::NoSetup);
        }
        let Some(pending) = self.pending_setup()? else {
            return Err(SetupError::NoSetup);
        };
        let Some(given) = setup::code_hash(code) else {
            return Err(SetupError::WrongCode);
        };
        if !setup::same(&given, &pending) {
            return Err(SetupError::WrongCode);
        }
        self.add_user(user, password, vec!["admin".into()])
            .map_err(|e| match e {
                Error::Rejected(m) | Error::State(wyrm_state::StateError::Rejected(m)) => {
                    SetupError::Rejected(m)
                }
                e => SetupError::Store(e),
            })?;
        info!(user, "gateway: first admin made with the setup code");
        self.drop_setup("the code is used");
        Ok(())
    }

    fn any_user(&self) -> bool {
        !self.store().state().users.is_empty()
    }

    fn setup_file(&self) -> PathBuf {
        self.cfg.dir.join(setup::FILE)
    }

    /// The hash of the setup file; `None` without one.
    fn pending_setup(&self) -> Result<Option<[u8; 32]>, SetupError> {
        let path = self.setup_file();
        match std::fs::read_to_string(&path) {
            Ok(text) => setup::read_hash(&text).map(Some).ok_or_else(|| {
                SetupError::Store(Error::Config(format!(
                    "{}: not a setup hash",
                    path.display()
                )))
            }),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(SetupError::Store(Error::Io(e))),
        }
    }

    /// Remove the setup file. A file left is logged: it is void while a user
    /// exists, and the next setup step removes it again.
    fn drop_setup(&self, why: &str) {
        let path = self.setup_file();
        match std::fs::remove_file(&path) {
            Ok(()) => info!(why, "gateway: setup removed"),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => tracing::error!(
                path = %path.display(),
                error = %e,
                why,
                "gateway: the setup file stays (void while a user exists)"
            ),
        }
    }
}

/// Why `POST /api/setup` was refused: the login limiter, or the setup step itself.
#[derive(Debug)]
pub(crate) enum SetupRefused {
    /// The limiter of `/api/login` (`RateLimited`).
    Login(LoginError),
    Setup(SetupError),
}

pub(crate) fn routes() -> Router<AppState> {
    Router::new().route("/api/setup", post(setup))
}

/// `POST /api/setup {code, user, password}` (ADR 0051 §3), no session: the first admin of
/// a new broker from its one-time setup code → `204`. Refused: `409 no_setup`, `403
/// setup_code_wrong`, `400` for a user name or password `add_user` refuses, `429` from the
/// limiter of `/api/login` (the same budget per user and address).
async fn setup(State(st): State<AppState>, from: ClientAddr, body: Bytes) -> ApiResult {
    let mut m = body_map(&body)?;
    let code = Zeroizing::new(text(&mut m, "code")?);
    let user = text(&mut m, "user")?;
    let password = Zeroizing::new(text(&mut m, "password")?);
    if code.len() > MAX_SETUP_CODE || user.len() > 64 || password.len() > MAX_PASSWORD {
        return Err(ApiError::bad("code, user or password too long"));
    }
    // No setup (a broker with users, as most are): answered at once, without a hashing
    // permit, a blocking thread or a file removal. `complete_setup` checks again under
    // its lock for the calls that go on.
    if !st.gw.setup_pending() {
        return Err(SetupError::NoSetup.into());
    }
    // A locked caller never waits for (or holds) a hashing permit.
    st.gw.check_limit(&user, from)?;
    let _permit = st.gw.hashing.acquire().await?;
    let gw = st.gw.clone();
    tokio::task::spawn_blocking(move || gw.setup_from(&code, &user, &password, from)).await??;
    Ok(StatusCode::NO_CONTENT.into_response())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Gateway, GatewayConfig};
    use std::sync::Arc;

    const PASSWORD: &str = "a good long password";

    /// A gateway of its own (no server), its data in a directory of `name`.
    fn gateway(name: &str) -> (Arc<Gateway>, std::path::PathBuf) {
        let dir =
            std::env::temp_dir().join(format!("wyrm-gateway-setup-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let cfg = GatewayConfig::new("s", &dir, "127.0.0.1:0".parse().unwrap());
        (Gateway::open(cfg, b"test state key").unwrap(), dir)
    }

    fn hex(h: &[u8; 32]) -> String {
        wyrm_core::hex::encode(h)
    }

    /// The gateway's `new_code` draws from the OS: two codes differ, in the documented form.
    #[test]
    fn new_codes_differ() {
        let (a, hash_a) = new_code().unwrap();
        let (b, hash_b) = new_code().unwrap();
        assert_ne!(a, b);
        assert_ne!(hash_a, hash_b);
        assert_eq!(a.len(), CODE_CHARS + 6);
        assert_eq!(code_hash(&a), Some(hash_a));
    }

    #[test]
    fn setup_makes_one_admin() {
        let (gw, dir) = gateway("one-admin");
        let (code, hash) = new_code().unwrap();
        assert!(!gw.setup_pending());
        assert!(gw.import_setup(&hex(&hash)).unwrap());
        assert!(gw.setup_pending());
        let file = dir.join(FILE);
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = std::fs::metadata(&file).unwrap().permissions().mode();
            assert_eq!(mode & 0o777, 0o600);
        }

        gw.complete_setup(&code.to_lowercase(), "first", PASSWORD)
            .unwrap();
        let u = gw.user("first").unwrap();
        assert_eq!(u.roles, ["admin"]);
        assert!(!gw.setup_pending());
        assert!(!file.exists());

        // the code is used up
        let again = gw.complete_setup(&code, "second", PASSWORD).unwrap_err();
        assert!(matches!(again, SetupError::NoSetup), "{again:?}");
        assert_eq!(again.code(), Some("no_setup"));
        assert!(gw.user("second").is_none());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn wrong_code_keeps_the_setup() {
        let (gw, dir) = gateway("wrong-code");
        let (_, hash) = new_code().unwrap();
        let (other, _) = new_code().unwrap();
        assert!(gw.import_setup(&hex(&hash)).unwrap());
        for code in [other.as_str(), "", "not a code", "1111"] {
            let e = gw.complete_setup(code, "first", PASSWORD).unwrap_err();
            assert!(matches!(e, SetupError::WrongCode), "{e:?}");
            assert_eq!(e.code(), Some("setup_code_wrong"));
        }
        assert!(gw.setup_pending());
        assert!(gw.list_users().is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_refused_user_keeps_the_setup() {
        let (gw, dir) = gateway("refused-user");
        let (code, hash) = new_code().unwrap();
        assert!(gw.import_setup(&hex(&hash)).unwrap());
        for (user, password) in [("first", "short"), (".bad", PASSWORD)] {
            let e = gw.complete_setup(&code, user, password).unwrap_err();
            assert!(matches!(e, SetupError::Rejected(_)), "{e:?}");
            assert_eq!(e.code(), None);
        }
        assert!(gw.setup_pending());
        // the same code still works
        gw.complete_setup(&code, "first", PASSWORD).unwrap();
        assert_eq!(gw.user("first").unwrap().roles, ["admin"]);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn import_is_refused_with_a_user() {
        let (gw, dir) = gateway("import-user");
        gw.add_user("op", PASSWORD, vec!["admin".into()]).unwrap();
        let (code, hash) = new_code().unwrap();
        assert!(!gw.import_setup(&hex(&hash)).unwrap());
        assert!(!dir.join(FILE).exists());
        assert!(!gw.setup_pending());
        let e = gw.complete_setup(&code, "first", PASSWORD).unwrap_err();
        assert!(matches!(e, SetupError::NoSetup), "{e:?}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_setup_file_beside_a_user_is_void_and_removed() {
        // a restored backup, or a crash between the admin and the removal
        let (gw, dir) = gateway("void-file");
        let (code, hash) = new_code().unwrap();
        assert!(gw.import_setup(&hex(&hash)).unwrap());
        gw.add_user("op", PASSWORD, vec!["admin".into()]).unwrap();
        assert!(!gw.setup_pending());
        let e = gw.complete_setup(&code, "first", PASSWORD).unwrap_err();
        assert!(matches!(e, SetupError::NoSetup), "{e:?}");
        assert!(gw.user("first").is_none());
        assert!(!dir.join(FILE).exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_broken_setup_file_beside_a_user_is_void_and_removed() {
        let (gw, dir) = gateway("void-broken");
        let (code, _) = new_code().unwrap();
        std::fs::write(dir.join(FILE), b"not a hash").unwrap();
        gw.add_user("op", PASSWORD, vec!["admin".into()]).unwrap();
        let e = gw.complete_setup(&code, "first", PASSWORD).unwrap_err();
        assert!(matches!(e, SetupError::NoSetup), "{e:?}");
        assert!(!dir.join(FILE).exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A setup file that cannot be read is no setup, and is told once (not at every
    /// `/api/info`) until it is read again.
    #[test]
    fn an_unreadable_setup_file_is_told_once() {
        use std::sync::atomic::Ordering;
        let (gw, dir) = gateway("unreadable");
        let file = dir.join(FILE);
        // a directory where the file should be: every read fails, not as "not found"
        std::fs::create_dir_all(&file).unwrap();
        assert!(!gw.setup_pending());
        assert!(gw.setup_unreadable.load(Ordering::Relaxed), "told");
        assert!(!gw.setup_pending());
        assert!(
            gw.setup_unreadable.load(Ordering::Relaxed),
            "not told again"
        );
        std::fs::remove_dir(&file).unwrap();
        assert!(!gw.setup_pending());
        assert!(
            !gw.setup_unreadable.load(Ordering::Relaxed),
            "read again: a later failure is told again"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn settle_at_start() {
        let (gw, dir) = gateway("settle");
        let file = dir.join(FILE);
        assert!(!gw.settle_setup().unwrap());
        let (_, hash) = new_code().unwrap();
        assert!(gw.import_setup(&hex(&hash)).unwrap());
        assert!(gw.settle_setup().unwrap());
        // damaged, no user: the error names the file, which stays for the operator
        std::fs::write(&file, b"not a hash").unwrap();
        let e = gw.settle_setup().unwrap_err();
        assert!(matches!(e, SetupError::Store(_)), "{e:?}");
        assert!(e.to_string().contains(FILE), "{e}");
        assert!(
            !e.to_string().contains("not a hash"),
            "never the content: {e}"
        );
        assert!(file.exists());
        assert!(!gw.setup_pending());
        // the recovery: a new code's hash replaces the damaged file
        let (code, hash2) = new_code().unwrap();
        assert!(gw.import_setup(&hex(&hash2)).unwrap());
        assert!(gw.settle_setup().unwrap());
        gw.complete_setup(&code, "first", PASSWORD).unwrap();
        assert!(!file.exists());
        // beside a user: void and removed, damaged or not
        std::fs::write(&file, b"not a hash").unwrap();
        assert!(!gw.settle_setup().unwrap());
        assert!(!file.exists());
        assert!(gw.import_setup(&hex(&hash)).is_ok_and(|done| !done));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn import_takes_hex_of_32_bytes_only() {
        let (gw, dir) = gateway("import-hex");
        let (_, hash) = new_code().unwrap();
        for bad in ["", "zz", &hex(&hash)[..62], &format!("{}00", hex(&hash))] {
            let e = gw.import_setup(bad).unwrap_err();
            assert!(matches!(e, SetupError::Rejected(_)), "{e:?}");
        }
        assert!(!gw.setup_pending());
        // upper case and a newline around it, as a file holds it
        assert!(gw
            .import_setup(&format!("{}\n", hex(&hash).to_uppercase()))
            .unwrap());
        assert!(gw.setup_pending());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn two_setups_at_once_make_one_admin() {
        let (gw, dir) = gateway("race");
        let (code, hash) = new_code().unwrap();
        assert!(gw.import_setup(&hex(&hash)).unwrap());
        let done: Vec<bool> = std::thread::scope(|s| {
            let runs: Vec<_> = (0..4)
                .map(|i| {
                    let (gw, code) = (&gw, &code);
                    s.spawn(move || gw.complete_setup(code, &format!("u{i}"), PASSWORD).is_ok())
                })
                .collect();
            runs.into_iter().map(|r| r.join().unwrap()).collect()
        });
        assert_eq!(done.iter().filter(|d| **d).count(), 1);
        assert_eq!(gw.list_users().len(), 1);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
