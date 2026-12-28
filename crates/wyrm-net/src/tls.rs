//! Client TLS on rustls with the ring provider of [`wyrm_core::tls`], never the process
//! default (aws-lc is not used). Errors never carry key material.

use rustls::client::danger::{HandshakeSignatureValid, ServerCertVerified, ServerCertVerifier};
use rustls::crypto::CryptoProvider;
use rustls::{DigitallySignedStruct, SignatureScheme};
use rustls_pki_types::pem::{self, PemObject};
use rustls_pki_types::{CertificateDer, PrivateKeyDer, ServerName, UnixTime};
use std::sync::{Arc, OnceLock};

pub use rustls::{ClientConfig, RootCertStore};

/// The host's CA store gave no certificate; the text holds its errors, ` (…)`, if any.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("no CA certificates on this host{0}")]
pub struct NoSystemRoots(pub String);

/// Why a PEM text gives no root certificates.
#[derive(Debug, thiserror::Error)]
pub enum RootsError {
    #[error("{0}")]
    Pem(#[source] pem::Error),
    #[error("{0}")]
    Certificate(#[source] rustls::Error),
    #[error("no certificate")]
    Empty,
}

/// The CA certificates of the host, read once per process (blocking file I/O, or
/// Security.framework on macOS). A failure is not kept, so a later call tries again.
pub fn system_roots() -> Result<Arc<RootCertStore>, NoSystemRoots> {
    static ROOTS: OnceLock<Arc<RootCertStore>> = OnceLock::new();
    if let Some(r) = ROOTS.get() {
        return Ok(r.clone());
    }
    let found = rustls_native_certs::load_native_certs();
    let errors: Vec<String> = found.errors.iter().map(ToString::to_string).collect();
    let roots = roots_of(found.certs, &errors)?;
    Ok(ROOTS.get_or_init(|| Arc::new(roots)).clone())
}

/// The root store of the certificates found, or why there is none.
fn roots_of(
    certs: Vec<CertificateDer<'static>>,
    errors: &[String],
) -> Result<RootCertStore, NoSystemRoots> {
    let mut roots = RootCertStore::empty();
    roots.add_parsable_certificates(certs);
    if !roots.is_empty() {
        return Ok(roots);
    }
    Err(NoSystemRoots(if errors.is_empty() {
        String::new()
    } else {
        format!(" ({})", errors.join("; "))
    }))
}

/// The Mozilla roots built into the binary.
pub fn public_roots() -> RootCertStore {
    let mut roots = RootCertStore::empty();
    roots.extend(webpki_roots::TLS_SERVER_ROOTS.iter().cloned());
    roots
}

/// Add every certificate of a PEM text to `roots`; how many there were.
pub fn add_pem(roots: &mut RootCertStore, text: &[u8]) -> Result<usize, RootsError> {
    let mut n = 0usize;
    for cert in CertificateDer::pem_slice_iter(text) {
        roots
            .add(cert.map_err(RootsError::Pem)?)
            .map_err(RootsError::Certificate)?;
        n = n.saturating_add(1);
    }
    Ok(n)
}

/// The certificates of a PEM text alone; one without any is refused.
pub fn pem_roots(text: &[u8]) -> Result<Arc<RootCertStore>, RootsError> {
    let mut roots = RootCertStore::empty();
    if add_pem(&mut roots, text)? == 0 {
        return Err(RootsError::Empty);
    }
    Ok(Arc::new(roots))
}

/// Why the usual roots of a connection, [`roots`], are not there.
#[derive(Debug, thiserror::Error)]
pub enum TrustError {
    #[error("ca_pem: {0}")]
    CaPem(#[from] RootsError),
    #[error("{0}: give ca_pem")]
    System(#[from] NoSystemRoots),
}

/// The usual roots of a connection: `ca_pem` alone when given, else the host's.
pub fn roots(ca_pem: &str) -> Result<Arc<RootCertStore>, TrustError> {
    if ca_pem.trim().is_empty() {
        return Ok(system_roots()?);
    }
    Ok(pem_roots(ca_pem.as_bytes())?)
}

/// Whose certificate a client takes.
#[derive(Debug, Clone)]
pub enum Trust {
    /// One that these roots signed, for the server's name.
    Roots(Arc<RootCertStore>),
    /// Any at all (`insecure_skip_verify`); the handshake's signatures are still checked.
    AnyCertificate,
}

impl From<RootCertStore> for Trust {
    fn from(roots: RootCertStore) -> Self {
        Self::Roots(Arc::new(roots))
    }
}

/// A client certificate and its private key.
pub struct Identity {
    chain: Vec<CertificateDer<'static>>,
    key: PrivateKeyDer<'static>,
}

/// Why there is no client certificate. The texts never show the key.
#[derive(Debug, thiserror::Error)]
pub enum IdentityError {
    #[error("cert_pem: {0}")]
    Certificate(&'static str),
    #[error("cert_pem: no certificate")]
    NoCertificate,
    #[error("key_pem: not a PEM private key: {0}")]
    Key(&'static str),
}

impl Identity {
    pub fn from_pem(cert: &[u8], key: &[u8]) -> Result<Self, IdentityError> {
        let chain = CertificateDer::pem_slice_iter(cert)
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| IdentityError::Certificate(pem_why(&e)))?;
        if chain.is_empty() {
            return Err(IdentityError::NoCertificate);
        }
        let key =
            PrivateKeyDer::from_pem_slice(key).map_err(|e| IdentityError::Key(pem_why(&e)))?;
        Ok(Self { chain, key })
    }
}

/// Why a PEM text did not read, without its content: two of the library's errors carry a
/// line of the text, and the text may be a private key (also where a certificate belongs).
pub fn pem_why(e: &pem::Error) -> &'static str {
    use pem::Error as E;
    match e {
        E::MissingSectionEnd { .. } => "a section has no END line",
        E::IllegalSectionStart { .. } => "a BEGIN line is malformed",
        E::Base64Decode(_) => "the base64 does not decode",
        E::NoItemsFound => "no such section in it",
        E::SectionTooLarge => "a section is too large",
        _ => "unreadable",
    }
}

/// A client's TLS config (TLS 1.2 and 1.3). `http1` offers `http/1.1` by ALPN. It fails
/// when the certificate and the key of `identity` do not belong together.
pub fn client_config(
    trust: Trust,
    identity: Option<Identity>,
    http1: bool,
) -> Result<Arc<ClientConfig>, rustls::Error> {
    let provider = Arc::new(wyrm_core::tls::provider());
    let b = ClientConfig::builder_with_provider(provider.clone())
        .with_safe_default_protocol_versions()?;
    let b = match trust {
        Trust::Roots(roots) => b.with_root_certificates(roots),
        Trust::AnyCertificate => b
            .dangerous()
            .with_custom_certificate_verifier(Arc::new(AnyCertificate(provider))),
    };
    let mut cfg = match identity {
        None => b.with_no_client_auth(),
        Some(i) => b.with_client_auth_cert(i.chain, i.key)?,
    };
    if http1 {
        cfg.alpn_protocols = vec![b"http/1.1".to_vec()];
    }
    Ok(Arc::new(cfg))
}

/// Any server certificate, the handshake's signatures checked.
#[derive(Debug)]
struct AnyCertificate(Arc<CryptoProvider>);

impl ServerCertVerifier for AnyCertificate {
    fn verify_server_cert(
        &self,
        _end_entity: &CertificateDer<'_>,
        _intermediates: &[CertificateDer<'_>],
        _server_name: &ServerName<'_>,
        _ocsp_response: &[u8],
        _now: UnixTime,
    ) -> Result<ServerCertVerified, rustls::Error> {
        Ok(ServerCertVerified::assertion())
    }

    fn verify_tls12_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, rustls::Error> {
        rustls::crypto::verify_tls12_signature(
            message,
            cert,
            dss,
            &self.0.signature_verification_algorithms,
        )
    }

    fn verify_tls13_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, rustls::Error> {
        rustls::crypto::verify_tls13_signature(
            message,
            cert,
            dss,
            &self.0.signature_verification_algorithms,
        )
    }

    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
        self.0.signature_verification_algorithms.supported_schemes()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pair() -> (String, String) {
        let ck = rcgen::generate_simple_self_signed(vec!["localhost".into()]).unwrap();
        (ck.cert.pem(), ck.signing_key.serialize_pem())
    }

    #[test]
    fn roots_from_pem() {
        let (cert, _) = pair();
        assert_eq!(pem_roots(cert.as_bytes()).unwrap().len(), 1);
        assert!(matches!(pem_roots(b"x"), Err(RootsError::Empty)));
        let bad = "-----BEGIN CERTIFICATE-----\nAAAA\n-----END CERTIFICATE-----\n";
        assert!(matches!(
            pem_roots(bad.as_bytes()),
            Err(RootsError::Certificate(_))
        ));
        let mut roots = public_roots();
        let n = roots.len();
        assert_eq!(add_pem(&mut roots, cert.as_bytes()).unwrap(), 1);
        assert_eq!(roots.len(), n + 1);
    }

    #[test]
    fn a_host_without_roots_says_why() {
        assert_eq!(
            roots_of(Vec::new(), &["a".into(), "b".into()])
                .unwrap_err()
                .to_string(),
            "no CA certificates on this host (a; b)"
        );
        assert_eq!(
            roots_of(Vec::new(), &[]).unwrap_err().to_string(),
            "no CA certificates on this host"
        );
    }

    #[test]
    fn a_bad_key_is_never_shown() {
        let (cert, key) = pair();
        assert!(Identity::from_pem(cert.as_bytes(), key.as_bytes()).is_ok());
        assert!(matches!(
            Identity::from_pem(b"", key.as_bytes()),
            Err(IdentityError::NoCertificate)
        ));
        // whole texts: the library's errors show a line as numbers, which no search finds
        for (bad, why) in [
            ("s3cret", "no such section in it"),
            (
                "-----BEGIN PRIVATE KEY----- s3cret -----END PRIVATE KEY-----",
                "a section has no END line",
            ),
            (
                "-----BEGIN PRIVATE KEY-----\ns3cret",
                "a section has no END line",
            ),
        ] {
            let e = Identity::from_pem(cert.as_bytes(), bad.as_bytes())
                .err()
                .unwrap();
            assert_eq!(
                e.to_string(),
                format!("key_pem: not a PEM private key: {why}")
            );
            assert_eq!(format!("{e:?}"), format!("Key({why:?})"));
        }
        // a key in the place of the certificate
        let one_line = key.replace('\n', " ");
        let e = Identity::from_pem(one_line.as_bytes(), key.as_bytes())
            .err()
            .unwrap();
        assert_eq!(e.to_string(), "cert_pem: a section has no END line");
        assert_eq!(
            format!("{e:?}"),
            "Certificate(\"a section has no END line\")"
        );
    }

    #[test]
    fn a_config_offers_http1_only_when_asked() {
        let c = client_config(public_roots().into(), None, true).unwrap();
        assert_eq!(c.alpn_protocols, [b"http/1.1".to_vec()]);
        let c = client_config(Trust::AnyCertificate, None, false).unwrap();
        assert!(c.alpn_protocols.is_empty());
        // a certificate with the key of another
        let ((cert, _), (_, key)) = (pair(), pair());
        let i = Identity::from_pem(cert.as_bytes(), key.as_bytes()).unwrap();
        assert!(client_config(public_roots().into(), Some(i), false).is_err());
    }
}
