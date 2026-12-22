//! Client session configuration for a broker's endpoints, shared by `wyr`
//! and `wyrm-ffi`. Principle 6: `tls/` and `quic/` endpoints use mTLS with
//! certificates from the broker CA; plaintext only on loopback.
//!
//! An endpoint value may list several endpoints, comma-separated, in the
//! order to try (ADR 0036, option 2: a site with a standby broker). Zenoh's
//! client mode connects to the first one it reaches and tries the list
//! again when the connection drops.

use std::path::PathBuf;

/// The mTLS files of a client: the broker CA and a certificate it issued.
#[derive(Debug, Clone)]
pub struct TlsFiles {
    pub ca: PathBuf,
    pub cert: PathBuf,
    pub key: PathBuf,
}

/// Why a client config is not made for an endpoint value.
#[derive(Debug, thiserror::Error)]
pub enum EndpointError {
    #[error("{0}: tls/quic endpoints need the CA, a certificate and its key")]
    NoTlsFiles(String),
    #[error("{}: path must be UTF-8 text", .0.display())]
    Path(PathBuf),
    #[error("endpoint: illegal character")]
    IllegalCharacter,
    #[error("endpoint: none given")]
    NoneGiven,
    /// Zenoh refused a value of its config.
    #[error("zenoh config {key}: {cause}")]
    Config {
        key: &'static str,
        cause: Box<dyn std::error::Error + Send + Sync>,
    },
}

/// The endpoints of a value: comma-separated, in order, blanks dropped.
pub fn split(endpoints: &str) -> Vec<&str> {
    endpoints
        .split(',')
        .map(str::trim)
        .filter(|e| !e.is_empty())
        .collect()
}

/// `true` when any endpoint of the value is `tls/` or `quic/`.
pub fn is_tls(endpoints: &str) -> bool {
    split(endpoints)
        .iter()
        .any(|e| e.starts_with("tls/") || e.starts_with("quic/"))
}

/// `true` when any endpoint of the value is `tcp/`, `udp/` or `ws/` with a
/// host that is not loopback.
pub fn plaintext_off_loopback(endpoints: &str) -> bool {
    split(endpoints).into_iter().any(one_plaintext_off_loopback)
}

fn one_plaintext_off_loopback(endpoint: &str) -> bool {
    let Some((proto, rest)) = endpoint.split_once('/') else {
        return false;
    };
    if !matches!(proto, "tcp" | "udp" | "ws") {
        return false;
    }
    // strip `?metadata` / `#config`, then the port
    let addr = rest.split(['?', '#']).next().unwrap_or(rest);
    let host = match addr.rsplit_once(':') {
        Some((h, _)) => h.trim_start_matches('[').trim_end_matches(']'),
        None => addr,
    };
    let loopback = host.eq_ignore_ascii_case("localhost")
        || host
            .parse::<std::net::IpAddr>()
            .is_ok_and(|ip| ip.is_loopback());
    !loopback
}

/// `transport/link/tls` (json5) for `endpoint`: mTLS for `tls/`/`quic/`,
/// which need `tls`; `None` for other endpoints.
pub fn tls_section(
    endpoint: &str,
    tls: Option<&TlsFiles>,
) -> Result<Option<String>, EndpointError> {
    if !is_tls(endpoint) {
        return Ok(None);
    }
    let Some(t) = tls else {
        return Err(EndpointError::NoTlsFiles(endpoint.to_owned()));
    };
    // A json5 string; `\` (Windows paths) and `"` escaped.
    let path = |p: &PathBuf| match p.to_str() {
        Some(s) if !s.chars().any(char::is_control) => Ok(format!(
            "\"{}\"",
            s.replace('\\', "\\\\").replace('"', "\\\"")
        )),
        _ => Err(EndpointError::Path(p.clone())),
    };
    Ok(Some(format!(
        "{{ root_ca_certificate: {}, connect_certificate: {}, connect_private_key: {}, enable_mtls: true }}",
        path(&t.ca)?,
        path(&t.cert)?,
        path(&t.key)?
    )))
}

/// Client-mode Zenoh config for `endpoint` (one, or several comma-separated
/// in the order to try), no scouting.
pub fn client_config(
    endpoint: &str,
    tls: Option<&TlsFiles>,
) -> Result<zenoh::Config, EndpointError> {
    if endpoint
        .chars()
        .any(|c| c == '"' || c == '\\' || c.is_control())
    {
        return Err(EndpointError::IllegalCharacter);
    }
    let list = split(endpoint);
    if list.is_empty() {
        return Err(EndpointError::NoneGiven);
    }
    let quoted: Vec<String> = list.iter().map(|e| format!("\"{e}\"")).collect();
    let mut zc = zenoh::Config::default();
    let mut set = |key: &'static str, v: &str| {
        zc.insert_json5(key, v)
            .map_err(|cause| EndpointError::Config { key, cause })
    };
    set("mode", r#""client""#)?;
    set("connect/endpoints", &format!("[{}]", quoted.join(",")))?;
    set("scouting/multicast/enabled", "false")?;
    if let Some(t) = tls_section(endpoint, tls)? {
        set("transport/link/tls", &t)?;
    }
    Ok(zc)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plaintext_and_tls_rules() {
        let off = plaintext_off_loopback;
        assert!(!off("tcp/127.0.0.1:7447"));
        assert!(!off("tcp/[::1]:7447"));
        assert!(!off("tcp/localhost:7447"));
        assert!(!off("tls/0.0.0.0:7447"));
        assert!(!off("unixsock-stream//tmp/wyrm.sock"));
        assert!(off("tcp/0.0.0.0:7447"));
        assert!(off("tcp/192.168.1.10:7447#iface=eth0"));

        assert_eq!(tls_section("tcp/127.0.0.1:7447", None).unwrap(), None);
        assert_eq!(
            tls_section("tls/127.0.0.1:7448", None)
                .unwrap_err()
                .to_string(),
            "tls/127.0.0.1:7448: tls/quic endpoints need the CA, a certificate and its key"
        );
        let said = |e: &str| client_config(e, None).unwrap_err().to_string();
        assert_eq!(said(" , "), "endpoint: none given");
        assert_eq!(said("tcp/a\"b:1"), "endpoint: illegal character");
        let f = TlsFiles {
            ca: "ca.pem".into(),
            cert: "c\"x.pem".into(),
            key: "c.key".into(),
        };
        let c = tls_section("quic/127.0.0.1:7448", Some(&f))
            .unwrap()
            .unwrap();
        assert!(c.contains("enable_mtls: true") && c.contains(r#""c\"x.pem""#));
        let f = TlsFiles {
            ca: r"C:\pki\ca.pem".into(),
            ..f
        };
        let zc = client_config("tls/127.0.0.1:7448", Some(&f)).unwrap();
        assert!(zc
            .get_json("transport/link/tls/root_ca_certificate")
            .unwrap()
            .contains(r"C:\\pki"));
        assert!(client_config("tcp/a\"b:1", None).is_err());
    }

    #[test]
    fn several_endpoints_in_order() {
        assert_eq!(
            split(" tls/10.0.0.1:7448, tls/10.0.0.2:7448,,"),
            ["tls/10.0.0.1:7448", "tls/10.0.0.2:7448"]
        );
        assert!(is_tls("tcp/127.0.0.1:7447,quic/10.0.0.2:7449"));
        assert!(plaintext_off_loopback(
            "tcp/127.0.0.1:7447,tcp/10.0.0.2:7447"
        ));
        assert!(!plaintext_off_loopback("tcp/127.0.0.1:7447,tcp/[::1]:7447"));
        let zc = client_config("tcp/127.0.0.1:7447, tcp/127.0.0.1:7457", None).unwrap();
        let eps = zc.get_json("connect/endpoints").unwrap();
        assert!(
            eps.contains("tcp/127.0.0.1:7447") && eps.contains("tcp/127.0.0.1:7457"),
            "{eps}"
        );
        assert!(client_config(" , ", None).is_err());
    }
}
