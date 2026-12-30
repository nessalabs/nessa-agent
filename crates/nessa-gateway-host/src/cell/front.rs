use super::child::ChildGateway;
use super::host::{DeploymentHost, Refusal};
use nessa_deployment::DeploymentId;
use nessa_gateway::server::entrypoint::origin::HEALTH;
use nessa_timer::clock;
use std::sync::Arc;
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream, UnixStream};
use tokio::sync::Semaphore;

pub const PLACEMENT_EPOCH_HEADER: &str = "Nessa-Placement-Epoch";
pub const MAX_HEAD_BYTES: usize = 32 * 1024;
const ACCEPT_PAUSE: Duration = Duration::from_millis(50);

pub trait Hosts: Send + Sync + 'static {
    fn deployment(&self, host: &str) -> Option<DeploymentId>;
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct FrontTiming {
    pub head: Duration,
    pub admit: Duration,
    pub connect: Duration,
    pub connections: usize,
}

impl Default for FrontTiming {
    fn default() -> Self {
        Self {
            head: Duration::from_secs(10),
            admit: Duration::from_secs(150),
            connect: Duration::from_secs(5),
            connections: 16 * 1024,
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Head {
    pub host: String,
    pub path: String,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum HeadError {
    Incomplete,
    Malformed,
}

pub fn head_end(bytes: &[u8]) -> Option<usize> {
    bytes
        .windows(4)
        .position(|window| window == b"\r\n\r\n")
        .map(|at| at + 4)
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum BodyFraming {
    None,
    ContentLength(u64),
    Chunked,
}

#[derive(Clone, Debug, Eq, PartialEq)]
struct ParsedHead {
    head: Head,
    head_end: usize,
    body: BodyFraming,
    websocket_upgrade: bool,
}

pub fn read_head(bytes: &[u8]) -> Result<Head, HeadError> {
    parse_request_head(bytes).map(|parsed| parsed.head)
}

fn header_has_token(value: &str, token: &str) -> bool {
    value
        .split(',')
        .any(|part| part.trim().eq_ignore_ascii_case(token))
}

fn parse_request_head(bytes: &[u8]) -> Result<ParsedHead, HeadError> {
    let end = head_end(bytes).ok_or(HeadError::Incomplete)?;
    let text = std::str::from_utf8(&bytes[..end - 4]).map_err(|_| HeadError::Malformed)?;
    let mut lines = text.split("\r\n");
    let request = lines.next().ok_or(HeadError::Malformed)?;
    if request.contains(['\r', '\n']) {
        return Err(HeadError::Malformed);
    }
    let mut request = request.split(' ');
    let (Some(method), Some(target), Some(version), None) = (
        request.next(),
        request.next(),
        request.next(),
        request.next(),
    ) else {
        return Err(HeadError::Malformed);
    };
    if method.is_empty() || !version.starts_with("HTTP/1.") || !target.starts_with('/') {
        return Err(HeadError::Malformed);
    }
    let mut host = None;
    let mut content_length: Option<u64> = None;
    let mut chunked = false;
    let mut has_upgrade_connection = false;
    let mut has_websocket_upgrade = false;
    for line in lines {
        if line.contains(['\r', '\n']) {
            return Err(HeadError::Malformed);
        }
        let (name, value) = line.split_once(':').ok_or(HeadError::Malformed)?;
        if name.is_empty() || name.contains(|c: char| c.is_ascii_whitespace()) {
            return Err(HeadError::Malformed);
        }
        let trimmed = value.trim();
        if name.eq_ignore_ascii_case("host") {
            if host.replace(trimmed).is_some() {
                return Err(HeadError::Malformed);
            }
        } else if name.eq_ignore_ascii_case("content-length") {
            if content_length.is_some()
                || trimmed.is_empty()
                || !trimmed.bytes().all(|b| b.is_ascii_digit())
            {
                return Err(HeadError::Malformed);
            }
            content_length = Some(trimmed.parse::<u64>().map_err(|_| HeadError::Malformed)?);
        } else if name.eq_ignore_ascii_case("transfer-encoding") {
            if chunked || !trimmed.eq_ignore_ascii_case("chunked") {
                return Err(HeadError::Malformed);
            }
            chunked = true;
        } else if name.eq_ignore_ascii_case("connection") {
            if header_has_token(trimmed, "upgrade") {
                has_upgrade_connection = true;
            }
        } else if name.eq_ignore_ascii_case("upgrade")
            && trimmed.eq_ignore_ascii_case("websocket")
        {
            has_websocket_upgrade = true;
        }
    }
    if chunked && content_length.is_some() {
        return Err(HeadError::Malformed);
    }
    let body = if chunked {
        BodyFraming::Chunked
    } else if let Some(len) = content_length {
        BodyFraming::ContentLength(len)
    } else {
        BodyFraming::None
    };
    let websocket_upgrade =
        method == "GET" && has_upgrade_connection && has_websocket_upgrade;
    if websocket_upgrade && !matches!(body, BodyFraming::None | BodyFraming::ContentLength(0)) {
        return Err(HeadError::Malformed);
    }
    let host = host.filter(|host| !host.is_empty() && !host.contains(char::is_whitespace));
    Ok(ParsedHead {
        head: Head {
            host: host.ok_or(HeadError::Malformed)?.to_ascii_lowercase(),
            path: target.split('?').next().unwrap_or(target).to_owned(),
        },
        head_end: end,
        body,
        websocket_upgrade,
    })
}

fn rewrite_head_connection_close(head_bytes: &[u8]) -> Option<Vec<u8>> {
    let text = std::str::from_utf8(head_bytes.strip_suffix(b"\r\n\r\n")?).ok()?;
    let mut lines = text.split("\r\n");
    let first = lines.next()?;
    let mut out = Vec::with_capacity(head_bytes.len() + 20);
    out.extend_from_slice(first.as_bytes());
    out.extend_from_slice(b"\r\n");
    for line in lines {
        if let Some((name, _)) = line.split_once(':') {
            if name.eq_ignore_ascii_case("connection")
                || name.eq_ignore_ascii_case("keep-alive")
                || name.eq_ignore_ascii_case("proxy-connection")
            {
                continue;
            }
        }
        out.extend_from_slice(line.as_bytes());
        out.extend_from_slice(b"\r\n");
    }
    out.extend_from_slice(b"Connection: close\r\n\r\n");
    Some(out)
}

fn parse_response_status(head_bytes: &[u8]) -> Option<(u16, bool)> {
    let text = std::str::from_utf8(head_bytes.strip_suffix(b"\r\n\r\n")?).ok()?;
    let mut lines = text.split("\r\n");
    let status_line = lines.next()?;
    let rest = status_line
        .strip_prefix("HTTP/1.1 ")
        .or_else(|| status_line.strip_prefix("HTTP/1.0 "))?;
    let code_str = rest.split(' ').next()?;
    if code_str.len() != 3 || !code_str.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let code = code_str.parse::<u16>().ok()?;
    let mut has_upgrade_conn = false;
    let mut has_ws_upgrade = false;
    for line in lines {
        if let Some((name, value)) = line.split_once(':') {
            let trimmed = value.trim();
            if name.eq_ignore_ascii_case("connection") && header_has_token(trimmed, "upgrade") {
                has_upgrade_conn = true;
            } else if name.eq_ignore_ascii_case("upgrade")
                && trimmed.eq_ignore_ascii_case("websocket")
            {
                has_ws_upgrade = true;
            }
        }
    }
    let verified_ws_101 = status_line.starts_with("HTTP/1.1 ")
        && code == 101
        && has_upgrade_conn
        && has_ws_upgrade;
    Some((code, verified_ws_101))
}

struct BufferedReader<'a> {
    prefix: &'a [u8],
    offset: usize,
    stream: &'a mut TcpStream,
}

impl<'a> BufferedReader<'a> {
    fn new(prefix: &'a [u8], stream: &'a mut TcpStream) -> Self {
        Self {
            prefix,
            offset: 0,
            stream,
        }
    }

    async fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        if self.offset < self.prefix.len() {
            let available = &self.prefix[self.offset..];
            let take = available.len().min(buf.len());
            buf[..take].copy_from_slice(&available[..take]);
            self.offset += take;
            return Ok(take);
        }
        self.stream.read(buf).await
    }

    async fn read_line(&mut self, max_len: usize) -> std::io::Result<Vec<u8>> {
        let mut line = Vec::new();
        let mut byte = [0u8; 1];
        loop {
            if line.len() >= max_len {
                return Err(std::io::Error::new(
                    std::io::ErrorKind::InvalidData,
                    "chunk header line too long",
                ));
            }
            let n = self.read(&mut byte).await?;
            if n == 0 {
                return Err(std::io::Error::from(std::io::ErrorKind::UnexpectedEof));
            }
            line.push(byte[0]);
            if line.ends_with(b"\r\n") {
                return Ok(line);
            }
        }
    }

    async fn copy_exact(&mut self, mut remaining: u64, dst: &mut UnixStream) -> std::io::Result<()> {
        let mut buf = [0u8; 8192];
        while remaining > 0 {
            let want = usize::try_from(remaining)
                .unwrap_or(buf.len())
                .min(buf.len());
            let n = self.read(&mut buf[..want]).await?;
            if n == 0 {
                return Err(std::io::Error::from(std::io::ErrorKind::UnexpectedEof));
            }
            dst.write_all(&buf[..n]).await?;
            remaining -= n as u64;
        }
        Ok(())
    }
}

async fn forward_request_body(
    body: BodyFraming,
    remainder: &[u8],
    client: &mut TcpStream,
    gateway: &mut UnixStream,
) -> std::io::Result<()> {
    match body {
        BodyFraming::None => Ok(()),
        BodyFraming::ContentLength(len) => {
            let mut reader = BufferedReader::new(remainder, client);
            reader.copy_exact(len, gateway).await
        }
        BodyFraming::Chunked => {
            let mut reader = BufferedReader::new(remainder, client);
            loop {
                let line = reader.read_line(1024).await?;
                let size_text = std::str::from_utf8(&line[..line.len() - 2])
                    .map_err(|_| std::io::Error::from(std::io::ErrorKind::InvalidData))?;
                if size_text.bytes().any(|b| b == b'\r' || b == b'\n') {
                    return Err(std::io::Error::from(std::io::ErrorKind::InvalidData));
                }
                let hex_part = size_text.split(';').next().unwrap_or("");
                if hex_part.is_empty() || !hex_part.bytes().all(|b| b.is_ascii_hexdigit()) {
                    return Err(std::io::Error::from(std::io::ErrorKind::InvalidData));
                }
                let chunk_len = u64::from_str_radix(hex_part, 16)
                    .map_err(|_| std::io::Error::from(std::io::ErrorKind::InvalidData))?;
                gateway.write_all(&line).await?;
                if chunk_len == 0 {
                    let mut trailer_bytes = 0usize;
                    loop {
                        let trailer = reader.read_line(4096).await?;
                        trailer_bytes = trailer_bytes.saturating_add(trailer.len());
                        if trailer_bytes > MAX_HEAD_BYTES {
                            return Err(std::io::Error::from(std::io::ErrorKind::InvalidData));
                        }
                        gateway.write_all(&trailer).await?;
                        if trailer == b"\r\n" {
                            return Ok(());
                        }
                    }
                }
                reader.copy_exact(chunk_len, gateway).await?;
                let crlf = reader.read_line(2).await?;
                if crlf != b"\r\n" {
                    return Err(std::io::Error::from(std::io::ErrorKind::InvalidData));
                }
                gateway.write_all(&crlf).await?;
            }
        }
    }
}

async fn read_response_head(gateway: &mut UnixStream) -> Option<(Vec<u8>, usize)> {
    let mut bytes = Vec::with_capacity(2048);
    loop {
        if let Some(end) = head_end(&bytes) {
            return Some((bytes, end));
        }
        if bytes.len() >= MAX_HEAD_BYTES {
            return None;
        }
        let mut chunk = [0u8; 2048];
        let room = chunk.len().min(MAX_HEAD_BYTES - bytes.len());
        match gateway.read(&mut chunk[..room]).await {
            Ok(0) | Err(_) => return None,
            Ok(read) => bytes.extend_from_slice(&chunk[..read]),
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Answer {
    Healthy,
    BadRequest,
    Misdirected(u64),
    Unavailable,
}

pub fn answer(answer: Answer) -> String {
    let (status, extra, body) = match answer {
        Answer::Healthy => ("200 OK", String::new(), "ok"),
        Answer::BadRequest => ("400 Bad Request", String::new(), ""),
        Answer::Misdirected(epoch) => (
            "421 Misdirected Request",
            format!("{PLACEMENT_EPOCH_HEADER}: {epoch}\r\n"),
            "",
        ),
        Answer::Unavailable => (
            "503 Service Unavailable",
            "Retry-After: 1\r\n".to_owned(),
            "",
        ),
    };
    format!(
        "HTTP/1.1 {status}\r\n{extra}Content-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    )
}

pub struct Front {
    host: DeploymentHost<ChildGateway>,
    hosts: Arc<dyn Hosts>,
    timing: FrontTiming,
    connections: Arc<Semaphore>,
}

enum Route {
    Answer(Answer),
    Forward(Arc<ChildGateway>),
}

impl Front {
    pub fn new(
        host: DeploymentHost<ChildGateway>,
        hosts: Arc<dyn Hosts>,
        timing: FrontTiming,
    ) -> Arc<Self> {
        Arc::new(Self {
            host,
            hosts,
            timing,
            connections: Arc::new(Semaphore::new(timing.connections)),
        })
    }

    pub async fn serve(self: Arc<Self>, listener: TcpListener) -> std::io::Result<()> {
        loop {
            let Ok((stream, _)) = listener.accept().await else {
                clock::sleep(ACCEPT_PAUSE).await;
                continue;
            };
            let Ok(permit) = self.connections.clone().try_acquire_owned() else {
                continue;
            };
            let front = self.clone();
            tokio::spawn(async move {
                front.connection(stream).await;
                drop(permit);
            });
        }
    }

    async fn head(&self, stream: &mut TcpStream) -> Result<(ParsedHead, Vec<u8>), Answer> {
        let mut bytes = Vec::with_capacity(2048);
        let read = async {
            loop {
                match parse_request_head(&bytes) {
                    Ok(head) => return Ok(head),
                    Err(HeadError::Malformed) => return Err(Some(Answer::BadRequest)),
                    Err(HeadError::Incomplete) if bytes.len() >= MAX_HEAD_BYTES => {
                        return Err(Some(Answer::BadRequest))
                    }
                    Err(HeadError::Incomplete) => {}
                }
                let mut chunk = [0u8; 2048];
                let room = chunk.len().min(MAX_HEAD_BYTES - bytes.len());
                match stream.read(&mut chunk[..room]).await {
                    Ok(0) | Err(_) => return Err(None),
                    Ok(read) => bytes.extend_from_slice(&chunk[..read]),
                }
            }
        };
        let head = tokio::select! {
            head = read => head,
            () = clock::sleep(self.timing.head) => Err(None),
        };
        match head {
            Ok(head) => Ok((head, bytes)),
            Err(answer) => Err(answer.unwrap_or(Answer::BadRequest)),
        }
    }

    async fn route(&self, head: &Head) -> Route {
        let Some(deployment) = self.hosts.deployment(&head.host) else {
            return Route::Answer(if head.path == HEALTH {
                Answer::Healthy
            } else {
                Answer::Misdirected(1)
            });
        };
        let admitted = tokio::select! {
            admitted = self.host.admit(&deployment) => admitted,
            () = clock::sleep(self.timing.admit) => Err(Refusal::Unavailable),
        };
        match admitted {
            Ok(runtime) => Route::Forward(runtime),
            Err(Refusal::Misdirected { placement_epoch }) => {
                Route::Answer(Answer::Misdirected(placement_epoch.get()))
            }
            Err(Refusal::Unavailable) => Route::Answer(Answer::Unavailable),
        }
    }

    async fn connection(&self, mut stream: TcpStream) {
        let (parsed, read) = match self.head(&mut stream).await {
            Ok(read) => read,
            Err(refused) => {
                let _ = stream.write_all(answer(refused).as_bytes()).await;
                return;
            }
        };
        let runtime = match self.route(&parsed.head).await {
            Route::Forward(runtime) => runtime,
            Route::Answer(refused) => {
                let _ = stream.write_all(answer(refused).as_bytes()).await;
                return;
            }
        };
        let connected = tokio::select! {
            connected = UnixStream::connect(runtime.socket()) => connected.ok(),
            () = clock::sleep(self.timing.connect) => None,
        };
        let Some(mut gateway) = connected else {
            let _ = stream
                .write_all(answer(Answer::Unavailable).as_bytes())
                .await;
            return;
        };

        let request_head = &read[..parsed.head_end];
        let request_remainder = &read[parsed.head_end..];

        if parsed.websocket_upgrade {
            if gateway.write_all(request_head).await.is_err() {
                return;
            }
            let response = tokio::select! {
                response = read_response_head(&mut gateway) => response,
                () = runtime.gone() => None,
            };
            let Some((resp_bytes, resp_end)) = response else {
                return;
            };
            let resp_head = &resp_bytes[..resp_end];
            let resp_remainder = &resp_bytes[resp_end..];
            if parse_response_status(resp_head).is_some_and(|(_, verified_101)| verified_101) {
                if stream.write_all(&resp_bytes).await.is_err() {
                    return;
                }
                if !request_remainder.is_empty()
                    && gateway.write_all(request_remainder).await.is_err()
                {
                    return;
                }
                tokio::select! {
                    _ = tokio::io::copy_bidirectional(&mut stream, &mut gateway) => {}
                    () = runtime.gone() => {}
                }
                return;
            }
            // Upgrade was refused; enforce Connection: close and finish the single response.
            let _ = gateway.shutdown().await;
            let Some(closed_head) = rewrite_head_connection_close(resp_head) else {
                return;
            };
            if stream.write_all(&closed_head).await.is_err() {
                return;
            }
            if !resp_remainder.is_empty() && stream.write_all(resp_remainder).await.is_err() {
                return;
            }
            tokio::select! {
                _ = tokio::io::copy(&mut gateway, &mut stream) => {}
                () = runtime.gone() => {}
            }
            let _ = stream.shutdown().await;
            return;
        }

        let Some(closed_request_head) = rewrite_head_connection_close(request_head) else {
            let _ = stream.write_all(answer(Answer::BadRequest).as_bytes()).await;
            return;
        };
        let sent_request = tokio::select! {
            result = async {
                gateway.write_all(&closed_request_head).await?;
                forward_request_body(parsed.body, request_remainder, &mut stream, &mut gateway).await
            } => result,
            () = runtime.gone() => return,
        };
        if sent_request.is_err() {
            return;
        }
        let _ = gateway.shutdown().await;

        let response = tokio::select! {
            response = read_response_head(&mut gateway) => response,
            () = runtime.gone() => None,
        };
        let Some((resp_bytes, resp_end)) = response else {
            return;
        };
        let resp_head = &resp_bytes[..resp_end];
        let resp_remainder = &resp_bytes[resp_end..];
        let Some((status, _)) = parse_response_status(resp_head) else {
            return;
        };
        if status == 101 {
            return;
        }
        let Some(closed_resp_head) = rewrite_head_connection_close(resp_head) else {
            return;
        };
        if stream.write_all(&closed_resp_head).await.is_err() {
            return;
        }
        if !resp_remainder.is_empty() && stream.write_all(resp_remainder).await.is_err() {
            return;
        }
        tokio::select! {
            _ = tokio::io::copy(&mut gateway, &mut stream) => {}
            () = runtime.gone() => {}
        }
        let _ = stream.shutdown().await;
    }
}

#[cfg(test)]
mod tests {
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
        tokio::spawn(async move {
            let (mut stream, _) = listener.accept().await.unwrap();
            let mut buf = Vec::new();
            stream.read_to_end(&mut buf).await.unwrap();
            seen_by_acme.lock().unwrap().extend_from_slice(&buf);
            let reply = "HTTP/1.1 200 OK\r\nContent-Length: 4\r\nConnection: keep-alive\r\n\r\nacme";
            stream.write_all(reply.as_bytes()).await.unwrap();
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

        let forwarded = String::from_utf8(received.lock().unwrap().clone()).unwrap();
        assert!(forwarded.contains("Connection: close\r\n"), "{forwarded}");
        assert!(
            !forwarded.contains("victim.cell.test"),
            "pipelined request for second tenant must never reach first tenant: {forwarded}"
        );
        assert!(!forwarded.contains("/secret"), "{forwarded}");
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
            let reply = "HTTP/1.1 101 Switching Protocols\r\nUpgrade: websocket\r\nConnection: Upgrade\r\n\r\n";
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
            let reply = "HTTP/1.1 403 Forbidden\r\nContent-Length: 2\r\nConnection: keep-alive\r\n\r\nno";
            stream.write_all(reply.as_bytes()).await.unwrap();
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
            head("POST / HTTP/1.1\r\nHost: a\r\nContent-Length: 5\r\nTransfer-Encoding: chunked\r\n\r\n"),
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
    async fn spec_cellfront_003_a_gateway_that_is_gone_gets_no_bytes_and_the_request_is_unavailable(
    ) {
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
}
