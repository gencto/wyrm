//! The link's OPC UA PKI on disk (`<data_dir>/opcua-pki`). async-opcua
//! reads the application instance certificate and key from files on every
//! connect, and keeps trusted/rejected server certificates in directories.
//!
//! ```text
//! own/app-<uri hash>.der        generated application certificate
//! private/app-<uri hash>.pem    its key (0600)
//! own/user-<pair hash>.der      a certificate given as `cert_pem`
//! private/user-<pair hash>.pem  its key (`key_pem`, 0600, plain text)
//! servers/<url hash>-<trust>/   trusted/ and rejected/ for one endpoint
//! ```
//!
//! `<trust>` is `pin-<hash>` (only the pinned certificate is trusted),
//! `tofu` (the first certificate seen is trusted, then only it) or `strict`
//! (nothing is trusted: a secured connection fails until a pin is given).
//! `<url hash>` is of the endpoint as [`crate::session::endpoint_key`]
//! normalises it.
//!
//! The `user-*` files exist only while a connection that names them opens
//! ([`KeyLease`]): async-opcua reads the key from its file when it builds
//! the client and the secure channel and for ActivateSession, and keeps it
//! in memory for channel renewals (its own reconnect is off), so the open
//! drops the lease once the session is active. [`sweep`] removes the ones
//! a stopped process left.
//!
//! First use counts only once a session was activated: then the store gets
//! the marker file `tofu-ok`. Until it has it, `prepare` empties `trusted/`
//! (the library stores an unknown certificate there before it checks host
//! name, validity and application URI, and an open can also be cut by its
//! timeout), so a refused first answer never pins the store.
//!
//! A first use is kept or it does not happen: before it, `prepare` writes
//! `tofu-pending` into the store (a store that takes no file refuses the
//! connect, before anything goes to the server), and `opened` renames it to
//! `tofu-ok`. When even that rename fails ([`NotKept`]), the connection does
//! not open again until an operator edits or starts it (`Conn::tofu_block`):
//! the next `prepare` would otherwise forget the certificate and trust any
//! server, with a full session (and the user's credentials) each time.

use opcua::crypto::{CertificateStore, PrivateKey, X509Data, X509Error, X509};
use std::collections::BTreeMap;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

/// One certificate generation at a time per process (two connections of
/// one link must not write two different certificates).
static GENERATE: Mutex<()> = Mutex::new(());

/// RSA key size of a generated application certificate.
const KEY_BITS: u32 = 2048;
/// Validity of a generated application certificate.
const DAYS: u32 = 3650;

/// Supplied key files in use, by key path: how many connections open
/// with them or have a session.
static IN_USE: Mutex<BTreeMap<PathBuf, usize>> = Mutex::new(BTreeMap::new());

/// One connection's use of the `user-*` files of a supplied `cert_pem` /
/// `key_pem`, for one open. The files are removed when the last use ends
/// (a session activated, an open failed or cut).
#[derive(Debug)]
pub struct KeyLease {
    cert: PathBuf,
    key: PathBuf,
}

impl Drop for KeyLease {
    fn drop(&mut self) {
        let mut used = IN_USE.lock().unwrap_or_else(|p| p.into_inner());
        let n = used.get(&self.key).copied().unwrap_or(1);
        if n > 1 {
            used.insert(self.key.clone(), n - 1);
        } else {
            used.remove(&self.key);
            // a private key that stays is named; `sweep` removes it at the next start
            for p in [&self.key, &self.cert] {
                if let Err(e) = fs::remove_file(p).or_else(wyrm_core::files::gone_ok) {
                    tracing::error!("{} stays: {e}", p.display());
                }
            }
        }
    }
}

wyrm_core::name_enum! {
    /// The directories of a PKI store.
    pub(crate) enum PkiDir as "pki directory" without codec {
        /// Our certificates.
        Own => "own",
        /// Their keys (0700).
        Private => "private",
        /// Certificates of peers we accept.
        Trusted => "trusted",
        /// Certificates of peers we refused.
        Rejected => "rejected",
    }
}

/// Remove the `user-*` files under `root` that no connection uses (left by
/// a process that stopped). Run at link start.
pub fn sweep(root: &Path) {
    let used = IN_USE.lock().unwrap_or_else(|p| p.into_inner());
    for dir in [PkiDir::Own, PkiDir::Private] {
        let Ok(entries) = fs::read_dir(root.join(dir.name())) else {
            continue;
        };
        for e in entries.flatten() {
            let path = e.path();
            let user = e
                .file_name()
                .to_str()
                .is_some_and(|n| n.starts_with("user-"));
            let key = path.with_extension("pem");
            let key = root
                .join(PkiDir::Private.name())
                .join(key.file_name().unwrap_or_default());
            if user && !used.contains_key(&key) {
                if let Err(e) = fs::remove_file(&path).or_else(wyrm_core::files::gone_ok) {
                    tracing::error!("{} stays: {e}", path.display());
                }
            }
        }
    }
}

/// What a connection opens with.
#[derive(Debug)]
pub struct Prepared {
    /// The certificate store's directory (trusted/, rejected/).
    pub store: PathBuf,
    /// The application instance certificate and key (absolute paths).
    pub cert: PathBuf,
    pub key: PathBuf,
    /// SHA-1 thumbprint of the application certificate (hex), as server
    /// trust lists show it.
    pub thumbprint: String,
    /// Trust the server's certificate when it is unknown (first use).
    pub trust_unknown: bool,
    /// The use of a supplied certificate's files (none for a generated one).
    pub lease: Option<KeyLease>,
}

/// The first-use marker of a store was not written (why, as the file system said).
#[derive(Debug)]
pub struct NotKept(String);

impl std::fmt::Display for NotKept {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "the first use is not kept: {}", self.0)
    }
}

impl std::error::Error for NotKept {}

/// The marker of a trust-on-first-use store whose first use made a session.
const TOFU_OK: &str = "tofu-ok";
/// Written by `prepare` before a first use: the proof the store keeps files,
/// renamed to [`TOFU_OK`] when the session is active.
const TOFU_PENDING: &str = "tofu-pending";

impl Prepared {
    /// `cert` (a server certificate) is in this store's `trusted/` and not
    /// in its `rejected/` (the library checks `rejected/` first).
    pub fn trusts(&self, cert: &X509) -> bool {
        let name = CertificateStore::cert_file_name(cert);
        self.store
            .join(PkiDir::Trusted.name())
            .join(&name)
            .is_file()
            && !self
                .store
                .join(PkiDir::Rejected.name())
                .join(&name)
                .is_file()
    }

    /// The library would take `cert`: it is trusted, or this is a first use
    /// (`trust_unknown`) and the certificate is not in `rejected/`. Before
    /// the first session a server that refuses this client stops the open
    /// before the library stores its certificate, so `trusts` alone would
    /// blame the server certificate.
    pub fn accepts(&self, cert: &X509) -> bool {
        let rejected = self
            .store
            .join(PkiDir::Rejected.name())
            .join(CertificateStore::cert_file_name(cert));
        self.trusts(cert) || (self.trust_unknown && !rejected.is_file())
    }

    /// A session was activated: a first-use store keeps what it trusts.
    /// `Err` when the marker that says so is not written: the next `prepare`
    /// would forget the certificate and trust any server again, so the
    /// caller does not use the session (the first use did not happen).
    pub fn opened(&self) -> Result<(), NotKept> {
        if self.trust_unknown {
            let ok = self.store.join(TOFU_OK);
            fs::rename(self.store.join(TOFU_PENDING), &ok)
                .map_err(|e| NotKept(format!("{}: {e}", ok.display())))?;
        }
        Ok(())
    }
}

/// Trust of the server's certificate.
pub enum Trust<'a> {
    Pin(&'a str),
    FirstUse,
    Strict,
}

/// What to prepare for one connection.
pub struct Request<'a> {
    pub url: &'a str,
    pub application_uri: &'a str,
    /// `cert_pem` + `key_pem` (both or neither).
    pub own: Option<(&'a str, &'a str)>,
    pub trust: Trust<'a>,
}

fn hash16(parts: &[&str]) -> String {
    let mut h = wyrm_core::hex::Sha256Stream::new();
    for p in parts {
        h.update(p.as_bytes());
        h.update([0u8]);
    }
    wyrm_core::hex::encode(&h.finish()[..8])
}

/// Why the files of a connection are not ready: the step that failed, with
/// the text of the file helper or of the library.
#[derive(Debug, thiserror::Error)]
pub enum PkiError {
    /// A directory or a file of the store; `what` names it.
    #[error("{what}: {error}")]
    Io {
        what: &'static str,
        error: std::io::Error,
    },
    /// The application's own certificate and key: given as PEM, or generated.
    #[error("{0}")]
    Own(String),
    #[error("server_cert_pem: not a PEM certificate")]
    PinNotPem,
    #[error("server_cert_pem: {0}")]
    Pin(String),
    /// The trust store's directories and files.
    #[error("{0}")]
    Store(String),
    #[error("the trust store keeps no file, so no first use: {0}")]
    NoFirstUse(String),
}

/// Prepare the files of one connection under `root`. Blocking (file I/O,
/// RSA key generation on first use): run it off the async workers.
pub fn prepare(root: &Path, r: &Request<'_>) -> Result<Prepared, PkiError> {
    let io = |what: &'static str, error: std::io::Error| PkiError::Io { what, error };
    fs::create_dir_all(root).map_err(|e| io("pki directory", e))?;
    let (cert, key, lease) = match r.own {
        Some((cert_pem, key_pem)) => {
            let lease = own_from_pem(root, cert_pem, key_pem).map_err(PkiError::Own)?;
            (lease.cert.clone(), lease.key.clone(), Some(lease))
        }
        None => {
            let (cert, key) = generated(root, r.application_uri).map_err(PkiError::Own)?;
            (cert, key, None)
        }
    };
    let x509 = CertificateStore::read_cert(&cert).map_err(PkiError::Own)?;
    let thumbprint = x509.thumbprint().as_hex_string();

    let trust = match r.trust {
        Trust::Pin(pem) => format!("pin-{}", hash16(&[pem])),
        Trust::FirstUse => "tofu".to_owned(),
        Trust::Strict => "strict".to_owned(),
    };
    let store = root
        .join("servers")
        .join(format!("{}-{trust}", hash16(&[r.url])));
    let trusted = store.join(PkiDir::Trusted.name());
    let rejected = store.join(PkiDir::Rejected.name());
    fs::create_dir_all(&trusted).map_err(|e| io("trusted directory", e))?;
    fs::create_dir_all(&rejected).map_err(|e| io("rejected directory", e))?;
    let trust_unknown = match r.trust {
        Trust::Pin(pem) => {
            let pin = X509::from_pem(pem.as_bytes()).map_err(|X509Error| PkiError::PinNotPem)?;
            let name = CertificateStore::cert_file_name(&pin);
            // Only the pin is trusted; the rejected list is checked first,
            // so the pin leaves it.
            clear_dir(&trusted).map_err(PkiError::Store)?;
            let was_rejected = rejected.join(&name);
            fs::remove_file(&was_rejected)
                .or_else(wyrm_core::files::gone_ok)
                .map_err(|e| io("rejected certificate", e))?;
            let der = pin.to_der().map_err(|e| PkiError::Pin(e.to_string()))?;
            write_file(&trusted.join(&name), &der, false).map_err(PkiError::Store)?;
            false
        }
        Trust::FirstUse => {
            let marker = store.join(TOFU_OK);
            if !marker.is_file() {
                // No session yet: what an earlier attempt stored is not
                // trusted (see the module doc).
                clear_dir(&trusted).map_err(PkiError::Store)?;
            }
            let empty = dir_is_empty(&trusted).map_err(PkiError::Store)?;
            if empty {
                // a marker that stayed would trust whatever comes first, unrecorded
                fs::remove_file(&marker)
                    .or_else(wyrm_core::files::gone_ok)
                    .map_err(|e| io("first-use marker", e))?;
                // a first use is kept or it does not happen: the store must take a
                // file now, before anything is sent to the server
                write_file(&store.join(TOFU_PENDING), b"", false).map_err(PkiError::NoFirstUse)?;
            }
            empty
        }
        Trust::Strict => false,
    };
    Ok(Prepared {
        store,
        cert,
        key,
        thumbprint,
        trust_unknown,
        lease,
    })
}

/// The store of a connection without security and without a `data_dir`: no
/// key or certificate is written, only the empty trust directories the
/// library wants. One directory per process, made new (mode 0700) under the
/// temp directory with a name no other user can take first.
pub fn plain_store() -> Result<PathBuf, PkiError> {
    static DIR: Mutex<Option<PathBuf>> = Mutex::new(None);
    let mut dir = DIR.lock().unwrap_or_else(|p| p.into_inner());
    let d = match dir.as_ref().filter(|d| d.is_dir()) {
        Some(d) => d.clone(),
        None => {
            let d = new_private_dir(&std::env::temp_dir(), "wyrm-opcua-none")
                .map_err(PkiError::Store)?;
            *dir = Some(d.clone());
            d
        }
    };
    for sub in [PkiDir::Trusted, PkiDir::Rejected] {
        fs::create_dir_all(d.join(sub.name())).map_err(|error| PkiError::Io {
            what: "pki directory",
            error,
        })?;
    }
    Ok(d)
}

/// A new directory `<parent>/<prefix>-<pid>-<nanos>-<n>`, created (not
/// found) by this process, mode 0700.
fn new_private_dir(parent: &Path, prefix: &str) -> Result<PathBuf, String> {
    let nanos = wyrm_core::clock::since_epoch().subsec_nanos();
    for n in 0..100u32 {
        let d = parent.join(format!("{prefix}-{}-{nanos}-{n}", std::process::id()));
        let mut b = fs::DirBuilder::new();
        #[cfg(unix)]
        {
            use std::os::unix::fs::DirBuilderExt;
            b.mode(0o700);
        }
        match b.create(&d) {
            Ok(()) => return Ok(d),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(format!("pki directory: {e}")),
        }
    }
    Err("pki directory: no free name in the temp directory".into())
}

fn clear_dir(dir: &Path) -> Result<(), String> {
    for e in fs::read_dir(dir).map_err(|e| format!("{}: {e}", dir.display()))? {
        let e = e.map_err(|e| format!("{}: {e}", dir.display()))?;
        // a certificate that stayed would still be trusted
        fs::remove_file(e.path())
            .or_else(wyrm_core::files::gone_ok)
            .map_err(|err| format!("{}: {err}", e.path().display()))?;
    }
    Ok(())
}

fn dir_is_empty(dir: &Path) -> Result<bool, String> {
    Ok(fs::read_dir(dir)
        .map_err(|e| format!("{}: {e}", dir.display()))?
        .next()
        .is_none())
}

/// Write `bytes` to `path` through a temporary file and a rename; a key is
/// readable by the owner only.
fn write_file(path: &Path, bytes: &[u8], private: bool) -> Result<(), String> {
    let err = |e: std::io::Error| format!("{}: {e}", path.display());
    if let Some(dir) = path.parent() {
        if private {
            private_dir(dir)?;
        } else {
            fs::create_dir_all(dir).map_err(err)?;
        }
    }
    // A new file each time: the mode applies only when the file is created.
    let tmp = path.with_extension("tmp");
    wyrm_core::files::discard(&tmp);
    let mut opts = fs::OpenOptions::new();
    opts.write(true).create_new(true);
    #[cfg(unix)]
    if private {
        use std::os::unix::fs::OpenOptionsExt;
        opts.mode(0o600);
    }
    #[cfg(not(unix))]
    let _ = private;
    let mut f = opts.open(&tmp).map_err(err)?;
    f.write_all(bytes).map_err(err)?;
    f.sync_all().map_err(err)?;
    drop(f);
    fs::rename(&tmp, path).map_err(err)
}

/// The directory of keys: created with mode 0700 (and set to it when it
/// exists), before any key goes in.
fn private_dir(dir: &Path) -> Result<(), String> {
    let err = |e: std::io::Error| format!("{}: {e}", dir.display());
    #[cfg(unix)]
    {
        use std::os::unix::fs::{DirBuilderExt, PermissionsExt};
        fs::DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(dir)
            .map_err(err)?;
        fs::set_permissions(dir, fs::Permissions::from_mode(0o700)).map_err(err)?;
    }
    #[cfg(not(unix))]
    fs::create_dir_all(dir).map_err(err)?;
    Ok(())
}

/// PEM text of DER bytes.
pub fn pem(label: &str, der: &[u8]) -> String {
    const B64: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut b64 = String::with_capacity(der.len() * 4 / 3 + 4);
    for chunk in der.chunks(3) {
        let n = chunk.len();
        let v = (u32::from(chunk[0]) << 16)
            | (u32::from(*chunk.get(1).unwrap_or(&0)) << 8)
            | u32::from(*chunk.get(2).unwrap_or(&0));
        for i in 0..4 {
            if i <= n {
                b64.push(B64[((v >> (18 - 6 * i)) & 63) as usize] as char);
            } else {
                b64.push('=');
            }
        }
    }
    let mut out = format!("-----BEGIN {label}-----\n");
    for line in b64.as_bytes().chunks(64) {
        out.push_str(std::str::from_utf8(line).unwrap_or(""));
        out.push('\n');
    }
    out.push_str(&format!("-----END {label}-----\n"));
    out
}

/// `key` is the private key of `cert`'s public key: a signature with it
/// verifies with the certificate.
pub fn key_matches(cert: &X509, key: &PrivateKey) -> bool {
    use opcua::crypto::KeySize;
    const PROBE: &[u8] = b"wyrm-opcua: does this key belong to this certificate";
    let Ok(public) = cert.public_key() else {
        return false;
    };
    let mut sig = vec![0u8; key.size()];
    let Ok(n) = key.sign_sha256(PROBE, &mut sig) else {
        return false;
    };
    public
        .verify_sha256(PROBE, &sig[..n.min(sig.len())])
        .unwrap_or(false)
}

/// `cert_pem`/`key_pem` as the files the library reads, for one use. The
/// files are named by both (two connections with one certificate and two
/// key texts never share a key file), and a key that is not the
/// certificate's is refused. The key's content never enters an error.
fn own_from_pem(root: &Path, cert_pem: &str, key_pem: &str) -> Result<KeyLease, String> {
    let cert = X509::from_pem(cert_pem.as_bytes())
        .map_err(|X509Error| "cert_pem: not a PEM certificate".to_owned())?;
    // the library's error is a bare name (`PKeyError`), never the key
    let key = PrivateKey::from_pem(key_pem.as_bytes())
        .map_err(|e| format!("key_pem: not a PEM RSA private key ({e})"))?;
    if !key_matches(&cert, &key) {
        return Err("key_pem does not belong to cert_pem (another public key)".to_owned());
    }
    let h = hash16(&[cert_pem, key_pem]);
    let cert_path = root.join(PkiDir::Own.name()).join(format!("user-{h}.der"));
    let key_path = root
        .join(PkiDir::Private.name())
        .join(format!("user-{h}.pem"));
    let der = cert.to_der().map_err(|e| format!("cert_pem: {e}"))?;
    // Written and counted under the lock: a last use that ends at the same
    // time removes the files before, never after, this write.
    let mut used = IN_USE.lock().unwrap_or_else(|p| p.into_inner());
    write_file(&cert_path, &der, false)?;
    write_file(&key_path, key_pem.as_bytes(), true)?;
    *used.entry(key_path.clone()).or_insert(0) += 1;
    Ok(KeyLease {
        cert: cert_path,
        key: key_path,
    })
}

/// A self-signed certificate (RSA 2048, 10 years, SAN `application_uri`
/// then `names`) written to `cert` (DER) and its key to `key` (PEM, 0600 in
/// a 0700 directory). Made in memory; the key file is created with its mode,
/// so it is never readable by others, not even for a moment.
fn make_self_signed(
    common_name: &str,
    application_uri: &str,
    names: Vec<String>,
    cert: &Path,
    key: &Path,
) -> Result<X509, String> {
    let data = X509Data {
        key_size: KEY_BITS,
        common_name: common_name.to_owned(),
        organization: "WYRM".to_owned(),
        organizational_unit: String::new(),
        country: String::new(),
        state: String::new(),
        alt_host_names: X509Data::alt_host_names(application_uri, Some(names), false, false, false),
        certificate_duration_days: DAYS,
    };
    let (x509, pkey) = X509::cert_and_pkey(&data)?;
    let key_der = pkey
        .to_der()
        .map_err(|e| format!("encode the private key: {e}"))?;
    write_file(key, pem("PRIVATE KEY", key_der.as_bytes()).as_bytes(), true)?;
    let der = x509
        .to_der()
        .map_err(|e| format!("encode the certificate: {e}"))?;
    write_file(cert, &der, false)?;
    Ok(x509)
}

/// The generated application certificate of `application_uri`, made on
/// first use (self-signed, RSA 2048, 10 years).
fn generated(root: &Path, application_uri: &str) -> Result<(PathBuf, PathBuf), String> {
    let h = hash16(&[application_uri]);
    let cert = root.join(PkiDir::Own.name()).join(format!("app-{h}.der"));
    let key = root
        .join(PkiDir::Private.name())
        .join(format!("app-{h}.pem"));
    let _one = GENERATE.lock().unwrap_or_else(|p| p.into_inner());
    if cert.is_file() && key.is_file() {
        return Ok((cert, key));
    }
    // The application URI first, then this host's names (no DNS lookups).
    make_self_signed(
        "WYRM OPC UA Client",
        application_uri,
        X509Data::computer_hostnames(),
        &cert,
        &key,
    )?;
    let thumb = CertificateStore::read_cert(&cert)
        .map(|c| c.thumbprint().as_hex_string())
        .unwrap_or_default();
    tracing::info!(
        path = %cert.display(),
        thumbprint = %thumb,
        "generated the OPC UA application certificate; trust it on the server"
    );
    Ok((cert, key))
}

// ---------- the server's own store (ADR 0066) ----------

/// A failed step of a server's certificate store; the text names the file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoreError(pub String);

impl std::fmt::Display for StoreError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for StoreError {}

/// The file in a server store that names the certificates written into
/// `trusted/` from `client_certs_pem` (so that a PEM taken out of the param
/// is trusted no more; a certificate trusted by `trust_client` is not in it).
const PINNED: &str = "pinned";

/// The store of a server connection, `<root>/server-<hash of the
/// application URI>`: `own/cert.der` + `private/private.pem` (generated on
/// first use: self-signed, RSA 2048, 10 years, SAN the application URI,
/// this host's names and `hosts`), `trusted/`, `rejected/`. `pins` (DER)
/// go into `trusted/`; those of an earlier open that are no longer pinned
/// leave it. Blocking: run it off the async workers.
pub fn server_store(
    root: &Path,
    application_uri: &str,
    hosts: &[String],
    pins: &[Vec<u8>],
) -> Result<PathBuf, StoreError> {
    server_store_in(root, application_uri, hosts, pins).map_err(StoreError)
}

fn server_store_in(
    root: &Path,
    application_uri: &str,
    hosts: &[String],
    pins: &[Vec<u8>],
) -> Result<PathBuf, String> {
    let dir = root.join(format!("server-{}", hash16(&[application_uri])));
    let io = |what: &Path, e: std::io::Error| format!("{}: {e}", what.display());
    let trusted = dir.join(PkiDir::Trusted.name());
    for d in [
        dir.join(PkiDir::Own.name()),
        trusted.clone(),
        dir.join(PkiDir::Rejected.name()),
    ] {
        fs::create_dir_all(&d).map_err(|e| io(&d, e))?;
    }
    private_dir(&dir.join(PkiDir::Private.name()))?;
    let cert = dir.join(PkiDir::Own.name()).join("cert.der");
    let key = dir.join(PkiDir::Private.name()).join("private.pem");
    {
        let _one = GENERATE.lock().unwrap_or_else(|p| p.into_inner());
        if !(cert.is_file() && key.is_file()) {
            let mut names = X509Data::computer_hostnames();
            for h in hosts {
                if !names.contains(h) {
                    names.push(h.clone());
                }
            }
            let x509 = make_self_signed("WYRM OPC UA Server", application_uri, names, &cert, &key)?;
            tracing::info!(
                path = %cert.display(),
                thumbprint = %x509.thumbprint().as_hex_string(),
                "generated the OPC UA server certificate; trust it on the clients"
            );
        }
    }
    // The pins of this open, by the file name the library looks for.
    let mut now = Vec::with_capacity(pins.len());
    for der in pins {
        let x = X509::from_der(der).map_err(|e| format!("a pinned client certificate: {e}"))?;
        let name = CertificateStore::cert_file_name(&x);
        write_file(&trusted.join(&name), der, false)?;
        now.push(name);
    }
    let list = dir.join(PINNED);
    let before = match fs::read_to_string(&list) {
        Ok(t) => t,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => String::new(),
        Err(e) => return Err(io(&list, e)),
    };
    for old in before.lines().filter(|l| !l.is_empty()) {
        // only plain file names that this store wrote
        if now.iter().any(|n| n == old) || old.contains(['/', '\\']) || old.starts_with('.') {
            continue;
        }
        let p = trusted.join(old);
        // a certificate that stayed would still be trusted
        fs::remove_file(&p)
            .or_else(wyrm_core::files::gone_ok)
            .map_err(|e| io(&p, e))?;
    }
    write_file(&list, now.join("\n").as_bytes(), false)?;
    Ok(dir)
}

/// A client certificate in `rejected/` of a server store.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rejected {
    pub file: String,
    /// SHA-1, lower-case hex.
    pub thumbprint: String,
}

/// The certificates a server refused (unknown clients). Blocking.
pub fn rejected(store: &Path) -> Result<Vec<Rejected>, StoreError> {
    let dir = store.join(PkiDir::Rejected.name());
    let err = |e: std::io::Error| StoreError(format!("{}: {e}", dir.display()));
    let mut out = Vec::new();
    let entries = match fs::read_dir(&dir) {
        Ok(e) => e,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(out),
        Err(e) => return Err(err(e)),
    };
    for e in entries {
        let path = e.map_err(err)?.path();
        let Some(file) = path.file_name().and_then(|n| n.to_str()).map(str::to_owned) else {
            continue;
        };
        if let Ok(x) = CertificateStore::read_cert(&path) {
            out.push(Rejected {
                file,
                thumbprint: x.thumbprint().as_hex_string().to_lowercase(),
            });
        }
    }
    out.sort_by(|a, b| a.file.cmp(&b.file));
    Ok(out)
}

/// Refused client certificates a server's store keeps.
pub const MAX_REJECTED: usize = 100;

/// Remove the oldest files of `rejected/` beyond [`MAX_REJECTED`]; how many
/// went. Blocking.
pub fn prune_rejected(store: &Path) -> Result<usize, StoreError> {
    let dir = store.join(PkiDir::Rejected.name());
    let err = |e: std::io::Error| StoreError(format!("{}: {e}", dir.display()));
    let mut files = Vec::new();
    for e in fs::read_dir(&dir).map_err(err)? {
        let e = e.map_err(err)?;
        match e.metadata().and_then(|m| m.modified()) {
            Ok(t) => files.push((t, e.path())),
            // moved to `trusted/` meanwhile
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => return Err(err(e)),
        }
    }
    files.sort_by(|a, b| b.cmp(a));
    let old = files.split_off(files.len().min(MAX_REJECTED));
    for (_, f) in &old {
        fs::remove_file(f)
            .or_else(wyrm_core::files::gone_ok)
            .map_err(err)?;
    }
    Ok(old.len())
}

/// Move the rejected certificate of `thumbprint` (hex, any case) to
/// `trusted/`. `Ok(false)`: no such certificate. Blocking.
pub fn trust_rejected(store: &Path, thumbprint: &str) -> Result<bool, StoreError> {
    let want = thumbprint.trim().to_lowercase();
    let Some(r) = rejected(store)?.into_iter().find(|r| r.thumbprint == want) else {
        return Ok(false);
    };
    let from = store.join(PkiDir::Rejected.name()).join(&r.file);
    let to = store.join(PkiDir::Trusted.name()).join(&r.file);
    fs::rename(&from, &to).map_err(|e| StoreError(format!("{}: {e}", from.display())))?;
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;
    use opcua::crypto::{ApplicationCertificateKind, CertificateStoreConfig};

    fn tmp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("wyrm-opcua-pki-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        d
    }

    #[cfg(unix)]
    fn mode(p: &Path) -> u32 {
        use std::os::unix::fs::PermissionsExt;
        fs::metadata(p).unwrap().permissions().mode() & 0o777
    }

    #[test]
    fn generated_key_is_private_from_the_start() {
        let root = tmp("gen");
        // a wide private/ dir and a stale temp file of another mode
        fs::create_dir_all(root.join("private")).unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(root.join("private"), fs::Permissions::from_mode(0o755)).unwrap();
            let h = hash16(&["urn:t"]);
            let stale = root.join("private").join(format!("app-{h}.tmp"));
            fs::write(&stale, b"x").unwrap();
            fs::set_permissions(&stale, fs::Permissions::from_mode(0o644)).unwrap();
        }
        let (cert, key) = generated(&root, "urn:t").unwrap();
        #[cfg(unix)]
        {
            assert_eq!(mode(&root.join("private")), 0o700);
            assert_eq!(mode(&key), 0o600);
        }
        let pem = fs::read_to_string(&key).unwrap();
        assert!(pem.starts_with("-----BEGIN PRIVATE KEY-----\n"));
        assert!(PrivateKey::from_pem(pem.as_bytes()).is_ok());
        assert!(CertificateStore::read_cert(&cert).is_ok());
        // the library reads them as its own
        let store = CertificateStore::new(
            &root.join("store"),
            CertificateStoreConfig::default().certificate_path(
                ApplicationCertificateKind::RSA,
                &cert,
                &key,
            ),
        );
        assert!(store
            .read_own_key_pair(ApplicationCertificateKind::RSA)
            .is_ok());
        drop(store);
        // made once
        let again = generated(&root, "urn:t").unwrap();
        assert_eq!(again, (cert, key));
        let _ = fs::remove_dir_all(&root);
    }

    /// First use counts once a session was made: a certificate an earlier
    /// attempt stored in `trusted/` is dropped until then.
    #[test]
    fn first_use_counts_after_a_session() {
        let root = tmp("tofu");
        let (cert_pem, key_pem) = test_keypair();
        let req = Request {
            url: "opc.tcp://h:4840/",
            application_uri: "urn:t",
            own: Some((&cert_pem, &key_pem)),
            trust: Trust::FirstUse,
        };
        let p = prepare(&root, &req).unwrap();
        assert!(p.trust_unknown);
        // the library stored the server's certificate, then the open failed
        let server = X509::from_pem(cert_pem.as_bytes()).unwrap();
        let name = CertificateStore::cert_file_name(&server);
        fs::write(
            p.store.join("trusted").join(&name),
            server.to_der().unwrap(),
        )
        .unwrap();
        assert!(p.trusts(&server));
        let p = prepare(&root, &req).unwrap();
        assert!(p.trust_unknown, "a failed first use does not pin");
        assert!(!p.trusts(&server));
        // this time a session was made: then only that certificate
        fs::write(
            p.store.join("trusted").join(&name),
            server.to_der().unwrap(),
        )
        .unwrap();
        p.opened().unwrap();
        let p = prepare(&root, &req).unwrap();
        assert!(!p.trust_unknown);
        assert!(p.trusts(&server));
        let _ = fs::remove_dir_all(&root);
    }

    /// Audit of #125: the first-use marker was written with `let _ =`. When it was not
    /// written, the session went on, and the next `prepare` cleared `trusted/` and trusted
    /// any server again. `opened` says so now, and the session is not used.
    #[cfg(unix)]
    #[test]
    fn a_first_use_that_is_not_kept_is_an_error() {
        use std::os::unix::fs::{MetadataExt, PermissionsExt};
        let root = std::env::temp_dir().join(format!("wyrm-opcua-tofu-ro-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let (cert_pem, key_pem) = test_keypair();
        let req = Request {
            url: "opc.tcp://h:4840/",
            application_uri: "urn:t",
            own: Some((&cert_pem, &key_pem)),
            trust: Trust::FirstUse,
        };
        let p = prepare(&root, &req).unwrap();
        assert!(p.trust_unknown);
        if fs::metadata(&p.store).unwrap().uid() == 0 {
            return; // root writes into a read-only directory: nothing to show
        }
        fs::set_permissions(&p.store, fs::Permissions::from_mode(0o500)).unwrap();
        let r = p.opened();
        fs::set_permissions(&p.store, fs::Permissions::from_mode(0o700)).unwrap();
        assert!(r.is_err(), "a marker that is not written is an error");
        let _ = fs::remove_dir_all(&root);
    }

    /// Re-audit of #125: with an unwritable store the marker failed only after a session,
    /// and every reconnect made a full session with a server nobody had checked. `prepare`
    /// now proves the store keeps files before a first use: no connect without it.
    #[cfg(unix)]
    #[test]
    fn an_unwritable_store_is_refused_before_a_first_use() {
        use std::os::unix::fs::{MetadataExt, PermissionsExt};
        let root = std::env::temp_dir().join(format!("wyrm-opcua-tofu-pre-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let (cert_pem, key_pem) = test_keypair();
        let req = Request {
            url: "opc.tcp://h:4840/",
            application_uri: "urn:t",
            own: Some((&cert_pem, &key_pem)),
            trust: Trust::FirstUse,
        };
        let p = prepare(&root, &req).unwrap();
        assert!(p.store.join(TOFU_PENDING).is_file());
        if fs::metadata(&p.store).unwrap().uid() == 0 {
            return; // root writes into a read-only directory: nothing to show
        }
        fs::remove_file(p.store.join(TOFU_PENDING)).unwrap();
        fs::set_permissions(&p.store, fs::Permissions::from_mode(0o500)).unwrap();
        let again = prepare(&root, &req);
        fs::set_permissions(&p.store, fs::Permissions::from_mode(0o700)).unwrap();
        let e = again.expect_err("no first use without a store that keeps files");
        assert!(matches!(e, PkiError::NoFirstUse(_)), "{e}");
        let _ = fs::remove_dir_all(&root);
    }

    /// Review 2026-11-16: the first-use marker and the cleared trust list were removed
    /// with `let _ =`. A marker that stays trusts whatever server answers next without a
    /// record of it; an entry of `trusted/` that stays is still trusted. Both are errors
    /// now. A non-empty directory at the name makes `remove_file` fail for any user.
    #[test]
    fn what_cannot_be_removed_from_the_trust_store_is_an_error() {
        let root = tmp("tofu-stuck");
        let (cert_pem, key_pem) = test_keypair();
        let req = Request {
            url: "opc.tcp://h:4840/",
            application_uri: "urn:t",
            own: Some((&cert_pem, &key_pem)),
            trust: Trust::FirstUse,
        };
        let p = prepare(&root, &req).unwrap();
        // a marker that is not a file: no session counted, and it cannot go
        fs::create_dir_all(p.store.join(TOFU_OK).join("x")).unwrap();
        let e = prepare(&root, &req).expect_err("the marker stays");
        assert!(
            matches!(
                e,
                PkiError::Io {
                    what: "first-use marker",
                    ..
                }
            ),
            "{e}"
        );
        fs::remove_dir_all(p.store.join(TOFU_OK)).unwrap();
        // an entry of trusted/ that cannot go
        fs::create_dir_all(p.store.join("trusted").join("stuck").join("x")).unwrap();
        assert!(prepare(&root, &req).is_err(), "trusted/ is not cleared");
        fs::remove_dir_all(p.store.join("trusted").join("stuck")).unwrap();
        assert!(prepare(&root, &req).is_ok());
        let _ = fs::remove_dir_all(&root);
    }

    fn test_keypair() -> (String, String) {
        let (x509, pkey) = X509::cert_and_pkey(&X509Data {
            key_size: 2048,
            common_name: "t".into(),
            organization: String::new(),
            organizational_unit: String::new(),
            country: String::new(),
            state: String::new(),
            alt_host_names: X509Data::alt_host_names("urn:t", None, false, false, false),
            certificate_duration_days: 1,
        })
        .unwrap();
        (
            pem("CERTIFICATE", &x509.to_der().unwrap()),
            pem("PRIVATE KEY", pkey.to_der().unwrap().as_bytes()),
        )
    }

    /// A key that is not the certificate's is refused; the files are named
    /// by certificate and key, so two connections never share one key file
    /// for different keys.
    #[test]
    fn supplied_key_must_belong_to_the_certificate() {
        let root = tmp("pair");
        let (cert_a, key_a) = test_keypair();
        let (_, key_b) = test_keypair();
        let e = own_from_pem(&root, &cert_a, &key_b).unwrap_err();
        assert!(e.contains("does not belong"), "{e}");
        assert!(!e.contains("PRIVATE KEY"), "{e}");
        assert!(
            !root.join("private").exists()
                || fs::read_dir(root.join("private")).unwrap().next().is_none()
        );
        let cert = X509::from_pem(cert_a.as_bytes()).unwrap();
        assert!(key_matches(
            &cert,
            &PrivateKey::from_pem(key_a.as_bytes()).unwrap()
        ));
        assert!(!key_matches(
            &cert,
            &PrivateKey::from_pem(key_b.as_bytes()).unwrap()
        ));
        let lease = own_from_pem(&root, &cert_a, &key_a).unwrap();
        let h = hash16(&[&cert_a, &key_a]);
        assert_eq!(
            lease.key,
            root.join("private").join(format!("user-{h}.pem"))
        );
        drop(lease);
        let _ = fs::remove_dir_all(&root);
    }

    /// Without a data_dir: a directory of this process, not a fixed name
    /// another user could make first.
    #[test]
    fn plain_store_is_private_to_the_process() {
        let a = plain_store().unwrap();
        assert_eq!(plain_store().unwrap(), a, "one per process");
        assert!(a.join("trusted").is_dir() && a.join("rejected").is_dir());
        let name = a.file_name().unwrap().to_string_lossy().into_owned();
        assert!(
            name.starts_with(&format!("wyrm-opcua-none-{}-", std::process::id())),
            "{name}"
        );
        #[cfg(unix)]
        assert_eq!(mode(&a), 0o700);
        // a name taken by someone else is never used
        let parent = tmp("taken");
        fs::create_dir_all(&parent).unwrap();
        let d = new_private_dir(&parent, "x").unwrap();
        let e = new_private_dir(&parent, "x").unwrap();
        assert_ne!(d, e);
        let _ = fs::remove_dir_all(&parent);
    }

    #[test]
    fn supplied_key_is_written_private() {
        let root = tmp("own");
        let (x509, pkey) = X509::cert_and_pkey(&X509Data {
            key_size: 2048,
            common_name: "t".into(),
            organization: String::new(),
            organizational_unit: String::new(),
            country: String::new(),
            state: String::new(),
            alt_host_names: X509Data::alt_host_names("urn:t", None, false, false, false),
            certificate_duration_days: 1,
        })
        .unwrap();
        let cert_pem = pem("CERTIFICATE", &x509.to_der().unwrap());
        let key_pem = pem("PRIVATE KEY", pkey.to_der().unwrap().as_bytes());
        let lease = own_from_pem(&root, &cert_pem, &key_pem).unwrap();
        let key = lease.key.clone();
        #[cfg(unix)]
        {
            assert_eq!(mode(&root.join("private")), 0o700);
            assert_eq!(mode(&key), 0o600);
        }
        assert_eq!(fs::read_to_string(&key).unwrap(), key_pem);
        // two uses: the files stay until the last one ends
        let second = own_from_pem(&root, &cert_pem, &key_pem).unwrap();
        drop(lease);
        assert!(key.is_file() && second.cert.is_file());
        let cert = second.cert.clone();
        drop(second);
        assert!(!key.exists() && !cert.exists(), "removed with the last use");
        // files a stopped process left are swept; files in use are not
        let kept = own_from_pem(&root, &cert_pem, &key_pem).unwrap();
        fs::write(root.join("private/user-0011223344556677.pem"), "k").unwrap();
        fs::write(root.join("own/user-0011223344556677.der"), "c").unwrap();
        sweep(&root);
        assert!(!root.join("private/user-0011223344556677.pem").exists());
        assert!(!root.join("own/user-0011223344556677.der").exists());
        assert!(kept.key.is_file() && kept.cert.is_file());
        drop(kept);
        // a bad key never shows in the error
        let e = own_from_pem(&root, &cert_pem, "secret-key-text").unwrap_err();
        assert!(!e.contains("secret-key-text"), "{e}");
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn rejected_certificates_are_bounded() {
        let store = tmp("rejected");
        let dir = store.join("rejected");
        fs::create_dir_all(&dir).unwrap();
        let t0 = std::time::SystemTime::now() - std::time::Duration::from_secs(10_000);
        for i in 0..MAX_REJECTED + 5 {
            let f = fs::File::create(dir.join(format!("{i:04}.der"))).unwrap();
            let secs = u64::try_from(i).unwrap();
            f.set_modified(t0 + std::time::Duration::from_secs(secs))
                .unwrap();
        }
        assert_eq!(prune_rejected(&store).unwrap(), 5);
        assert_eq!(fs::read_dir(&dir).unwrap().count(), MAX_REJECTED);
        assert!(!dir.join("0004.der").exists() && dir.join("0005.der").exists());
        assert_eq!(prune_rejected(&store).unwrap(), 0);
        let _ = fs::remove_dir_all(&store);
    }
}
