use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};
use std::sync::Arc;
use std::time::Duration;

use async_trait::async_trait;
use bytes::Bytes;
use http::header::CONTENT_TYPE;
use http::{HeaderMap, Request, Uri};
use http_body_util::{BodyExt, Full};
use hyper::body::Incoming;
use hyper::client::conn::http1;
use hyper_util::rt::TokioIo;
use nessa_timer::clock;
use tokio::net::TcpStream;
use tokio::task::JoinSet;

use crate::{LocalPages, NoAnswer, OwnPorts, PageAnswer, PageRequest, LONGEST_BODY};

const CONNECTED_WITHIN: Duration = Duration::from_secs(5);
const ANSWERED_WITHIN: Duration = Duration::from_secs(25);
const LONGEST_HEAD: usize = 64 * 1024;
const MOST_HEADERS: usize = 128;

pub struct LoopbackPages {
    own_ports: Arc<dyn OwnPorts>,
    answered_within: Duration,
}

impl LoopbackPages {
    pub fn new(own_ports: Arc<dyn OwnPorts>) -> Self {
        Self::within(own_ports, ANSWERED_WITHIN)
    }

    pub fn within(own_ports: Arc<dyn OwnPorts>, answered_within: Duration) -> Self {
        Self {
            own_ports,
            answered_within,
        }
    }

    async fn is_own(&self, port: u16) -> Result<bool, NoAnswer> {
        let own_ports = self.own_ports.clone();
        let listening = nessa_telemetry::blocking(move || own_ports.listening()).await;
        match listening {
            Ok(Ok(ports)) => Ok(ports.contains(&port)),
            Ok(Err(error)) => {
                tracing::warn!(%error, "the gateway's own ports can't be listed");
                Err(NoAnswer::CannotTellOwnPorts)
            }
            Err(_) => Err(NoAnswer::CannotTellOwnPorts),
        }
    }
}

#[async_trait]
impl LocalPages for LoopbackPages {
    async fn ask(&self, request: PageRequest) -> Result<PageAnswer, NoAnswer> {
        if self.is_own(request.port()).await? {
            return Err(NoAnswer::OwnPort);
        }
        let stream = clock::timeout(CONNECTED_WITHIN, connect(request.port()))
            .await
            .map_err(|_| NoAnswer::NoConnectionInTime)?
            .ok_or(NoAnswer::NothingThere)?;
        clock::timeout(self.answered_within, exchange(stream, request))
            .await
            .map_err(|_| NoAnswer::TookTooLong)?
            .ok_or(NoAnswer::BrokeOff)
    }
}

async fn connect(port: u16) -> Option<TcpStream> {
    for ip in [
        IpAddr::V4(Ipv4Addr::LOCALHOST),
        IpAddr::V6(Ipv6Addr::LOCALHOST),
    ] {
        if let Ok(stream) = TcpStream::connect((ip, port)).await {
            return Some(stream);
        }
    }
    None
}

async fn exchange(stream: TcpStream, asked: PageRequest) -> Option<PageAnswer> {
    let (mut page, connection) = http1::Builder::new()
        .max_buf_size(LONGEST_HEAD)
        .max_headers(MOST_HEADERS)
        .handshake(TokioIo::new(stream))
        .await
        .ok()?;
    let mut carrying = JoinSet::new();
    carrying.spawn(connection);
    let mut request = Request::builder()
        .method(asked.method())
        .uri(Uri::from(asked.path().clone()))
        .body(())
        .ok()?;
    *request.headers_mut() = asked.headers().clone();
    let request = request.map(|()| Full::new(Bytes::from(asked.into_body())));
    let (head, body) = page.send_request(request).await.ok()?.into_parts();
    if head.status.is_informational() {
        return None;
    }
    let (body, truncated) = if is_a_stream(&head.headers) {
        (Bytes::new(), true)
    } else {
        whole(body).await?
    };
    PageAnswer::new(head.status, head.headers, body, truncated)
}

fn is_a_stream(headers: &HeaderMap) -> bool {
    headers
        .get(CONTENT_TYPE)
        .and_then(|kind| kind.to_str().ok())
        .and_then(|kind| kind.split(';').next())
        .is_some_and(|kind| kind.trim().eq_ignore_ascii_case("text/event-stream"))
}

async fn whole(mut body: Incoming) -> Option<(Bytes, bool)> {
    let mut read = Vec::new();
    while let Some(frame) = body.frame().await {
        let Ok(data) = frame.ok()?.into_data() else {
            continue;
        };
        let room = LONGEST_BODY - read.len();
        read.extend_from_slice(&data[..data.len().min(room)]);
        if data.len() > room {
            return Some((read.into(), true));
        }
    }
    Some((read.into(), false))
}
