//! Link tokens, key files and the internal CA.

use crate::eckey::EcKey;
use argon2::password_hash::{PasswordHash, PasswordHasher, PasswordVerifier, SaltString};
use argon2::Argon2;
use rcgen::{
    BasicConstraints, CertificateParams, CertificateSigningRequestParams, DnType,
    ExtendedKeyUsagePurpose, IsCa, Issuer, KeyUsagePurpose, PublicKeyData,
};
use std::io::Write;
use std::path::{Path, PathBuf};
use wyrm_core::clock::now_s_signed;
use zeroize::Zeroizing;

pub type Error = Box<dyn std::error::Error + Send + Sync>;

/// Write a file readable by the owner only (created fresh, 0600 on unix). A
/// directory of `path` that is missing is made 0700; one that exists is left
/// as it is (an operator's output directory). The file is created new (a
/// symlink in its place is not followed) and renamed into place. For a
/// directory that must itself be private, use [`private_dir`].
pub fn write_private(path: &Path, data: &[u8]) -> std::io::Result<()> {
    if let Some(dir) = path.parent() {
        create_missing_private(dir)?;
    }
    let tmp = path.with_extension("tmp");
    wyrm_core::files::discard(&tmp);
    {
        let mut opts = std::fs::OpenOptions::new();
        opts.write(true).create_new(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            opts.mode(0o600);
        }
        let mut f = opts.open(&tmp)?;
        f.write_all(data)?;
        f.sync_all()?;
    }
    std::fs::rename(&tmp, path)
}

/// The directories of `dir` that are missing, made 0700 (each of them);
/// existing ones are not changed.
pub fn create_missing_private(dir: &Path) -> std::io::Result<()> {
    let mut b = std::fs::DirBuilder::new();
    b.recursive(true);
    #[cfg(unix)]
    std::os::unix::fs::DirBuilderExt::mode(&mut b, 0o700);
    b.create(dir)
}

/// A directory only its owner enters, held open: what is written into it
/// through [`PrivateDir::write_file`] lands in this very directory, whatever
/// is swapped on its path afterwards.
#[derive(Debug)]
pub struct PrivateDir {
    path: PathBuf,
    #[cfg(unix)]
    fd: std::os::fd::OwnedFd,
}

fn refused(path: &Path, why: impl std::fmt::Display) -> std::io::Error {
    std::io::Error::new(
        std::io::ErrorKind::PermissionDenied,
        format!("{}: not a private directory: {why}", path.display()),
    )
}

/// `root/rel` as a private directory. `root` is the broker's own directory
/// (`data_dir`; it may be a symlink the operator set up) and must exist.
/// Each component of `rel` is made (0700) or opened below the held handle of
/// the one before, never through a symlink: a symlink or a non-directory on
/// the way is refused, not followed (a link's own data, `links/<id>/data/**`,
/// may hold symlinks it planted). The last directory must be owned by the
/// user this process runs as, and is set to 0700 through its open handle.
/// `rel` is plain segments only.
pub fn private_dir(root: &Path, rel: &Path) -> std::io::Result<PrivateDir> {
    let path = root.join(rel);
    for c in rel.components() {
        if !matches!(c, std::path::Component::Normal(_)) {
            return Err(refused(
                &path,
                "the path has a part that is not a plain name",
            ));
        }
    }
    #[cfg(unix)]
    {
        use rustix::fs::{fchmod, fstat, mkdirat, open, openat, Mode, OFlags};
        let dir_flags = OFlags::RDONLY | OFlags::DIRECTORY | OFlags::CLOEXEC;
        let mut fd = open(root, dir_flags, Mode::empty())
            .map_err(|e| std::io::Error::new(e.kind(), format!("{}: {e}", root.display())))?;
        for c in rel.components() {
            let name = c.as_os_str();
            match mkdirat(&fd, name, Mode::RWXU) {
                Ok(()) => {}
                Err(e) if e == rustix::io::Errno::EXIST => {}
                Err(e) => return Err(refused(&path, e)),
            }
            fd = openat(&fd, name, dir_flags | OFlags::NOFOLLOW, Mode::empty()).map_err(|e| {
                refused(
                    &path,
                    format!(
                        "{} is a symlink or not a directory ({e})",
                        name.to_string_lossy()
                    ),
                )
            })?;
        }
        let st = fstat(&fd).map_err(|e| refused(&path, e))?;
        let me = rustix::process::geteuid().as_raw();
        if st.st_uid != me {
            return Err(refused(
                &path,
                format!("owned by uid {}, not by this process's uid {me}", st.st_uid),
            ));
        }
        fchmod(&fd, Mode::RWXU).map_err(|e| refused(&path, e))?;
        Ok(PrivateDir { path, fd })
    }
    #[cfg(not(unix))]
    {
        std::fs::create_dir_all(&path)?;
        Ok(PrivateDir { path })
    }
}

/// Write `rel` (plain segments, a file name last) below `root` as
/// [`private_dir`] reaches its directory: never through a symlink, the
/// directory 0700 and this user's, the file 0600 through its handle.
pub fn write_private_under(root: &Path, rel: &Path, data: &[u8]) -> std::io::Result<()> {
    let (Some(dir), Some(name)) = (rel.parent(), rel.file_name().and_then(|n| n.to_str())) else {
        return Err(refused(&root.join(rel), "not a file name"));
    };
    private_dir(root, dir)?.write_file(name, data, false)
}

/// [`private_dir`] for a directory of the broker's own (backups, restore
/// points, staging): its parent is made if missing (0700) and trusted, the
/// directory itself is checked as [`private_dir`] does.
pub fn private_dir_of(dir: &Path) -> std::io::Result<PrivateDir> {
    let (Some(parent), Some(name)) = (dir.parent(), dir.file_name()) else {
        return Err(refused(dir, "no parent directory"));
    };
    create_missing_private(parent)?;
    private_dir(parent, Path::new(name))
}

impl PrivateDir {
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Write the file `name` (one plain name) in this directory: created new,
    /// 0600 or 0700 with `exec` (a symlink in its place is not followed),
    /// synced, and renamed into place, all through the held handle.
    pub fn write_file(&self, name: &str, data: &[u8], exec: bool) -> std::io::Result<()> {
        let mut parts = Path::new(name).components();
        let plain = matches!(
            (parts.next(), parts.next()),
            (Some(std::path::Component::Normal(n)), None) if n == std::ffi::OsStr::new(name)
        );
        if !plain {
            return Err(refused(
                &self.path,
                format!("{name:?} is not a plain file name"),
            ));
        }
        let tmp = format!("{name}.tmp");
        #[cfg(unix)]
        {
            use rustix::fs::{openat, renameat, unlinkat, AtFlags, Mode, OFlags};
            match unlinkat(&self.fd, tmp.as_str(), AtFlags::empty()) {
                Ok(()) => {}
                Err(e) if e == rustix::io::Errno::NOENT => {}
                Err(e) => return Err(e.into()),
            }
            let flags =
                OFlags::WRONLY | OFlags::CREATE | OFlags::EXCL | OFlags::NOFOLLOW | OFlags::CLOEXEC;
            let mode = if exec {
                Mode::RWXU
            } else {
                Mode::RUSR | Mode::WUSR
            };
            let fd = openat(&self.fd, tmp.as_str(), flags, mode)?;
            let mut f = std::fs::File::from(fd);
            f.write_all(data)?;
            f.sync_all()?;
            renameat(&self.fd, tmp.as_str(), &self.fd, name)?;
            Ok(())
        }
        #[cfg(not(unix))]
        {
            let _ = exec;
            write_private(&self.path.join(name), data)
        }
    }
}

/// 32 random bytes, hex encoded: the plaintext link token.
pub fn new_token() -> Result<Zeroizing<String>, Error> {
    let mut raw = Zeroizing::new([0u8; 32]);
    wyrm_core::rand::fill(raw.as_mut()).map_err(|e| e.to_string())?;
    Ok(Zeroizing::new(hex::encode(raw.as_ref())))
}

/// argon2id PHC string; the registry stores only this.
pub fn hash_token(token: &str) -> Result<String, Error> {
    // 16 bytes (the recommended salt length) from the one source; no panic when it fails
    let salt = SaltString::encode_b64(&wyrm_core::rand::bytes::<16>().map_err(|e| e.to_string())?)
        .map_err(|e| e.to_string())?;
    Ok(Argon2::default()
        .hash_password(token.as_bytes(), &salt)
        .map_err(|e| e.to_string())?
        .to_string())
}

pub fn verify_token(token: &[u8], hash: &str) -> bool {
    PasswordHash::new(hash)
        .map(|h| Argon2::default().verify_password(token, &h).is_ok())
        .unwrap_or(false)
}

/// Load a 32-byte key file, or create it.
pub fn load_or_create_key(path: &Path) -> Result<Zeroizing<Vec<u8>>, Error> {
    if let Ok(text) = std::fs::read_to_string(path) {
        let k = Zeroizing::new(hex::decode(text.trim())?);
        if k.len() != 32 {
            return Err(format!("{}: expected 32 bytes", path.display()).into());
        }
        return Ok(k);
    }
    let mut k = Zeroizing::new(vec![0u8; 32]);
    wyrm_core::rand::fill(&mut k).map_err(|e| e.to_string())?;
    write_private(path, hex::encode(&*k).as_bytes())?;
    Ok(k)
}

/// Certificate + key files of one identity.
#[derive(Debug, Clone)]
pub struct CertFiles {
    pub cert: PathBuf,
    pub key: PathBuf,
}

/// Internal CA (wiki "Транспорт"): `ca.pem` public, `ca.key` 0600.
pub struct Pki {
    dir: PathBuf,
    issuer: Issuer<'static, EcKey>,
    /// The DER of `ca.pem`: a kept certificate must verify under it.
    ca_der: Vec<u8>,
}

impl Pki {
    /// `dir` (`data_dir/pki`) is reached as [`private_dir_of`] does: its parent is
    /// the broker's own, `dir` itself is never a symlink, belongs to this user and
    /// is 0700; a new CA's files are written through its handle.
    pub fn open_or_create(dir: &Path) -> Result<Self, Error> {
        let pd = private_dir_of(dir)?;
        let (cert_p, key_p) = (dir.join("ca.pem"), dir.join("ca.key"));
        let (issuer, ca_der) = match (
            std::fs::read_to_string(&cert_p),
            std::fs::read_to_string(&key_p),
        ) {
            (Ok(cert), Ok(key)) => {
                let key = EcKey::from_pem(&key)?;
                let (_, block) = x509_parser::pem::parse_x509_pem(cert.trim().as_bytes())
                    .map_err(|e| format!("{}: {e}", cert_p.display()))?;
                (Issuer::from_ca_cert_pem(&cert, key)?, block.contents)
            }
            _ => {
                let key = EcKey::generate()?;
                let mut p = CertificateParams::new(Vec::<String>::new())?;
                p.distinguished_name.push(DnType::CommonName, "wyrm-ca");
                p.is_ca = IsCa::Ca(BasicConstraints::Constrained(0));
                p.key_usages = vec![KeyUsagePurpose::KeyCertSign, KeyUsagePurpose::CrlSign];
                p.not_after = rcgen::date_time_ymd(2046, 1, 1);
                let cert = p.self_signed(&key)?;
                pd.write_file("ca.key", key.pem().as_bytes(), false)?;
                pd.write_file("ca.pem", cert.pem().as_bytes(), false)?;
                (Issuer::new(p, key), cert.der().to_vec())
            }
        };
        Ok(Self {
            dir: dir.to_path_buf(),
            issuer,
            ca_der,
        })
    }

    pub fn ca_path(&self) -> PathBuf {
        self.dir.join("ca.pem")
    }

    /// Issue a certificate for `cn` into `out/<name>.{pem,key}`, or keep the one there while it
    /// is for `cn` and `sans`, has more than [`RENEW_BEFORE_S`] left (security review D-1: a
    /// certificate issued once and never renewed takes the site down after a year), the key
    /// beside it is its own and this CA signed it (a CA replaced by a restore has the same
    /// name). Issues in one process never interleave.
    /// `server`: TLS server auth with `sans` (IPs and DNS names).
    pub fn issue(
        &self,
        cn: &str,
        sans: &[String],
        server: bool,
        out: &Path,
        name: &str,
    ) -> Result<CertFiles, Error> {
        let terms = Terms {
            days: LEAF_DAYS,
            matching: SanMatch::Covers,
        };
        self.issue_matching(cn, sans, server, out, name, terms)
    }

    /// As [`Pki::issue`], but the one there is kept only while it names exactly `sans`: a
    /// name no longer asked for (an address the host lost) makes a new certificate.
    pub fn issue_exact(
        &self,
        cn: &str,
        sans: &[String],
        server: bool,
        out: &Path,
        name: &str,
    ) -> Result<CertFiles, Error> {
        let terms = Terms {
            days: LEAF_DAYS,
            matching: SanMatch::Exact,
        };
        self.issue_matching(cn, sans, server, out, name, terms)
    }

    pub fn issue_lasting(
        &self,
        cn: &str,
        sans: &[String],
        server: bool,
        out: &Path,
        name: &str,
        days: i64,
    ) -> Result<CertFiles, Error> {
        let terms = Terms {
            days,
            matching: SanMatch::Covers,
        };
        self.issue_matching(cn, sans, server, out, name, terms)
    }

    fn issue_matching(
        &self,
        cn: &str,
        sans: &[String],
        server: bool,
        out: &Path,
        name: &str,
        terms: Terms,
    ) -> Result<CertFiles, Error> {
        let files = CertFiles {
            cert: out.join(format!("{name}.pem")),
            key: out.join(format!("{name}.key")),
        };
        // one issue at a time in this process: two into the same directory (a rebuild's
        // new watch while the old one still writes) would leave the key of one beside the
        // certificate of the other
        let _one = ISSUING.lock().unwrap_or_else(|p| p.into_inner());
        if let (Ok(pem), Ok(key_pem)) = (
            std::fs::read_to_string(&files.cert),
            std::fs::read_to_string(&files.key).map(Zeroizing::new),
        ) {
            if still_good(&pem, cn, sans, terms.matching)
                && key_matches(&pem, &key_pem)
                && signed_by(&pem, &self.ca_der)
            {
                return Ok(files);
            }
        }
        let key = EcKey::generate()?;
        let p = leaf_params(cn, sans, server, terms.days)?;
        let cert = p.signed_by(&key, &self.issuer)?;
        // `out` (`pki`, `links/<id>`, `operators`) as a private directory: never
        // through a symlink, the key written through its handle
        let pd = private_dir_of(out)?;
        pd.write_file(&format!("{name}.key"), key.pem().as_bytes(), false)?;
        pd.write_file(&format!("{name}.pem"), cert.pem().as_bytes(), false)?;
        Ok(files)
    }

    /// Sign a downstream broker's request (ADR 0015): a certificate for
    /// `broker:<site>`, client auth, one year, made from fresh parameters
    /// (nothing the request asks for besides its key). Returns the PEM.
    pub fn sign_broker_csr(&self, site: &str, csr_pem: &str) -> Result<String, Error> {
        let csr = broker_csr_params(site, csr_pem)?;
        let p = leaf_params(&format!("broker:{site}"), &[], false, LEAF_DAYS)?;
        Ok(p.signed_by(&csr.public_key, &self.issuer)?.pem())
    }

    /// Sign the request of a viewer server (ADR 0078 §2): a certificate for `viewer:<id>`,
    /// server auth only, for `names` (IPs and DNS names), made from fresh parameters
    /// (nothing the request asks for besides its key). Valid from a day ago (a clock a
    /// little behind) and for [`VIEWER_DAYS`]: browsers refuse a server certificate whose
    /// whole period is longer than some 800 days, so not the 1975 of the other leaves.
    pub fn sign_viewer_csr(
        &self,
        id: &str,
        names: &[String],
        csr_pem: &str,
    ) -> Result<ViewerCert, ViewerCsrError> {
        let csr = viewer_csr_params(csr_pem)?;
        let failed = |e: &dyn std::fmt::Display| ViewerCsrError::Issue(e.to_string());
        let mut p = leaf_params(&format!("viewer:{id}"), names, true, VIEWER_DAYS)
            .map_err(|e| failed(&e))?;
        let (y, m, d) = day(-1).map_err(|e| failed(&e))?;
        p.not_before = rcgen::date_time_ymd(y, m, d);
        let cert = p
            .signed_by(&csr.public_key, &self.issuer)
            .map_err(|e| failed(&e))?;
        let pem = cert.pem();
        let not_after = cert_not_after(&pem)
            .and_then(|t| u64::try_from(t).ok())
            .ok_or_else(|| failed(&"the certificate does not read back"))?;
        Ok(ViewerCert {
            pem,
            ca: self.ca_der.clone(),
            not_after,
        })
    }
}

/// A viewer server's certificate ([`Pki::sign_viewer_csr`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ViewerCert {
    pub pem: String,
    /// The DER of the CA it chains to.
    pub ca: Vec<u8>,
    /// Unix seconds.
    pub not_after: u64,
}

/// Why a viewer server's request got no certificate.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ViewerCsrError {
    /// The request is larger than [`MAX_CSR`], does not parse or its signature is wrong.
    #[error("csr: {0}")]
    Request(String),
    #[error("viewer certificate: {0}")]
    Issue(String),
}

/// Days a viewer server's certificate lasts.
pub const VIEWER_DAYS: i64 = 90;

fn viewer_csr_params(csr_pem: &str) -> Result<CertificateSigningRequestParams, ViewerCsrError> {
    if csr_pem.len() > MAX_CSR {
        return Err(ViewerCsrError::Request("larger than 16 KiB".into()));
    }
    CertificateSigningRequestParams::from_pem(csr_pem.trim())
        .map_err(|e| ViewerCsrError::Request(e.to_string()))
}

/// The SPKI DER of the key a viewer server's request is for, its signature checked (the
/// sender holds the key).
pub fn viewer_csr_key(csr_pem: &str) -> Result<Vec<u8>, ViewerCsrError> {
    viewer_csr_params(csr_pem).map(|c| c.public_key.subject_public_key_info())
}

/// Days a leaf certificate lasts.
const LEAF_DAYS: i64 = 365;
/// A certificate with less than this left is issued again (and an enrolled broker asks again).
pub const RENEW_BEFORE_S: i64 = 30 * 86_400;

/// `not_after` (Unix seconds) of a PEM certificate; `None` if it does not parse.
pub fn cert_not_after(pem: &str) -> Option<i64> {
    let (_, block) = x509_parser::pem::parse_x509_pem(pem.trim().as_bytes()).ok()?;
    let cert = block.parse_x509().ok()?;
    Some(cert.validity().not_after.timestamp())
}

/// It has less than [`RENEW_BEFORE_S`] left, or cannot be read: time to issue it again.
pub fn cert_due(pem: &str) -> bool {
    cert_not_after(pem).is_none_or(|t| t - now_s_signed() < RENEW_BEFORE_S)
}

/// Held while a certificate is issued or kept (see [`Pki::issue`]).
static ISSUING: std::sync::Mutex<()> = std::sync::Mutex::new(());

/// The key in `key_pem` is the one of the certificate in `cert_pem`. Two files written one
/// after the other can be torn apart by a power cut: such a pair is issued again.
fn key_matches(cert_pem: &str, key_pem: &str) -> bool {
    use rcgen::PublicKeyData;
    let Ok(key) = EcKey::from_pem(key_pem) else {
        return false;
    };
    let Ok((_, block)) = x509_parser::pem::parse_x509_pem(cert_pem.trim().as_bytes()) else {
        return false;
    };
    let Ok(cert) = block.parse_x509() else {
        return false;
    };
    cert.public_key().raw == key.subject_public_key_info().as_slice()
}

/// The certificate in `cert_pem` was signed by the CA whose certificate is `ca_der`: its
/// issuer is that CA's subject and its signature verifies under that CA's key. Every site
/// CA is `CN=wyrm-ca`, so after a restore of another site's keys only the signature tells
/// a certificate of the old CA from one of the new.
pub fn signed_by(cert_pem: &str, ca_der: &[u8]) -> bool {
    let Ok((_, block)) = x509_parser::pem::parse_x509_pem(cert_pem.trim().as_bytes()) else {
        return false;
    };
    let Ok(cert) = block.parse_x509() else {
        return false;
    };
    let Ok((_, ca)) = x509_parser::parse_x509_certificate(ca_der) else {
        return false;
    };
    cert.issuer().as_raw() == ca.subject().as_raw()
        && cert.verify_signature(Some(ca.public_key())).is_ok()
}

/// How long a new certificate lasts and how a kept one's names must match.
#[derive(Debug, Clone, Copy)]
struct Terms {
    days: i64,
    matching: SanMatch,
}

/// How the names of a kept certificate must match the names asked for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SanMatch {
    /// It names every one asked for, and may name more.
    Covers,
    /// It names the ones asked for and no other.
    Exact,
}

/// A kept certificate is for `cn`, names `sans` as `matching` says and is not due.
fn still_good(pem: &str, cn: &str, sans: &[String], matching: SanMatch) -> bool {
    use x509_parser::extensions::GeneralName;
    let Ok((_, block)) = x509_parser::pem::parse_x509_pem(pem.trim().as_bytes()) else {
        return false;
    };
    let Ok(cert) = block.parse_x509() else {
        return false;
    };
    let named = cert
        .subject()
        .iter_common_name()
        .next()
        .and_then(|a| a.as_str().ok());
    if named != Some(cn) || cert_due(pem) {
        return false;
    }
    let have: Vec<String> = cert
        .subject_alternative_name()
        .ok()
        .flatten()
        .map(|e| {
            e.value
                .general_names
                .iter()
                .filter_map(|g| match g {
                    GeneralName::DNSName(d) => Some((*d).to_owned()),
                    GeneralName::IPAddress(b) => match b.len() {
                        4 => <[u8; 4]>::try_from(*b)
                            .ok()
                            .map(|a| std::net::IpAddr::from(a).to_string()),
                        16 => <[u8; 16]>::try_from(*b)
                            .ok()
                            .map(|a| std::net::IpAddr::from(a).to_string()),
                        _ => None,
                    },
                    _ => None,
                })
                .collect()
        })
        .unwrap_or_default();
    let want: std::collections::BTreeSet<String> = sans
        .iter()
        .map(|s| {
            s.parse::<std::net::IpAddr>()
                .map_or(s.clone(), |ip| ip.to_string())
        })
        .collect();
    match matching {
        SanMatch::Covers => want.iter().all(|s| have.contains(s)),
        SanMatch::Exact => want == have.into_iter().collect(),
    }
}

/// Parameters of a leaf certificate for `cn`: `days` from today.
fn leaf_params(
    cn: &str,
    sans: &[String],
    server: bool,
    days: i64,
) -> Result<CertificateParams, Error> {
    let mut p = CertificateParams::new(sans.to_vec())?;
    p.distinguished_name.push(DnType::CommonName, cn);
    p.extended_key_usages = vec![if server {
        ExtendedKeyUsagePurpose::ServerAuth
    } else {
        ExtendedKeyUsagePurpose::ClientAuth
    }];
    p.key_usages = vec![KeyUsagePurpose::DigitalSignature];
    p.not_before = rcgen::date_time_ymd(1975, 1, 1);
    let (y, m, d) = day(days)?;
    p.not_after = rcgen::date_time_ymd(y, m, d);
    Ok(p)
}

/// Year, month and day `days` from today.
fn day(days: i64) -> Result<(i32, u8, u8), std::num::TryFromIntError> {
    let (y, m, d) = civil_from_days(now_s_signed().div_euclid(86_400) + days);
    Ok((i32::try_from(y)?, u8::try_from(m)?, u8::try_from(d)?))
}

/// Largest certificate request accepted.
pub const MAX_CSR: usize = 16 * 1024;

/// A downstream broker's certificate request: one PEM request, signed by
/// its key (checked), for CN `broker:<site>` exactly.
fn broker_csr_params(site: &str, csr_pem: &str) -> Result<CertificateSigningRequestParams, Error> {
    if csr_pem.len() > MAX_CSR {
        return Err("csr: larger than 16 KiB".into());
    }
    let csr = CertificateSigningRequestParams::from_pem(csr_pem.trim())
        .map_err(|e| format!("csr: {e}"))?;
    let want = format!("broker:{site}");
    let cn = csr
        .params
        .distinguished_name
        .get(&DnType::CommonName)
        .map(dn_text);
    if cn.as_deref() != Some(want.as_str()) {
        return Err(format!("csr: for {}, not {want}", cn.unwrap_or_default()).into());
    }
    Ok(csr)
}

fn dn_text(v: &rcgen::DnValue) -> String {
    match v {
        rcgen::DnValue::Utf8String(s) => s.clone(),
        rcgen::DnValue::PrintableString(s) => s.as_str().to_owned(),
        rcgen::DnValue::Ia5String(s) => s.as_str().to_owned(),
        _ => String::new(),
    }
}

/// SHA-256 (hex) of the public key in a broker's certificate request: what
/// both administrators compare before Authorize.
pub fn broker_csr_key(site: &str, csr_pem: &str) -> Result<String, Error> {
    let csr = broker_csr_params(site, csr_pem)?;
    Ok(wyrm_core::hex::sha256_hex(
        csr.public_key.subject_public_key_info(),
    ))
}

/// A new key for this broker towards an upstream site: `(key PEM, SHA-256
/// of its public key)`. The key stays on this site (ADR 0015).
pub fn new_broker_key() -> Result<(Zeroizing<String>, String), Error> {
    let key = EcKey::generate()?;
    let sha = wyrm_core::hex::sha256_hex(key.subject_public_key_info());
    Ok((key.pem(), sha))
}

/// The certificate request of `broker:<site>` for the key `key_pem`.
pub fn broker_csr(site: &str, key_pem: &str) -> Result<String, Error> {
    let key = EcKey::from_pem(key_pem)?;
    let mut p = CertificateParams::new(Vec::<String>::new())?;
    p.distinguished_name
        .push(DnType::CommonName, format!("broker:{site}"));
    Ok(p.serialize_request(&key)?.pem()?)
}

pub(crate) use wyrm_core::time::civil_from_days;

#[cfg(test)]
mod tests {
    use super::*;

    /// #139: a whole chain signed by `EcKey` (the CA's own certificate and the
    /// leaves it issues) verifies through rustls/webpki, as a TLS server's and
    /// as a client's; a leaf of another CA, or for another name, does not.
    #[test]
    fn leaves_of_the_ca_verify_through_webpki() {
        use rustls::client::danger::ServerCertVerifier;
        use rustls_pki_types::pem::PemObject;
        use rustls_pki_types::{CertificateDer, ServerName, UnixTime};
        use std::sync::Arc;
        let base = std::env::temp_dir().join(format!("wyrm-webpki-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let (dir_a, dir_b) = (base.join("a/pki"), base.join("b/pki"));
        let (pki, other) = (
            Pki::open_or_create(&dir_a).unwrap(),
            Pki::open_or_create(&dir_b).unwrap(),
        );
        let mut roots = rustls::RootCertStore::empty();
        roots
            .add(CertificateDer::from_pem_file(dir_a.join("ca.pem")).unwrap())
            .unwrap();
        let roots = Arc::new(roots);
        let provider = Arc::new(rustls::crypto::ring::default_provider());
        let servers = rustls::client::WebPkiServerVerifier::builder_with_provider(
            roots.clone(),
            provider.clone(),
        )
        .build()
        .unwrap();
        let clients = rustls::server::WebPkiClientVerifier::builder_with_provider(roots, provider)
            .build()
            .unwrap();
        let out = base.join("out");
        let leaf = |pki: &Pki, server: bool, name: &str| {
            let files = pki
                .issue("broker:s", &["localhost".into()], server, &out, name)
                .unwrap();
            CertificateDer::from_pem_file(files.cert).unwrap()
        };
        let now = UnixTime::now();
        let host = ServerName::try_from("localhost").unwrap();
        servers
            .verify_server_cert(&leaf(&pki, true, "server"), &[], &host, &[], now)
            .unwrap();
        clients
            .verify_client_cert(&leaf(&pki, false, "client"), &[], now)
            .unwrap();
        let elsewhere = ServerName::try_from("other.example").unwrap();
        assert!(servers
            .verify_server_cert(&leaf(&pki, true, "server"), &[], &elsewhere, &[], now)
            .is_err());
        assert!(servers
            .verify_server_cert(&leaf(&other, true, "server-b"), &[], &host, &[], now)
            .is_err());
        assert!(clients
            .verify_client_cert(&leaf(&other, false, "client-b"), &[], now)
            .is_err());
        let _ = std::fs::remove_dir_all(&base);
    }

    /// A new site's CA and every new leaf are P-384; a CA made before on P-256
    /// is read, signs new P-384 leaves, and those verify through webpki.
    #[test]
    fn new_keys_are_p384_and_a_p256_ca_still_signs() {
        use crate::eckey::{Curve, EcKey};
        use rustls::client::danger::ServerCertVerifier;
        use rustls_pki_types::pem::PemObject;
        use rustls_pki_types::{CertificateDer, ServerName, UnixTime};
        use std::sync::Arc;
        let base = std::env::temp_dir().join(format!("wyrm-p384-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let curve_of = |key: &Path| {
            EcKey::from_pem(&std::fs::read_to_string(key).unwrap())
                .unwrap()
                .curve()
        };
        // a new site
        let new_dir = base.join("new/pki");
        let fresh = Pki::open_or_create(&new_dir).unwrap();
        assert_eq!(curve_of(&new_dir.join("ca.key")), Curve::P384);
        let out = base.join("out");
        let leaf = fresh
            .issue("broker:s", &["localhost".into()], true, &out, "new")
            .unwrap();
        assert_eq!(curve_of(&leaf.key), Curve::P384);
        // a site whose CA was made before, on P-256, as `open_or_create` made it then
        let old_dir = base.join("old/pki");
        let pd = private_dir_of(&old_dir).unwrap();
        let key = EcKey::generate_on(Curve::P256).unwrap();
        let mut p = CertificateParams::new(Vec::<String>::new()).unwrap();
        p.distinguished_name.push(DnType::CommonName, "wyrm-ca");
        p.is_ca = IsCa::Ca(BasicConstraints::Constrained(0));
        p.key_usages = vec![KeyUsagePurpose::KeyCertSign, KeyUsagePurpose::CrlSign];
        let cert = p.self_signed(&key).unwrap();
        pd.write_file("ca.key", key.pem().as_bytes(), false)
            .unwrap();
        pd.write_file("ca.pem", cert.pem().as_bytes(), false)
            .unwrap();
        let old = Pki::open_or_create(&old_dir).unwrap();
        assert_eq!(curve_of(&old_dir.join("ca.key")), Curve::P256);
        let leaf = old
            .issue("broker:s", &["localhost".into()], true, &out, "old")
            .unwrap();
        assert_eq!(curve_of(&leaf.key), Curve::P384);
        let mut roots = rustls::RootCertStore::empty();
        roots
            .add(CertificateDer::from_pem_file(old_dir.join("ca.pem")).unwrap())
            .unwrap();
        let servers = rustls::client::WebPkiServerVerifier::builder_with_provider(
            Arc::new(roots),
            Arc::new(rustls::crypto::ring::default_provider()),
        )
        .build()
        .unwrap();
        servers
            .verify_server_cert(
                &CertificateDer::from_pem_file(&leaf.cert).unwrap(),
                &[],
                &ServerName::try_from("localhost").unwrap(),
                &[],
                UnixTime::now(),
            )
            .unwrap();
        let _ = std::fs::remove_dir_all(&base);
    }

    /// A directory that others could read is made the owner's only.
    #[cfg(unix)]
    #[test]
    fn a_private_dir_is_the_owners_only() {
        use std::os::unix::fs::PermissionsExt;
        let dir = std::env::temp_dir().join(format!("wyrm-private-dir-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o755)).unwrap();
        std::fs::create_dir_all(dir.join("links/l1")).unwrap();
        std::fs::set_permissions(dir.join("links/l1"), std::fs::Permissions::from_mode(0o755))
            .unwrap();
        let pki = private_dir(&dir, Path::new("pki")).unwrap();
        private_dir(&dir, Path::new("")).unwrap();
        let deep = private_dir(&dir, Path::new("links/l1/data/a")).unwrap();
        for d in [dir.clone(), dir.join("pki"), dir.join("links/l1/data/a")] {
            let mode = std::fs::metadata(&d).unwrap().permissions().mode() & 0o777;
            assert_eq!(mode, 0o700, "{}", d.display());
        }
        // a file written through the handle is the owner's only and lands there
        pki.write_file("ca.key", b"key", false).unwrap();
        deep.write_file("run", b"#!", true).unwrap();
        let m = |p: &Path| std::fs::metadata(p).unwrap().permissions().mode() & 0o777;
        assert_eq!(m(&dir.join("pki/ca.key")), 0o600);
        assert_eq!(m(&dir.join("links/l1/data/a/run")), 0o700);
        assert_eq!(std::fs::read(dir.join("pki/ca.key")).unwrap(), b"key");
        assert!(pki.write_file("../x", b"", false).is_err());
        assert!(private_dir(&dir, Path::new("../x")).is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Audit of #125: `pki` (or a directory a link planted under its data) as a
    /// symlink to a directory the broker's own user owns was followed: the target
    /// was made 0700 and the keys landed outside `data_dir`. A symlink anywhere
    /// below the root is refused now, and nothing outside is touched.
    #[cfg(unix)]
    #[test]
    fn a_symlink_to_an_own_directory_is_not_a_private_dir() {
        use std::os::unix::fs::{symlink, PermissionsExt};
        let base = std::env::temp_dir().join(format!("wyrm-private-link-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let (data, outside) = (base.join("data"), base.join("outside"));
        std::fs::create_dir_all(data.join("links/l1/data")).unwrap();
        std::fs::create_dir_all(&outside).unwrap();
        std::fs::set_permissions(&outside, std::fs::Permissions::from_mode(0o755)).unwrap();
        symlink(&outside, data.join("pki")).unwrap();
        symlink(&outside, data.join("links/l1/data/sub")).unwrap();
        // as the last part and as a part on the way
        for rel in ["pki", "links/l1/data/sub", "links/l1/data/sub/deeper"] {
            let e = private_dir(&data, Path::new(rel)).unwrap_err();
            assert!(e.to_string().contains("symlink"), "{rel}: {e}");
        }
        // a file in the way is refused too
        std::fs::write(data.join("plain"), b"").unwrap();
        assert!(private_dir(&data, Path::new("plain")).is_err());
        let mode = std::fs::metadata(&outside).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode, 0o755, "the target is not touched");
        assert!(!outside.join("deeper").exists());
        let _ = std::fs::remove_dir_all(&base);
    }

    /// Re-audit of #125: a broker start made its CA through a symlinked `pki` (that `keys
    /// import` refuses), and certificates and peer keys too. The CA's directory, an issued
    /// identity's directory and the peer files are reached without following a symlink.
    #[cfg(unix)]
    #[test]
    fn the_ca_and_issued_keys_follow_no_symlink() {
        use std::os::unix::fs::{symlink, PermissionsExt};
        let base = std::env::temp_dir().join(format!("wyrm-pki-link-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let (data, outside) = (base.join("data"), base.join("outside"));
        std::fs::create_dir_all(&data).unwrap();
        std::fs::create_dir_all(&outside).unwrap();
        std::fs::set_permissions(&outside, std::fs::Permissions::from_mode(0o755)).unwrap();
        symlink(&outside, data.join("pki")).unwrap();
        let e = Pki::open_or_create(&data.join("pki"))
            .err()
            .map(|e| e.to_string());
        assert!(
            e.is_some_and(|e| e.contains("symlink")),
            "the CA is not made there"
        );
        assert!(!outside.join("ca.key").exists());
        // a real `pki`: the CA is made, 0700; an identity's directory as a symlink is refused
        std::fs::remove_file(data.join("pki")).unwrap();
        let pki = Pki::open_or_create(&data.join("pki")).unwrap();
        let mode = std::fs::metadata(data.join("pki"))
            .unwrap()
            .permissions()
            .mode()
            & 0o777;
        assert_eq!(mode, 0o700);
        std::fs::create_dir_all(data.join("links")).unwrap();
        symlink(&outside, data.join("links/l1")).unwrap();
        assert!(pki
            .issue("l1", &[], false, &data.join("links/l1"), "link")
            .is_err());
        assert!(!outside.join("link.key").exists());
        // the peer files below `data_dir` the same way
        symlink(&outside, data.join("pki/peers")).unwrap();
        let rel = Path::new("pki/peers/up.key");
        assert!(write_private_under(&data, rel, b"k").is_err());
        assert!(!outside.join("up.key").exists());
        assert_eq!(
            std::fs::metadata(&outside).unwrap().permissions().mode() & 0o777,
            0o755,
            "the target is not touched"
        );
        let _ = std::fs::remove_dir_all(&base);
    }

    /// ADR 0015: the downstream's request carries its key; the upstream
    /// signs `broker:<site>` for that key and nothing else.
    #[test]
    fn broker_requests_and_certificates() {
        let dir = std::env::temp_dir().join(format!("wyrm-pki-csr-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let pki = Pki::open_or_create(&dir).unwrap();
        let (key, sha) = new_broker_key().unwrap();
        let csr = broker_csr("edge", &key).unwrap();
        assert_eq!(broker_csr_key("edge", &csr).unwrap(), sha);
        assert!(
            broker_csr_key("plant", &csr).is_err(),
            "another site's name"
        );
        let pem = pki.sign_broker_csr("edge", &csr).unwrap();
        let (_, block) = x509_parser::pem::parse_x509_pem(pem.as_bytes()).unwrap();
        let cert = block.parse_x509().unwrap();
        let cn = cert.subject().iter_common_name().next().unwrap();
        assert_eq!(cn.as_str().unwrap(), "broker:edge");
        assert_eq!(wyrm_core::hex::sha256_hex(cert.public_key().raw), sha);
        // a request whose signature does not match is refused
        let mut bad = csr.clone();
        let mid = bad.len() / 2;
        bad.replace_range(mid..mid + 4, "AAAA");
        assert!(pki.sign_broker_csr("edge", &bad).is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// ADR 0078 §2: the certificate is for the record's id and names and the request's key,
    /// server auth only, 91 days in all; nothing the request asks for is in it.
    #[test]
    fn viewer_requests_and_certificates() {
        use x509_parser::prelude::GeneralName;
        let dir = std::env::temp_dir().join(format!("wyrm-pki-viewer-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let pki = Pki::open_or_create(&dir).unwrap();
        // a request that asks for more: another CN, another name, client auth, a CA
        let key = rcgen::KeyPair::generate_for(&rcgen::PKCS_ECDSA_P256_SHA256).unwrap();
        let mut ask = CertificateParams::new(vec!["gateway.example".to_owned()]).unwrap();
        ask.distinguished_name
            .push(DnType::CommonName, "broker:edge");
        ask.extended_key_usages = vec![ExtendedKeyUsagePurpose::ClientAuth];
        let csr = ask.serialize_request(&key).unwrap().pem().unwrap();
        assert_eq!(viewer_csr_key(&csr).unwrap(), key.subject_public_key_info());
        let names = vec!["10.0.0.7".to_owned(), "desk.example".to_owned()];
        let got = pki.sign_viewer_csr("ab12", &names, &csr).unwrap();
        assert!(signed_by(&got.pem, &got.ca));
        let (_, block) = x509_parser::pem::parse_x509_pem(got.pem.as_bytes()).unwrap();
        let cert = block.parse_x509().unwrap();
        let cn: Vec<_> = cert.subject().iter_common_name().collect();
        assert_eq!(cn.len(), 1);
        assert_eq!(cn[0].as_str().unwrap(), "viewer:ab12");
        assert_eq!(cert.public_key().raw, key.subject_public_key_info());
        let san = cert.subject_alternative_name().unwrap().unwrap();
        assert_eq!(
            san.value.general_names,
            [
                GeneralName::IPAddress(&[10, 0, 0, 7]),
                GeneralName::DNSName("desk.example")
            ]
        );
        let eku = cert.extended_key_usage().unwrap().unwrap().value;
        assert!(eku.server_auth && !eku.client_auth && !eku.any);
        assert!(!cert.is_ca());
        let v = cert.validity();
        assert_eq!(
            v.not_after.timestamp() - v.not_before.timestamp(),
            (VIEWER_DAYS + 1) * 86_400
        );
        assert!(v.not_before.timestamp() < now_s_signed());
        // not a request, a broken signature, too large
        assert!(viewer_csr_key("x").is_err());
        let mut bad = csr.clone();
        let mid = bad.len() / 2;
        bad.replace_range(mid..mid + 4, "AAAA");
        assert!(pki.sign_viewer_csr("ab12", &names, &bad).is_err());
        assert!(viewer_csr_key(&" ".repeat(MAX_CSR + 1)).is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Review D-1: a certificate close to its end, or for other names, is issued again; a
    /// fresh one for the same names is kept.
    #[test]
    fn certificates_are_renewed_before_they_end() {
        let dir = std::env::temp_dir().join(format!("wyrm-pki-renew-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let pki = Pki::open_or_create(&dir).unwrap();
        let out = dir.join("out");
        let sans = vec!["127.0.0.1".to_owned(), "localhost".to_owned()];
        let read = || std::fs::read_to_string(out.join("srv.pem")).unwrap();
        pki.issue_lasting("broker:s", &sans, true, &out, "srv", 10)
            .unwrap();
        let short = read();
        assert!(cert_due(&short));
        pki.issue("broker:s", &sans, true, &out, "srv").unwrap();
        let renewed = read();
        assert_ne!(renewed, short, "renewed");
        assert!(!cert_due(&renewed));
        assert!(cert_not_after(&renewed).unwrap() - now_s_signed() > 300 * 86_400);
        pki.issue("broker:s", &sans, true, &out, "srv").unwrap();
        assert_eq!(read(), renewed, "kept while fresh");
        // a new name in the SANs, or another CN: issued again
        let more = vec!["127.0.0.1".to_owned(), "edge.example".to_owned()];
        pki.issue("broker:s", &more, true, &out, "srv").unwrap();
        assert_ne!(read(), renewed);
        let again = read();
        pki.issue("broker:t", &more, true, &out, "srv").unwrap();
        assert_ne!(read(), again);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// `issue` keeps a certificate that names more than asked; `issue_exact` issues one
    /// for exactly the names asked (an address the host lost leaves the certificate), and
    /// keeps it while they stay.
    #[test]
    fn exact_issue_drops_names_no_longer_asked_for() {
        let dir = std::env::temp_dir().join(format!("wyrm-pki-exact-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let pki = Pki::open_or_create(&dir).unwrap();
        let out = dir.join("out");
        let read = || std::fs::read_to_string(out.join("srv.pem")).unwrap();
        let both = vec!["10.0.0.7".to_owned(), "host.local".to_owned()];
        let one = vec!["host.local".to_owned()];
        pki.issue("gateway:s", &both, true, &out, "srv").unwrap();
        let wide = read();
        pki.issue("gateway:s", &one, true, &out, "srv").unwrap();
        assert_eq!(read(), wide, "issue: a superset is kept");
        let files = pki
            .issue_exact("gateway:s", &one, true, &out, "srv")
            .unwrap();
        assert_eq!(files.cert, out.join("srv.pem"));
        let narrow = read();
        assert_ne!(narrow, wide, "issue_exact: a superset is issued again");
        pki.issue_exact("gateway:s", &one, true, &out, "srv")
            .unwrap();
        assert_eq!(read(), narrow, "issue_exact: the same names are kept");
        pki.issue_exact("gateway:s", &both, true, &out, "srv")
            .unwrap();
        assert_ne!(read(), narrow, "issue_exact: a new name is issued again");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A certificate another CA of the same name signed (a restore of another site's keys)
    /// is issued again by this one; one of this CA is kept, byte for byte.
    #[test]
    fn a_certificate_of_another_ca_is_issued_again() {
        let dir = std::env::temp_dir().join(format!("wyrm-pki-other-ca-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let old = Pki::open_or_create(&dir.join("old")).unwrap();
        let new = Pki::open_or_create(&dir.join("new")).unwrap();
        let out = dir.join("out");
        let read = || std::fs::read_to_string(out.join("srv.pem")).unwrap();
        let names = vec!["host.local".to_owned()];
        old.issue_exact("gateway:s", &names, true, &out, "srv")
            .unwrap();
        let of_old = read();
        assert!(signed_by(&of_old, &old.ca_der));
        assert!(!signed_by(&of_old, &new.ca_der), "same name, other key");
        new.issue_exact("gateway:s", &names, true, &out, "srv")
            .unwrap();
        let of_new = read();
        assert_ne!(of_new, of_old, "issued again by the new CA");
        assert!(signed_by(&of_new, &new.ca_der));
        new.issue_exact("gateway:s", &names, true, &out, "srv")
            .unwrap();
        assert_eq!(read(), of_new, "kept while the CA is the same");
        // a CA read back from its files is the same CA
        let again = Pki::open_or_create(&dir.join("new")).unwrap();
        assert_eq!(again.ca_der, new.ca_der);
        again
            .issue_exact("gateway:s", &names, true, &out, "srv")
            .unwrap();
        assert_eq!(read(), of_new, "kept after a restart");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A key that is not the certificate's (a power cut between the two writes) makes a
    /// new pair, even for the same names.
    #[test]
    fn a_torn_pair_is_issued_again() {
        use rcgen::PublicKeyData;
        let dir = std::env::temp_dir().join(format!("wyrm-pki-torn-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let pki = Pki::open_or_create(&dir).unwrap();
        let out = dir.join("out");
        let names = vec!["host.local".to_owned()];
        pki.issue_exact("gateway:s", &names, true, &out, "srv")
            .unwrap();
        let first = std::fs::read_to_string(out.join("srv.pem")).unwrap();
        pki.issue_exact("gateway:s", &names, true, &out, "srv")
            .unwrap();
        assert_eq!(std::fs::read_to_string(out.join("srv.pem")).unwrap(), first);
        // the key of another pair beside the certificate
        let other = EcKey::generate().unwrap();
        std::fs::write(out.join("srv.key"), other.pem().as_bytes()).unwrap();
        assert!(!key_matches(&first, &other.pem()));
        pki.issue_exact("gateway:s", &names, true, &out, "srv")
            .unwrap();
        let cert = std::fs::read_to_string(out.join("srv.pem")).unwrap();
        let key = std::fs::read_to_string(out.join("srv.key")).unwrap();
        assert_ne!(cert, first, "issued again");
        assert!(key_matches(&cert, &key), "a matching pair");
        let key = EcKey::from_pem(&key).unwrap();
        assert_ne!(
            key.subject_public_key_info(),
            other.subject_public_key_info()
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn civil_dates() {
        assert_eq!(civil_from_days(0), (1970, 1, 1));
        assert_eq!(civil_from_days(19_723), (2024, 1, 1));
        assert_eq!(civil_from_days(19_782), (2024, 2, 29));
    }

    #[test]
    fn tokens() {
        let t = new_token().unwrap();
        assert_eq!(t.len(), 64);
        let h = hash_token(&t).unwrap();
        assert!(h.starts_with("$argon2id$"));
        assert!(verify_token(t.as_bytes(), &h));
        assert!(!verify_token(b"wrong", &h));
        assert!(!verify_token(t.as_bytes(), "not a hash"));
    }
}
