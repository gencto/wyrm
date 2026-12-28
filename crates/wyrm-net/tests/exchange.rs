//! One request over plain TCP and over TLS, against a server on loopback.

#![cfg(feature = "http")]
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    reason = "test code: a failed step fails the test"
)]

use bytes::Bytes;
use http_body_util::Empty;
use hyper::Request;
use rustls_pki_types::pem::PemObject;
use std::sync::Arc;
use std::time::Duration;
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};
use tokio::net::TcpListener;
use wyrm_net::dial::{dial, Dial, DialError, Reach};
use wyrm_net::http::{exchange, BodyError, Conn, ExchangeError};
use wyrm_net::tls::{client_config, pem_roots, public_roots, Trust};

const HELLO: &str = "HTTP/1.1 200 OK\r\nContent-Length: 5\r\n\r\nhello";

async fn answer<S: AsyncRead + AsyncWrite + Unpin>(mut s: S) {
    let mut head = Vec::new();
    while !head.ends_with(b"\r\n\r\n") {
        let Ok(b) = s.read_u8().await else { return };
        head.push(b);
    }
    let _ = s.write_all(HELLO.as_bytes()).await;
    // held open: the client ends it
    let _ = s.read_u8().await;
}

/// A server on loopback, with the PEM of its certificate when it speaks TLS.
async fn server(tls: bool) -> (u16, String) {
    let l = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = l.local_addr().unwrap().port();
    let ck = rcgen::generate_simple_self_signed(vec!["localhost".into()]).unwrap();
    let key =
        rustls_pki_types::PrivateKeyDer::from_pem_slice(ck.signing_key.serialize_pem().as_bytes())
            .unwrap();
    let cfg = rustls::ServerConfig::builder_with_provider(Arc::new(wyrm_core::tls::provider()))
        .with_safe_default_protocol_versions()
        .unwrap()
        .with_no_client_auth()
        .with_single_cert(vec![ck.cert.der().clone()], key)
        .unwrap();
    let acceptor = tokio_rustls::TlsAcceptor::from(Arc::new(cfg));
    tokio::spawn(async move {
        while let Ok((s, _)) = l.accept().await {
            let acceptor = acceptor.clone();
            tokio::spawn(async move {
                if !tls {
                    answer(s).await;
                } else if let Ok(s) = acceptor.accept(s).await {
                    answer(s).await;
                }
            });
        }
    });
    (port, ck.cert.pem())
}

fn to(port: u16) -> Dial<'static> {
    Dial {
        host: "localhost",
        port,
        at: "the server",
        tls: None,
        reach: Reach::Link,
    }
}

fn get() -> Request<Empty<Bytes>> {
    Request::get("/").body(Empty::new()).unwrap()
}

#[tokio::test]
async fn plain() {
    let (port, _) = server(false).await;
    let io = dial(&to(port)).await.unwrap();
    assert!(io.tcp().peer_addr().unwrap().ip().is_loopback());
    let (parts, body) = exchange(io, get(), 5).await.unwrap();
    assert_eq!((parts.status.as_u16(), &body[..]), (200, &b"hello"[..]));
    // one byte more than the caller takes
    let io = dial(&to(port)).await.unwrap();
    assert!(matches!(
        exchange(io, get(), 4).await,
        Err(ExchangeError::Body(BodyError::TooLarge(_)))
    ));
}

#[tokio::test]
async fn over_tls() {
    let (port, pem) = server(true).await;
    let ask = |trust: Trust| async move {
        let cfg = client_config(trust, None, true).unwrap();
        let d = Dial {
            tls: Some(&cfg),
            ..to(port)
        };
        match dial(&d).await {
            Ok(io) => Ok(exchange(io, get(), 5).await.unwrap().1),
            Err(e) => Err(e),
        }
    };
    let own = Trust::Roots(pem_roots(pem.as_bytes()).unwrap());
    assert_eq!(&ask(own).await.unwrap()[..], b"hello");
    assert_eq!(&ask(Trust::AnyCertificate).await.unwrap()[..], b"hello");
    let e = ask(public_roots().into()).await.unwrap_err();
    assert!(matches!(e, DialError::Tls { .. }), "{e:?}");
    assert!(e.to_string().starts_with("tls the server: "), "{e}");
}

#[tokio::test]
async fn a_link_reaches_no_metadata_address() {
    let d = Dial {
        host: "169.254.169.254",
        ..to(80)
    };
    assert!(matches!(dial(&d).await, Err(DialError::Resolve(_))));
}

/// A connection dropped before its answer closes the socket at once.
#[tokio::test]
async fn a_dropped_connection_is_closed() {
    let l = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = l.local_addr().unwrap().port();
    let io = dial(&to(port)).await.unwrap();
    let (mut s, _) = l.accept().await.unwrap();
    let conn: Conn<Empty<Bytes>> = Conn::new(io).await.unwrap();
    drop(conn);
    let n = tokio::time::timeout(Duration::from_secs(5), s.read(&mut [0u8; 1]))
        .await
        .unwrap()
        .unwrap();
    assert_eq!(n, 0);
}
