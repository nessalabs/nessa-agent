//! Nessa-owned HTTP request and response values. The SDK never names an HTTP
//! stack: gateway composition injects an [`HttpExchange`] (`docs/adr/todo/392-remote-mcp-servers.md`).
//!
//! ```text
//! HttpTransport ──exchange(HttpRequest)──▶ HttpExchange (injected)
//!                ◀──HttpResponse──────────┘ status, headers, body bytes or stream
//! ```
//!
//! Arrows are one exchange. Redirects are the adapter's to refuse: this port
//! does not follow them, and a 3xx comes back as a status the transport reads.
#![deny(missing_docs)]

use async_trait::async_trait;
use std::fmt;

/// How an exchange failed before a status was read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HttpFailure {
    /// DNS, TCP, TLS, or the adapter's own deadline passed with no status.
    Unreachable,
}

impl fmt::Display for HttpFailure {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unreachable => f.write_str("the HTTP exchange could not be completed"),
        }
    }
}

/// The method of one MCP or OAuth HTTP call.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HttpMethod {
    /// Read a stream or a metadata document.
    Get,
    /// Send one JSON-RPC message, or a form.
    Post,
    /// Ask the server to forget an upstream session.
    Delete,
}

impl HttpMethod {
    /// The method token on the wire.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Get => "GET",
            Self::Post => "POST",
            Self::Delete => "DELETE",
        }
    }
}

/// One HTTP call. Header names are compared case-insensitively by the
/// transport; the adapter sends them as given.
///
/// `Debug` prints the method, `scheme://host` and a port when the URL has
/// one, header names, and the body length. It does not print userinfo, the
/// path, the query, the fragment, header values, or body bytes. An adapter's
/// own panic string is the host app's responsibility.
#[derive(Clone, PartialEq, Eq)]
pub struct HttpRequest {
    /// `GET`, `POST`, or `DELETE`.
    pub method: HttpMethod,
    /// Absolute URL the SDK already validated for this call.
    pub url: String,
    /// Name/value pairs. No authorization secret is put here by a caller that
    /// does not already hold one for this exact URL.
    pub headers: Vec<(String, String)>,
    /// The body, empty when there is none.
    pub body: Vec<u8>,
    /// How long the adapter waits for the response's status and headers.
    pub header_wait: HeaderWait,
}

/// How long an exchange may wait for a response's status and headers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HeaderWait {
    /// The adapter's own bound. No answer within it is a failure.
    Bounded,
    /// For as long as the caller waits. A server that answers a call with
    /// plain JSON sends its headers only once the tool has finished.
    UntilAnswered,
}

impl fmt::Debug for HttpRequest {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("HttpRequest")
            .field("method", &self.method.as_str())
            .field("url", &redacted_url(&self.url))
            .field("header_names", &HeaderNames(&self.headers))
            .field("body_len", &self.body.len())
            .finish()
    }
}

/// A response body: already bounded bytes, or a stream the caller reads
/// under its own bound.
///
/// `Debug` prints a buffered length, or `Stream`. It does not print bytes.
pub enum HttpBody {
    /// The whole body, already within the caller's bound.
    Buffered(Vec<u8>),
    /// Chunks as they arrive. `None` is the end.
    Stream(Box<dyn HttpChunks>),
}

impl fmt::Debug for HttpBody {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Buffered(bytes) => formatter
                .debug_struct("Buffered")
                .field("len", &bytes.len())
                .finish(),
            Self::Stream(_) => formatter.write_str("Stream"),
        }
    }
}

/// The next bytes of a response body.
#[async_trait]
pub trait HttpChunks: Send {
    /// The next chunk, or `None` at the end.
    async fn next(&mut self) -> Result<Option<Vec<u8>>, HttpFailure>;
}

/// A status, its headers, and its body.
///
/// `Debug` prints the status, header names, and the body length or `Stream`.
/// It does not print header values or body bytes.
pub struct HttpResponse {
    /// The HTTP status code.
    pub status: u16,
    /// Header name/value pairs, as the peer sent them.
    pub headers: Vec<(String, String)>,
    /// The body.
    pub body: HttpBody,
}

impl fmt::Debug for HttpResponse {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("HttpResponse")
            .field("status", &self.status)
            .field("header_names", &HeaderNames(&self.headers))
            .field("body", &self.body)
            .finish()
    }
}

impl HttpResponse {
    /// The first value of `name`, compared case-insensitively, trimmed.
    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find_map(|(header, value)| header.eq_ignore_ascii_case(name).then_some(value.trim()))
    }

    /// Read the body to completion, refusing once `limit` bytes would be
    /// passed. The excess is not kept.
    pub async fn bytes(self, limit: usize) -> Result<Vec<u8>, BodyRead> {
        match self.body {
            HttpBody::Buffered(bytes) => {
                if bytes.len() > limit {
                    Err(BodyRead::TooLarge)
                } else {
                    Ok(bytes)
                }
            }
            HttpBody::Stream(mut stream) => {
                let mut body = Vec::new();
                loop {
                    let Some(chunk) = stream.next().await.map_err(|_| BodyRead::Closed)? else {
                        return Ok(body);
                    };
                    if body.len().saturating_add(chunk.len()) > limit {
                        return Err(BodyRead::TooLarge);
                    }
                    body.extend_from_slice(&chunk);
                }
            }
        }
    }
}

/// Why a bounded body read stopped.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BodyRead {
    /// The stream ended in an error.
    Closed,
    /// The body grew past the bound. Nothing past the bound was kept.
    TooLarge,
}

/// Sends one HTTP call and returns its status, headers, and body.
///
/// The adapter does not follow redirects. A redirect is a status the caller
/// reads. Resource credentials are not attached by the adapter; the caller
/// puts a bearer on the request only for a URL it has already accepted.
#[async_trait]
pub trait HttpExchange: Send + Sync {
    /// Perform `request`.
    async fn exchange(&self, request: HttpRequest) -> Result<HttpResponse, HttpFailure>;
}

/// URL for `Debug`: `scheme://host` and a port when one was written. Userinfo,
/// path, query, and fragment stay out. A hosted server can put a secret in
/// the path, and `@` in that path is not part of the authority.
fn redacted_url(url: &str) -> String {
    let Ok(parsed) = url::Url::parse(url) else {
        return "<redacted>".to_owned();
    };
    match parsed.origin() {
        url::Origin::Tuple(..) => parsed.origin().ascii_serialization(),
        url::Origin::Opaque(_) => "<redacted>".to_owned(),
    }
}

struct HeaderNames<'a>(&'a [(String, String)]);

impl fmt::Debug for HeaderNames<'_> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut list = formatter.debug_list();
        for (name, _) in self.0 {
            list.entry(name);
        }
        list.finish()
    }
}
