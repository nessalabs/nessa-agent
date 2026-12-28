use super::tls;
use crate::application::{refused, Answer, AuthorityCalls, CallerCheck, CallerRefused, ErrorCode};
use crate::domain::Digest;
use crate::infrastructure::wire::{decode_request, encode_response, Response};
use http::{header, Method, Request, Response as HttpResponse, StatusCode};
use http_body_util::{BodyExt, Full, Limited};
use hyper::body::{Bytes, Incoming};
use hyper::server::conn::http1;
use hyper::service::service_fn;
use hyper_util::rt::TokioIo;
use nessa_auth::application::ports::Clock;
use std::sync::Arc;
use tokio::net::TcpListener;
use tokio::sync::{oneshot, Semaphore, SemaphorePermit};
use tokio_rustls::TlsAcceptor;

const MAX_REQUEST_BYTES: usize = 32 * 1024 * 1024;

pub struct ServedEndpoint {
    pub checker: Arc<dyn CallerCheck>,
    pub calls: Arc<AuthorityCalls>,
    pub clock: Arc<dyn Clock>,
    pub leading: Arc<dyn Fn() -> bool + Send + Sync>,
    pub limits: ServeLimits,
    #[cfg(feature = "eval")]
    pub eval_boot: Option<String>,
}

#[derive(Clone, Copy, Debug)]
pub struct ServeLimits {
    pub connections: usize,
    pub connection_time: std::time::Duration,
    pub body_bytes_at_once: usize,
}

impl Default for ServeLimits {
    fn default() -> Self {
        Self {
            connections: 256,
            connection_time: std::time::Duration::from_secs(60),
            body_bytes_at_once: 8 * MAX_REQUEST_BYTES,
        }
    }
}

const HANDSHAKE_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(10);
const ACCEPT_BACKOFF: std::time::Duration = std::time::Duration::from_millis(50);

pub async fn serve_on(
    listener: TcpListener,
    accepting: Arc<rustls::ServerConfig>,
    endpoint: Arc<ServedEndpoint>,
    mut shutdown: oneshot::Receiver<()>,
) {
    let acceptor = TlsAcceptor::from(accepting);
    let limits = endpoint.limits;
    let connections = Arc::new(Semaphore::new(limits.connections));
    let bodies = Arc::new(Semaphore::new(limits.body_bytes_at_once));
    loop {
        tokio::select! {
            biased;
            _ = &mut shutdown => break,
            accepted = listener.accept() => {
                let (stream, _) = match accepted {
                    Ok(pair) => pair,
                    Err(error) => {
                        tracing::warn!(%error, "enterprise authority accept error");
                        nessa_timer::clock::sleep(ACCEPT_BACKOFF).await;
                        continue;
                    }
                };
                if !(endpoint.leading)() {
                    drop(stream);
                    break;
                }
                let Ok(connection) = connections.clone().try_acquire_owned() else {
                    tracing::warn!("enterprise authority has too many connections; one was closed");
                    continue;
                };
                let acceptor = acceptor.clone();
                let bodies = bodies.clone();
                let endpoint = endpoint.clone();
                tokio::spawn(async move {
                    let _connection = connection;
                    let Ok(Ok(tls)) = nessa_timer::clock::timeout(
                        HANDSHAKE_TIMEOUT,
                        acceptor.accept(stream),
                    )
                    .await
                    else {
                        return;
                    };
                    let Some(channel) = tls::leaf_spki_sha256(tls.get_ref().1) else {
                        return;
                    };
                    let service = service_fn(move |req: Request<Incoming>| {
                        let endpoint = endpoint.clone();
                        let bodies = bodies.clone();
                        async move {
                            Ok::<_, hyper::Error>(handle_request(endpoint, &bodies, channel, req).await)
                        }
                    });
                    let _ = nessa_timer::clock::timeout(
                        limits.connection_time,
                        http1::Builder::new().serve_connection(TokioIo::new(tls), service),
                    )
                    .await;
                });
            }
        }
    }
}

fn plain(status: StatusCode, body: &'static str) -> HttpResponse<Full<Bytes>> {
    HttpResponse::builder()
        .status(status)
        .header(header::CONTENT_TYPE, "text/plain; charset=utf-8")
        .body(Full::new(Bytes::from_static(body.as_bytes())))
        .expect("static plain-text response builds")
}

enum BodyRefused {
    Unreadable,
    Busy,
}

async fn read_body<'a>(
    body: Incoming,
    bodies: &'a Semaphore,
) -> Result<(Vec<u8>, Option<SemaphorePermit<'a>>), BodyRefused> {
    let mut body = Limited::new(body, MAX_REQUEST_BYTES);
    let mut bytes = Vec::new();
    let mut held: Option<SemaphorePermit<'a>> = None;
    while let Some(frame) = body.frame().await {
        let Ok(data) = frame.map_err(|_| BodyRefused::Unreadable)?.into_data() else {
            continue;
        };
        let size = u32::try_from(data.len()).map_err(|_| BodyRefused::Unreadable)?;
        let more = bodies
            .try_acquire_many(size)
            .map_err(|_| BodyRefused::Busy)?;
        match &mut held {
            Some(permit) => permit.merge(more),
            None => held = Some(more),
        }
        bytes.extend_from_slice(&data);
    }
    Ok((bytes, held))
}

async fn handle_request(
    endpoint: Arc<ServedEndpoint>,
    bodies: &Semaphore,
    channel: Digest,
    req: Request<Incoming>,
) -> HttpResponse<Full<Bytes>> {
    if req.method() != Method::POST || req.uri().path() != "/call" {
        return plain(StatusCode::NOT_FOUND, "not found");
    }
    let (bytes, _held) = match read_body(req.into_body(), bodies).await {
        Ok(read) => read,
        Err(BodyRefused::Unreadable) => {
            return plain(
                StatusCode::BAD_REQUEST,
                "request body unreadable or too large",
            );
        }
        Err(BodyRefused::Busy) => {
            return plain(StatusCode::SERVICE_UNAVAILABLE, "too many requests at once");
        }
    };
    let Ok(text) = String::from_utf8(bytes) else {
        return plain(StatusCode::BAD_REQUEST, "request body is not utf-8");
    };
    let decoded = match decode_request(&text) {
        Ok(decoded) => decoded,
        Err(_) => return plain(StatusCode::BAD_REQUEST, "malformed request frame"),
    };
    let now_ms = endpoint.clock.unix_milliseconds();
    let answer = if !(endpoint.leading)() {
        Answer::Error {
            code: ErrorCode::Unavailable,
            message: "this replica no longer leads".to_owned(),
        }
    } else {
        match endpoint
            .checker
            .check(&channel, &decoded.frame, now_ms)
            .await
        {
            Ok(caller) => {
                if !(endpoint.leading)() {
                    Answer::Error {
                        code: ErrorCode::Unavailable,
                        message: "this replica no longer leads".to_owned(),
                    }
                } else {
                    let answered = endpoint
                        .calls
                        .answer(&caller, decoded.frame.call, now_ms)
                        .await;
                    if !(endpoint.leading)() {
                        Answer::Error {
                            code: ErrorCode::Unavailable,
                            message: "this replica no longer leads".to_owned(),
                        }
                    } else {
                        answered
                    }
                }
            }
            Err(CallerRefused::Unauthenticated) => Answer::Error {
                code: ErrorCode::Unauthenticated,
                message: "caller proof refused".to_owned(),
            },
            Err(CallerRefused::Invite(refusal)) => refused(refusal),
            Err(CallerRefused::SessionInvalid) => Answer::Error {
                code: ErrorCode::SessionInvalid,
                message: "admin session refused".to_owned(),
            },
            Err(CallerRefused::Unavailable) => Answer::Error {
                code: ErrorCode::Unavailable,
                message: "caller verification unavailable".to_owned(),
            },
        }
    };
    let response = Response {
        id: decoded.id,
        answer,
    };
    let Ok(encoded) = encode_response(&response) else {
        return plain(
            StatusCode::INTERNAL_SERVER_ERROR,
            "response could not be encoded",
        );
    };
    let builder = HttpResponse::builder()
        .status(StatusCode::OK)
        .header(header::CONTENT_TYPE, "application/json");
    #[cfg(feature = "eval")]
    let builder = match &endpoint.eval_boot {
        Some(boot) => builder.header("x-nessa-eval-boot", boot.as_str()),
        None => builder,
    };
    builder
        .body(Full::new(Bytes::from(encoded.to_string())))
        .expect("json response builds")
}
