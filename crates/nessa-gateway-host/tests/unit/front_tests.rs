use super::*;

use crate::cell::child::{ChildFactory, Launch, Launches, Probe, Process, Spawner, Timing};
use async_trait::async_trait;
use nessa_deployment::application::{OrgTenancy, Revision, TenancyState, TenancyStore};
use nessa_deployment::infrastructure::MemoryTenancy;
use nessa_deployment::Epoch;
use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use tokio::net::UnixListener;
use tokio::sync::Notify;

struct Quiet(Arc<Notify>);

#[async_trait]
impl Process for Quiet {
    async fn exited(&mut self) {
        self.0.notified().await;
    }

    fn terminate(&mut self) {
        self.0.notify_one();
    }

    fn kill(&mut self) {
        self.0.notify_one();
    }
}

struct Fixed(PathBuf);

#[async_trait]
impl Spawner for Fixed {
    async fn spawn(&self, _launch: &Launch) -> Result<Box<dyn Process>, String> {
        Ok(Box::new(Quiet(Arc::new(Notify::new()))))
    }
}

#[async_trait]
impl Probe for Fixed {
    async fn healthy(&self, _sockets: &Path) -> Option<PathBuf> {
        Some(self.0.clone())
    }
}

impl Launches for Fixed {
    fn launch(&self, _tenancy: &OrgTenancy) -> Result<Launch, String> {
        Ok(Launch {
            program: "nessa".into(),
            arguments: Vec::new(),
            environment: Vec::new(),
            sockets: self.0.clone(),
        })
    }
}

struct Names;

impl Hosts for Names {
    fn deployment(&self, host: &str) -> Option<DeploymentId> {
        let label = host.strip_suffix(".cell.test")?;
        DeploymentId::new(label).ok()
    }
}

async fn put(store: &MemoryTenancy, name: &str, state: TenancyState, epoch: u64) {
    let deployment = DeploymentId::new(name).unwrap();
    let stored = store.read(&deployment).await.unwrap();
    store
        .put(
            stored.map(|row| row.revision),
            OrgTenancy {
                deployment,
                organization: "o1".into(),
                state,
                placement_epoch: Epoch::new(epoch).unwrap(),
                revision: Revision::new(1),
            },
        )
        .await
        .unwrap();
}

fn echo() -> PathBuf {
    let address = tempfile::tempdir().unwrap().keep().join("gateway.sock");
    let listener = UnixListener::bind(&address).unwrap();
    tokio::spawn(async move {
        loop {
            let (mut stream, _) = listener.accept().await.unwrap();
            tokio::spawn(async move {
                let mut seen = Vec::new();
                let mut chunk = [0u8; 1024];
                while head_end(&seen).is_none() {
                    let read = stream.read(&mut chunk).await.unwrap();
                    seen.extend_from_slice(&chunk[..read]);
                }
                let body = String::from_utf8_lossy(&seen).into_owned();
                let reply = format!(
                    "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                );
                stream.write_all(reply.as_bytes()).await.unwrap();
            });
        }
    });
    address
}

async fn front(store: &MemoryTenancy) -> SocketAddr {
    front_of(store, echo()).await
}

async fn front_of(store: &MemoryTenancy, socket: PathBuf) -> SocketAddr {
    let gateway = Arc::new(Fixed(socket));
    let factory = Arc::new(ChildFactory::new(
        gateway.clone(),
        gateway.clone(),
        gateway,
        Timing {
            probe_every: Duration::from_millis(1),
            ..Timing::default()
        },
    ));
    let host = DeploymentHost::new(Arc::new(store.clone()), factory);
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    tokio::spawn(Front::new(host, Arc::new(Names), FrontTiming::default()).serve(listener));
    address
}

async fn ask(front: SocketAddr, request: &str) -> String {
    let mut stream = TcpStream::connect(front).await.unwrap();
    stream.write_all(request.as_bytes()).await.unwrap();
    let mut reply = String::new();
    stream.read_to_string(&mut reply).await.unwrap();
    reply
}

#[tokio::test]
async fn spec_cellfront_003_a_request_reaches_the_gateway_of_its_host_unchanged() {
    let store = MemoryTenancy::new();
    put(&store, "acme", TenancyState::Serving, 3).await;
    let front = front(&store).await;
    let request =
        "GET /connection HTTP/1.1\r\nHost: acme.cell.test\r\nX-Trace: 1\r\nConnection: close\r\n\r\n";
    let reply = ask(front, request).await;
    assert!(reply.starts_with("HTTP/1.1 200 OK\r\n"), "{reply}");
    assert!(reply.ends_with(request), "{reply}");
}

#[tokio::test]
async fn pipelined_second_tenant_request_is_never_forwarded_to_first_tenant() {
    let store = MemoryTenancy::new();
    put(&store, "acme", TenancyState::Serving, 3).await;
    let received = Arc::new(std::sync::Mutex::new(Vec::<u8>::new()));
    let seen_by_acme = received.clone();
    let socket = tempfile::tempdir().unwrap().keep().join("acme.sock");
    let listener = UnixListener::bind(&socket).unwrap();
    let server = tokio::spawn(async move {
        let (mut stream, _) = listener.accept().await.unwrap();
        let mut buf = Vec::new();
        let mut chunk = [0u8; 512];
        while head_end(&buf).is_none() {
            let n = stream.read(&mut chunk).await.unwrap();
            assert!(n > 0);
            buf.extend_from_slice(&chunk[..n]);
        }
        let reply = "HTTP/1.1 200 OK\r\nContent-Length: 4\r\nConnection: keep-alive\r\n\r\nacme";
        stream.write_all(reply.as_bytes()).await.unwrap();
        stream.shutdown().await.unwrap();
        let mut tail = Vec::new();
        let _ = stream.read_to_end(&mut tail).await;
        buf.extend_from_slice(&tail);
        seen_by_acme.lock().unwrap().extend_from_slice(&buf);
    });
    let front = front_of(&store, socket).await;

    let pipelined = concat!(
        "GET /a HTTP/1.1\r\nHost: acme.cell.test\r\nConnection: keep-alive\r\n\r\n",
        "GET /secret HTTP/1.1\r\nHost: victim.cell.test\r\n\r\n"
    );
    let reply = ask(front, pipelined).await;
    assert!(reply.starts_with("HTTP/1.1 200 OK\r\n"), "{reply}");
    assert!(
        reply.contains("Connection: close\r\n"),
        "response must enforce Connection: close: {reply}"
    );
    assert!(reply.ends_with("\r\n\r\nacme"), "{reply}");

    server.await.unwrap();
    let forwarded = String::from_utf8(received.lock().unwrap().clone()).unwrap();
    assert!(forwarded.contains("Connection: close\r\n"), "{forwarded}");
    assert!(
        !forwarded.contains("victim.cell.test"),
        "pipelined request for second tenant must never reach first tenant: {forwarded}"
    );
    assert!(!forwarded.contains("/secret"), "{forwarded}");
}

#[tokio::test]
async fn async_delayed_gateway_handler_does_not_receive_premature_eof() {
    let store = MemoryTenancy::new();
    put(&store, "acme", TenancyState::Serving, 3).await;
    let socket = tempfile::tempdir().unwrap().keep().join("delayed.sock");
    let listener = UnixListener::bind(&socket).unwrap();
    let premature_eof = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let saw_eof = premature_eof.clone();
    tokio::spawn(async move {
        let (mut stream, _) = listener.accept().await.unwrap();
        let mut buf = Vec::new();
        let mut chunk = [0u8; 512];
        while head_end(&buf).is_none() {
            let n = stream.read(&mut chunk).await.unwrap();
            assert!(n > 0);
            buf.extend_from_slice(&chunk[..n]);
        }
        clock::sleep(Duration::from_millis(25)).await;
        let mut probe = [0u8; 1];
        if matches!(stream.try_read(&mut probe), Ok(0)) {
            saw_eof.store(true, std::sync::atomic::Ordering::SeqCst);
            return;
        }
        let reply = "HTTP/1.1 200 OK\r\nContent-Length: 7\r\nConnection: close\r\n\r\ndelayed";
        stream.write_all(reply.as_bytes()).await.unwrap();
        stream.shutdown().await.unwrap();
    });
    let front = front_of(&store, socket).await;
    let reply = ask(front, "GET /slow HTTP/1.1\r\nHost: acme.cell.test\r\n\r\n").await;
    assert!(
        !premature_eof.load(std::sync::atomic::Ordering::SeqCst),
        "gateway must not observe premature EOF while handling request"
    );
    assert!(reply.starts_with("HTTP/1.1 200 OK\r\n"), "{reply}");
    assert!(reply.ends_with("\r\n\r\ndelayed"), "{reply}");
}

#[tokio::test]
async fn verified_101_websocket_upgrade_enters_bidirectional_tunnel() {
    let store = MemoryTenancy::new();
    put(&store, "acme", TenancyState::Serving, 3).await;
    let socket = tempfile::tempdir().unwrap().keep().join("ws.sock");
    let listener = UnixListener::bind(&socket).unwrap();
    tokio::spawn(async move {
        let (mut stream, _) = listener.accept().await.unwrap();
        let mut seen = Vec::new();
        let mut chunk = [0u8; 512];
        while head_end(&seen).is_none() {
            let n = stream.read(&mut chunk).await.unwrap();
            seen.extend_from_slice(&chunk[..n]);
        }
        let reply =
            "HTTP/1.1 101 Switching Protocols\r\nUpgrade: websocket\r\nConnection: Upgrade\r\n\r\n";
        stream.write_all(reply.as_bytes()).await.unwrap();
        let mut frame = [0u8; 4];
        stream.read_exact(&mut frame).await.unwrap();
        assert_eq!(&frame, b"ping");
        stream.write_all(b"pong").await.unwrap();
    });
    let front = front_of(&store, socket).await;

    let mut client = TcpStream::connect(front).await.unwrap();
    let req = "GET /ws HTTP/1.1\r\nHost: acme.cell.test\r\nUpgrade: websocket\r\nConnection: Upgrade\r\n\r\n";
    client.write_all(req.as_bytes()).await.unwrap();
    let mut resp = Vec::new();
    let mut chunk = [0u8; 256];
    while head_end(&resp).is_none() {
        let n = client.read(&mut chunk).await.unwrap();
        assert!(n > 0);
        resp.extend_from_slice(&chunk[..n]);
    }
    assert!(String::from_utf8_lossy(&resp).starts_with("HTTP/1.1 101 Switching Protocols\r\n"));
    client.write_all(b"ping").await.unwrap();
    let mut pong = [0u8; 4];
    client.read_exact(&mut pong).await.unwrap();
    assert_eq!(&pong, b"pong");
}

#[tokio::test]
async fn refused_websocket_upgrade_enforces_close_and_drops_pipelined_bytes() {
    let store = MemoryTenancy::new();
    put(&store, "acme", TenancyState::Serving, 3).await;
    let received = Arc::new(std::sync::Mutex::new(Vec::<u8>::new()));
    let seen_by_acme = received.clone();
    let socket = tempfile::tempdir().unwrap().keep().join("ws-refuse.sock");
    let listener = UnixListener::bind(&socket).unwrap();
    tokio::spawn(async move {
        let (mut stream, _) = listener.accept().await.unwrap();
        let mut head_buf = Vec::new();
        let mut chunk = [0u8; 512];
        while head_end(&head_buf).is_none() {
            let n = stream.read(&mut chunk).await.unwrap();
            head_buf.extend_from_slice(&chunk[..n]);
        }
        let reply =
            "HTTP/1.1 403 Forbidden\r\nContent-Length: 2\r\nConnection: keep-alive\r\n\r\nno";
        stream.write_all(reply.as_bytes()).await.unwrap();
        stream.shutdown().await.unwrap();
        let mut tail = Vec::new();
        let _ = stream.read_to_end(&mut tail).await;
        head_buf.extend_from_slice(&tail);
        seen_by_acme.lock().unwrap().extend_from_slice(&head_buf);
    });
    let front = front_of(&store, socket).await;

    let req = concat!(
        "GET /ws HTTP/1.1\r\nHost: acme.cell.test\r\nUpgrade: websocket\r\nConnection: Upgrade\r\n\r\n",
        "GET /smuggled HTTP/1.1\r\nHost: victim.cell.test\r\n\r\n"
    );
    let reply = ask(front, req).await;
    assert!(reply.starts_with("HTTP/1.1 403 Forbidden\r\n"), "{reply}");
    assert!(reply.contains("Connection: close\r\n"), "{reply}");
    assert!(reply.ends_with("\r\n\r\nno"), "{reply}");

    let forwarded = String::from_utf8(received.lock().unwrap().clone()).unwrap();
    assert!(!forwarded.contains("/smuggled"), "{forwarded}");
}

#[test]
fn ambiguous_framing_headers_are_rejected_as_malformed() {
    assert_eq!(
        head(
            "POST / HTTP/1.1\r\nHost: a\r\nContent-Length: 5\r\nTransfer-Encoding: chunked\r\n\r\n"
        ),
        Err(HeadError::Malformed)
    );
    assert_eq!(
        head("POST / HTTP/1.1\r\nHost: a\r\nContent-Length: 5\r\nContent-Length: 5\r\n\r\n"),
        Err(HeadError::Malformed)
    );
    assert_eq!(
        head("POST / HTTP/1.1\r\nHost: a\r\nTransfer-Encoding: gzip\r\n\r\n"),
        Err(HeadError::Malformed)
    );
}

#[tokio::test]
async fn spec_cellfront_003_a_gateway_that_is_gone_gets_no_bytes_and_the_request_is_unavailable() {
    let store = MemoryTenancy::new();
    put(&store, "acme", TenancyState::Serving, 3).await;
    let gone = echo();
    std::fs::remove_file(&gone).unwrap();
    let front = front_of(&store, gone).await;
    let reply = ask(front, "GET / HTTP/1.1\r\nHost: acme.cell.test\r\n\r\n").await;
    assert_eq!(reply, answer(Answer::Unavailable));
}

#[tokio::test]
async fn spec_cellfront_003_a_host_the_cell_does_not_serve_is_misdirected_with_the_row_epoch() {
    let store = MemoryTenancy::new();
    put(&store, "acme", TenancyState::Suspended, 9).await;
    let front = front(&store).await;
    let suspended = ask(front, "GET / HTTP/1.1\r\nHost: acme.cell.test\r\n\r\n").await;
    assert_eq!(suspended, answer(Answer::Misdirected(9)));
    let unplaced = ask(front, "GET / HTTP/1.1\r\nHost: bolt.cell.test\r\n\r\n").await;
    assert_eq!(unplaced, answer(Answer::Misdirected(1)));
    let unknown = ask(front, "GET / HTTP/1.1\r\nHost: other.example\r\n\r\n").await;
    assert_eq!(unknown, answer(Answer::Misdirected(1)));
    let health = ask(front, "GET /health HTTP/1.1\r\nHost: 10.0.0.4\r\n\r\n").await;
    assert_eq!(health, answer(Answer::Healthy));
    let bad = ask(front, "GET / HTTP/1.1\r\n\r\n").await;
    assert_eq!(bad, answer(Answer::BadRequest));
}

fn head(text: &str) -> Result<Head, HeadError> {
    read_head(text.as_bytes())
}

#[test]
fn spec_cellfront_001_a_head_names_its_host_and_path() {
    assert_eq!(
        head("GET /connection?x=1 HTTP/1.1\r\nUser-Agent: a b\r\nHOST: Acme.Example.com \r\n\r\nbody"),
        Ok(Head {
            host: "acme.example.com".into(),
            path: "/connection".into()
        })
    );
    assert_eq!(
        head("GET /health HTTP/1.0\r\nhost: 127.0.0.1:7420\r\n\r\n"),
        Ok(Head {
            host: "127.0.0.1:7420".into(),
            path: "/health".into()
        })
    );
}

#[test]
fn spec_cellfront_001_a_head_that_cannot_name_one_host_is_refused() {
    for text in [
        "GET / HTTP/1.1\r\n\r\n",
        "GET / HTTP/1.1\r\nHost:\r\n\r\n",
        "GET / HTTP/1.1\r\nHost: a\r\nhost: b\r\n\r\n",
        "GET / HTTP/1.1\r\nHost: a\r\nHost: a\r\n\r\n",
        "GET / HTTP/1.1\r\nHost: a b\r\n\r\n",
        "GET / HTTP/1.1\r\nHost : a\r\n\r\n",
        "GET / HTTP/1.1\r\n Host: a\r\n\r\n",
        "GET / HTTP/1.1\r\nno colon\r\n\r\n",
        "GET http://a/ HTTP/1.1\r\nHost: a\r\n\r\n",
        "GET / HTTP/2.0\r\nHost: a\r\n\r\n",
        "PRI * HTTP/2.0\r\n\r\n",
        "GET /  HTTP/1.1\r\nHost: a\r\n\r\n",
        "GET /\r\nHost: a\r\n\r\n",
        "GET / HTTP/1.1\r\nX: y\nHost: b\r\nHost: a\r\n\r\n",
        "GET / HTTP/1.1\r\nX: y\rHost: b\r\nHost: a\r\n\r\n",
    ] {
        assert_eq!(head(text), Err(HeadError::Malformed), "{text:?}");
    }
    assert_eq!(
        read_head(b"GET / HTTP/1.1\r\nHost: \xff\r\n\r\n"),
        Err(HeadError::Malformed)
    );
    assert_eq!(
        head("GET / HTTP/1.1\r\nHost: a\r\n"),
        Err(HeadError::Incomplete)
    );
}

#[test]
fn spec_cellfront_002_a_refusal_says_what_the_router_needs() {
    assert_eq!(
        answer(Answer::Misdirected(7)),
        "HTTP/1.1 421 Misdirected Request\r\nNessa-Placement-Epoch: 7\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
    );
    assert_eq!(
        answer(Answer::Unavailable),
        "HTTP/1.1 503 Service Unavailable\r\nRetry-After: 1\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
    );
    assert!(answer(Answer::Healthy).ends_with("\r\n\r\nok"));
}

#[tokio::test]
async fn chunked_body_rejects_non_hex_sizes_and_bare_cr_lf_extensions() {
    let store = MemoryTenancy::new();
    put(&store, "acme", TenancyState::Serving, 3).await;
    let front = front(&store).await;
    for body in [
        "+5\r\nhello\r\n0\r\n\r\n",
        " 5\r\nhello\r\n0\r\n\r\n",
        "5;ext=1\n2\r\nhello\r\n0\r\n\r\n",
        "5;ext=1\r2\r\nhello\r\n0\r\n\r\n",
    ] {
        let req = format!(
            "POST /upload HTTP/1.1\r\nHost: acme.cell.test\r\nTransfer-Encoding: chunked\r\n\r\n{body}"
        );
        let reply = ask(front, &req).await;
        assert!(
            reply.is_empty() || !reply.starts_with("HTTP/1.1 200"),
            "malformed chunked body {body:?} must not succeed: {reply:?}"
        );
    }
}

#[tokio::test]
async fn expect_100_continue_forwards_interim_response_before_body() {
    let store = MemoryTenancy::new();
    put(&store, "acme", TenancyState::Serving, 3).await;
    let socket = tempfile::tempdir().unwrap().keep().join("continue.sock");
    let listener = UnixListener::bind(&socket).unwrap();
    let server = tokio::spawn(async move {
        let (mut stream, _) = listener.accept().await.unwrap();
        let mut buf = Vec::new();
        let mut chunk = [0u8; 512];
        while head_end(&buf).is_none() {
            let n = stream.read(&mut chunk).await.unwrap();
            assert!(n > 0);
            buf.extend_from_slice(&chunk[..n]);
        }
        stream
            .write_all(b"HTTP/1.1 100 Continue\r\n\r\n")
            .await
            .unwrap();
        stream.flush().await.unwrap();
        let head_len = head_end(&buf).unwrap();
        while buf.len() < head_len + 4 {
            let n = stream.read(&mut chunk).await.unwrap();
            assert!(n > 0);
            buf.extend_from_slice(&chunk[..n]);
        }
        stream
            .write_all(
                b"HTTP/1.1 200 OK\r\nContent-Length: 4\r\nConnection: keep-alive\r\n\r\ndone",
            )
            .await
            .unwrap();
        stream.shutdown().await.unwrap();
    });
    let front = front_of(&store, socket).await;

    let mut client = TcpStream::connect(front).await.unwrap();
    client
        .write_all(
            b"POST /upload HTTP/1.1\r\nHost: acme.cell.test\r\nExpect: 100-continue\r\nContent-Length: 4\r\n\r\n",
        )
        .await
        .unwrap();
    let mut interim = vec![0u8; 25];
    clock::timeout(Duration::from_secs(2), client.read_exact(&mut interim))
        .await
        .expect("100 Continue must arrive before body is sent")
        .unwrap();
    assert_eq!(&interim, b"HTTP/1.1 100 Continue\r\n\r\n");

    client.write_all(b"body").await.unwrap();
    let mut final_resp = Vec::new();
    clock::timeout(Duration::from_secs(2), client.read_to_end(&mut final_resp))
        .await
        .unwrap()
        .unwrap();
    let final_text = String::from_utf8(final_resp).unwrap();
    assert!(
        final_text.starts_with("HTTP/1.1 200 OK\r\n"),
        "{final_text}"
    );
    assert!(final_text.contains("Connection: close\r\n"), "{final_text}");
    assert!(final_text.ends_with("\r\n\r\ndone"), "{final_text}");
    server.await.unwrap();
}
