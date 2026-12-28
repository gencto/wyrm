//! A TCP connection to a host, with TLS over it when asked.

use crate::outbound::{self, ResolveError};
use rustls::ClientConfig;
use rustls_pki_types::{InvalidDnsNameError, ServerName};
use std::io;
use std::pin::Pin;
use std::sync::Arc;
use std::task::{Context, Poll};
use tokio::io::{AsyncRead, AsyncWrite, ReadBuf};
use tokio::net::TcpStream;

/// Which addresses of the host are taken.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reach {
    /// Those a link may reach ([`outbound::reachable`]), whatever DNS answers.
    Link,
    /// Every one: the URL is the operator's of the broker itself, or of a tool.
    Any,
}

/// Where to connect.
#[derive(Debug, Clone)]
pub struct Dial<'a> {
    /// A name or an address, IPv6 with or without brackets.
    pub host: &'a str,
    pub port: u16,
    /// The peer in the errors: a host, or `host:port`.
    pub at: &'a str,
    /// `None`: plain TCP.
    pub tls: Option<&'a Arc<ClientConfig>>,
    pub reach: Reach,
}

/// Why there is no connection. No text holds more of a URL than [`Dial::at`].
#[derive(Debug, thiserror::Error)]
pub enum DialError {
    #[error("{0}")]
    Resolve(#[from] ResolveError),
    #[error("connect {at}: {source}")]
    Connect {
        at: String,
        #[source]
        source: io::Error,
    },
    #[error("tls: bad server name {host}")]
    ServerName {
        host: String,
        #[source]
        source: InvalidDnsNameError,
    },
    /// The handshake: the certificate, the protocol, the connection.
    #[error("tls {at}: {source}")]
    Tls {
        at: String,
        #[source]
        source: io::Error,
    },
}

/// An open connection.
#[derive(Debug)]
pub enum Stream {
    Plain(TcpStream),
    Tls(Box<tokio_rustls::client::TlsStream<TcpStream>>),
}

impl Stream {
    /// The TCP connection below.
    pub fn tcp(&self) -> &TcpStream {
        match self {
            Self::Plain(s) => s,
            Self::Tls(s) => s.get_ref().0,
        }
    }
}

/// Open a connection. It has no time limit of its own: the caller bounds the whole call.
pub async fn dial(d: &Dial<'_>) -> Result<Stream, DialError> {
    let host = d.host.trim_start_matches('[').trim_end_matches(']');
    let refused = |source| DialError::Connect {
        at: d.at.to_owned(),
        source,
    };
    // each address in turn; the last failure is the one told
    let tcp = match d.reach {
        Reach::Link => {
            let addrs = outbound::resolve(host, d.port).await?;
            TcpStream::connect(addrs.as_slice()).await
        }
        Reach::Any => TcpStream::connect((host, d.port)).await,
    }
    .map_err(refused)?;
    if let Err(e) = tcp.set_nodelay(true) {
        tracing::debug!("no TCP_NODELAY on {}: {e}", d.at);
    }
    let Some(cfg) = d.tls else {
        return Ok(Stream::Plain(tcp));
    };
    let name = ServerName::try_from(host.to_owned()).map_err(|source| DialError::ServerName {
        host: host.to_owned(),
        source,
    })?;
    tokio_rustls::TlsConnector::from(cfg.clone())
        .connect(name, tcp)
        .await
        .map(|s| Stream::Tls(Box::new(s)))
        .map_err(|source| DialError::Tls {
            at: d.at.to_owned(),
            source,
        })
}

impl AsyncRead for Stream {
    fn poll_read(
        self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &mut ReadBuf<'_>,
    ) -> Poll<io::Result<()>> {
        match self.get_mut() {
            Self::Plain(s) => Pin::new(s).poll_read(cx, buf),
            Self::Tls(s) => Pin::new(s).poll_read(cx, buf),
        }
    }
}

impl AsyncWrite for Stream {
    fn poll_write(
        self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &[u8],
    ) -> Poll<io::Result<usize>> {
        match self.get_mut() {
            Self::Plain(s) => Pin::new(s).poll_write(cx, buf),
            Self::Tls(s) => Pin::new(s).poll_write(cx, buf),
        }
    }

    fn poll_write_vectored(
        self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        bufs: &[io::IoSlice<'_>],
    ) -> Poll<io::Result<usize>> {
        match self.get_mut() {
            Self::Plain(s) => Pin::new(s).poll_write_vectored(cx, bufs),
            Self::Tls(s) => Pin::new(s).poll_write_vectored(cx, bufs),
        }
    }

    fn is_write_vectored(&self) -> bool {
        match self {
            Self::Plain(s) => s.is_write_vectored(),
            Self::Tls(s) => s.is_write_vectored(),
        }
    }

    fn poll_flush(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        match self.get_mut() {
            Self::Plain(s) => Pin::new(s).poll_flush(cx),
            Self::Tls(s) => Pin::new(s).poll_flush(cx),
        }
    }

    fn poll_shutdown(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        match self.get_mut() {
            Self::Plain(s) => Pin::new(s).poll_shutdown(cx),
            Self::Tls(s) => Pin::new(s).poll_shutdown(cx),
        }
    }
}
