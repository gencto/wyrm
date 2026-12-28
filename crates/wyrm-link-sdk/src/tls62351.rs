//! IEC 62351-3 TLS of both sides, shared by the `iec104` and `dnp3` links
//! (feature `tls62351`; ADR 0064 amendment 2026-12-16, ADR 0059 amendment
//! 2026-12-16, moved here 2026-12-17): rustls with the workspace's ring
//! provider, TLS 1.2 and 1.3 only (rustls has no other), certificates
//! checked against the CA certificates given as PEM. A link keeps its own
//! param structs and defaults; it takes the secret `key_pem` by [`with_key`]
//! and [`Key::of`].
//!
//! * A client trusts the peer's certificate by `ca_pem` (the name checked
//!   is `server_name`, else the host) and shows its own certificate
//!   (`cert_pem` + secret `key_pem`) when it has one.
//! * A server shows `cert_pem` + `key_pem` and, with `client_ca_pem`,
//!   takes only clients whose certificate those CAs signed (mutual TLS,
//!   as IEC 62351-3 asks); without it any client is taken, and the
//!   connection's `attr.warning` says so.

use crate::driver::params::{field, ParamSpec};
use crate::{LinkError, Result, Secret};
use rustls::server::WebPkiClientVerifier;
use rustls::{ClientConfig, RootCertStore, ServerConfig};
use rustls_pki_types::pem::PemObject;
use rustls_pki_types::{CertificateDer, PrivateKeyDer, ServerName};
use std::collections::BTreeMap;
use std::sync::Arc;
use wyrm_core::{TypeCode, Value};

/// A parameter the TLS cannot use.
fn bad(what: String) -> LinkError {
    LinkError::invalid_parameter(what)
}

/// A private key as PEM text: a secret param, compared by its bytes, never
/// printed.
#[derive(Clone)]
pub struct Key(Arc<Secret>);

impl Key {
    pub fn of(m: &BTreeMap<String, Value>) -> Result<Key> {
        Ok(Key(Arc::new(Secret::new(
            field::string(m, KEY)?.into_bytes(),
        ))))
    }

    pub fn value(&self) -> Value {
        Value::Str(String::from_utf8_lossy(self.0.expose()).into_owned())
    }

    pub fn is_empty(&self) -> bool {
        self.0.expose().iter().all(u8::is_ascii_whitespace)
    }

    fn expose(&self) -> &[u8] {
        self.0.expose()
    }
}

impl PartialEq for Key {
    fn eq(&self, other: &Self) -> bool {
        self.0.expose() == other.0.expose()
    }
}

impl std::fmt::Debug for Key {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("***")
    }
}

/// The name of the secret key param.
pub const KEY: &str = "key_pem";

/// `schema` with the secret `key_pem` right after `cert_pem`.
pub fn with_key(mut schema: Vec<ParamSpec>) -> Vec<ParamSpec> {
    let at = schema
        .iter()
        .position(|s| s.name == "cert_pem")
        .map_or(schema.len(), |i| i + 1);
    schema.insert(
        at,
        ParamSpec::new(KEY, TypeCode::String)
            .default("")
            .secret()
            .display("Private key (PEM)")
            .desc("the private key of cert_pem"),
    );
    schema
}

/// The certificates of a PEM text.
fn certs(what: &str, pem: &str) -> Result<Vec<CertificateDer<'static>>> {
    let certs = CertificateDer::pem_slice_iter(pem.as_bytes())
        .collect::<std::result::Result<Vec<_>, _>>()
        .map_err(|_e| bad(format!("{what}: not readable as PEM")))?;
    if certs.is_empty() {
        return Err(bad(format!("{what}: no certificate")));
    }
    Ok(certs)
}

fn roots(what: &str, pem: &str) -> Result<RootCertStore> {
    let mut roots = RootCertStore::empty();
    for cert in certs(what, pem)? {
        roots.add(cert).map_err(|e| bad(format!("{what}: {e}")))?;
    }
    Ok(roots)
}

/// A PEM text whose line ends a one-line form field dropped (a secret is
/// entered in one): the markers back on lines of their own, the body
/// without spaces. A text with line ends is taken as it is.
fn pem_lines(text: &[u8]) -> Vec<u8> {
    if text.contains(&b'\n') {
        return text.to_vec();
    }
    let text = String::from_utf8_lossy(text);
    let mut out = String::new();
    let mut rest = text.trim();
    while let Some((_, after)) = rest.split_once("-----BEGIN ") {
        let Some((label, body)) = after.split_once("-----") else {
            break;
        };
        let end_marker = format!("-----END {label}-----");
        let Some((body, next)) = body.split_once(end_marker.as_str()) else {
            break;
        };
        let body: String = body.chars().filter(|c| !c.is_whitespace()).collect();
        out.push_str(&format!("-----BEGIN {label}-----\n{body}\n{end_marker}\n"));
        rest = next;
    }
    if out.is_empty() {
        return text.as_bytes().to_vec();
    }
    out.into_bytes()
}

/// The private key; its content is never named in an error.
fn private_key(key: &Key) -> Result<PrivateKeyDer<'static>> {
    PrivateKeyDer::from_pem_slice(&pem_lines(key.expose()))
        .map_err(|_e| bad(format!("{KEY}: not a PEM private key")))
}

fn provider() -> Arc<rustls::crypto::CryptoProvider> {
    Arc::new(wyrm_core::tls::provider())
}

/// The name a client checks in the peer's certificate.
pub fn server_name(name: &str) -> Result<ServerName<'static>> {
    ServerName::try_from(name.trim().to_owned())
        .map_err(|e| bad(format!("server_name {:?}: {e}", name.trim())))
}

/// A client's TLS: trust `ca_pem`, show `cert_pem` + `key` when given.
pub fn client_config(ca_pem: &str, cert_pem: &str, key: &Key) -> Result<Arc<ClientConfig>> {
    let b = ClientConfig::builder_with_provider(provider())
        .with_safe_default_protocol_versions()
        .map_err(|e| bad(format!("tls: {e}")))?
        .with_root_certificates(roots("ca_pem", ca_pem)?);
    let config = if cert_pem.trim().is_empty() {
        if !key.is_empty() {
            return Err(bad(format!("{KEY} without cert_pem")));
        }
        b.with_no_client_auth()
    } else {
        b.with_client_auth_cert(certs("cert_pem", cert_pem)?, private_key(key)?)
            .map_err(|e| bad(format!("cert_pem/{KEY}: {e}")))?
    };
    Ok(Arc::new(config))
}

/// A server's TLS: show `cert_pem` + `key`; with `client_ca_pem`, take
/// only clients whose certificate those CAs signed.
pub fn server_config(cert_pem: &str, key: &Key, client_ca_pem: &str) -> Result<Arc<ServerConfig>> {
    let b = ServerConfig::builder_with_provider(provider())
        .with_safe_default_protocol_versions()
        .map_err(|e| bad(format!("tls: {e}")))?;
    let b = if client_ca_pem.trim().is_empty() {
        b.with_no_client_auth()
    } else {
        let verifier = WebPkiClientVerifier::builder_with_provider(
            Arc::new(roots("client_ca_pem", client_ca_pem)?),
            provider(),
        )
        .build()
        .map_err(|e| bad(format!("client_ca_pem: {e}")))?;
        b.with_client_cert_verifier(verifier)
    };
    let config = b
        .with_single_cert(certs("cert_pem", cert_pem)?, private_key(key)?)
        .map_err(|e| bad(format!("cert_pem/{KEY}: {e}")))?;
    Ok(Arc::new(config))
}

#[cfg(test)]
mod tests {
    use super::pem_lines;

    #[test]
    fn a_one_line_pem_gets_its_lines_back() {
        let one = b"-----BEGIN PRIVATE KEY-----AAAA BBBB-----END PRIVATE KEY-----";
        assert_eq!(
            pem_lines(one),
            b"-----BEGIN PRIVATE KEY-----\nAAAABBBB\n-----END PRIVATE KEY-----\n".to_vec()
        );
        let lines = b"-----BEGIN X-----\nAA\n-----END X-----\n";
        assert_eq!(pem_lines(lines), lines.to_vec());
        assert_eq!(pem_lines(b"junk"), b"junk".to_vec());
    }
}
