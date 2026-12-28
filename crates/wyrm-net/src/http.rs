//! HTTP/1.1 over one connection (`hyper` 1).

use crate::dial::Stream;
use bytes::Bytes;
use http_body_util::{BodyExt, LengthLimitError, Limited};
use hyper::body::{Body, Incoming};
use hyper::client::conn::http1::{handshake, SendRequest};
use hyper::http::response::Parts;
use hyper::{HeaderMap, Request, Response};
use hyper_util::rt::TokioIo;
use tokio::task::JoinHandle;

type BoxError = Box<dyn std::error::Error + Send + Sync>;

/// A connection that sends one request at a time. Dropping it closes the socket, so a
/// late answer goes nowhere and is never taken for that of a later request.
#[derive(Debug)]
pub struct Conn<B> {
    sender: SendRequest<B>,
    task: JoinHandle<()>,
}

impl<B> Drop for Conn<B> {
    fn drop(&mut self) {
        self.task.abort();
    }
}

impl<B> Conn<B>
where
    B: Body + Send + 'static,
    B::Data: Send,
    B::Error: Into<BoxError>,
{
    pub async fn new(io: Stream) -> Result<Self, hyper::Error> {
        let (sender, conn) = handshake(TokioIo::new(io)).await?;
        let task = tokio::spawn(async move {
            if let Err(e) = conn.await {
                tracing::debug!("http connection ended: {e}");
            }
        });
        Ok(Self { sender, task })
    }

    /// The peer closed it.
    pub fn is_closed(&self) -> bool {
        self.sender.is_closed()
    }

    /// Wait until the connection takes a request; an error: it is closed.
    pub async fn ready(&mut self) -> Result<(), hyper::Error> {
        self.sender.ready().await
    }

    pub async fn send(&mut self, req: Request<B>) -> Result<Response<Incoming>, hyper::Error> {
        self.sender.send_request(req).await
    }
}

/// Why a body was not read whole.
#[derive(Debug, thiserror::Error)]
pub enum BodyError {
    /// Larger than the caller takes.
    #[error("{0}")]
    TooLarge(#[source] Box<LengthLimitError>),
    #[error("{0}")]
    Broken(#[source] BoxError),
}

/// The length that the headers declare.
pub fn declared_len(headers: &HeaderMap) -> Option<u64> {
    let text = headers.get(hyper::header::CONTENT_LENGTH)?.to_str().ok()?;
    text.parse().ok()
}

/// A body read whole, at most `max` bytes.
pub async fn read_body(body: Incoming, max: usize) -> Result<Bytes, BodyError> {
    match Limited::new(body, max).collect().await {
        Ok(b) => Ok(b.to_bytes()),
        Err(e) => Err(match e.downcast::<LengthLimitError>() {
            Ok(e) => BodyError::TooLarge(e),
            Err(e) => BodyError::Broken(e),
        }),
    }
}

/// Why one request got no whole answer.
#[derive(Debug, thiserror::Error)]
pub enum ExchangeError {
    #[error("{0}")]
    Http(#[from] hyper::Error),
    #[error("{0}")]
    Body(#[from] BodyError),
}

/// One request on a connection of its own; the answer read whole, at most `max` bytes.
pub async fn exchange<B>(
    io: Stream,
    req: Request<B>,
    max: usize,
) -> Result<(Parts, Bytes), ExchangeError>
where
    B: Body + Send + 'static,
    B::Data: Send,
    B::Error: Into<BoxError>,
{
    let mut conn = Conn::new(io).await?;
    let (parts, body) = conn.send(req).await?.into_parts();
    let body = read_body(body, max).await?;
    Ok((parts, body))
}
