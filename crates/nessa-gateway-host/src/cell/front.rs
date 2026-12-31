use super::child::ChildGateway;
use super::host::{DeploymentHost, Refusal};
use nessa_deployment::DeploymentId;
use nessa_gateway::server::entrypoint::origin::HEALTH;
use nessa_timer::clock;
use std::sync::Arc;
use std::time::Duration;
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};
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
        } else if name.eq_ignore_ascii_case("upgrade") && trimmed.eq_ignore_ascii_case("websocket")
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
    let websocket_upgrade = method == "GET" && has_upgrade_connection && has_websocket_upgrade;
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
    let verified_ws_101 =
        status_line.starts_with("HTTP/1.1 ") && code == 101 && has_upgrade_conn && has_ws_upgrade;
    Some((code, verified_ws_101))
}

struct BufferedReader<'a, R> {
    prefix: &'a [u8],
    offset: usize,
    stream: &'a mut R,
}

impl<'a, R: AsyncRead + Unpin> BufferedReader<'a, R> {
    fn new(prefix: &'a [u8], stream: &'a mut R) -> Self {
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

    async fn copy_exact<W: AsyncWrite + Unpin>(
        &mut self,
        mut remaining: u64,
        dst: &mut W,
    ) -> std::io::Result<()> {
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

async fn forward_request_body<R: AsyncRead + Unpin, W: AsyncWrite + Unpin>(
    body: BodyFraming,
    remainder: &[u8],
    client: &mut R,
    gateway: &mut W,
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

async fn read_response_head<R: AsyncRead + Unpin>(gateway: &mut R) -> Option<(Vec<u8>, usize)> {
    read_response_head_with_prefix(gateway, Vec::new()).await
}

async fn read_response_head_with_prefix<R: AsyncRead + Unpin>(
    gateway: &mut R,
    mut bytes: Vec<u8>,
) -> Option<(Vec<u8>, usize)> {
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

async fn forward_http_response<R: AsyncRead + Unpin, W: AsyncWrite + Unpin>(
    gateway: &mut R,
    client: &mut W,
) {
    let mut prefix = Vec::with_capacity(2048);
    loop {
        let Some((resp_bytes, resp_end)) = read_response_head_with_prefix(gateway, prefix).await
        else {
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
        if (100..200).contains(&status) {
            if client.write_all(resp_head).await.is_err() || client.flush().await.is_err() {
                return;
            }
            prefix = resp_remainder.to_vec();
            continue;
        }
        let Some(closed_resp_head) = rewrite_head_connection_close(resp_head) else {
            return;
        };
        if client.write_all(&closed_resp_head).await.is_err() {
            return;
        }
        if !resp_remainder.is_empty() && client.write_all(resp_remainder).await.is_err() {
            return;
        }
        let _ = tokio::io::copy(gateway, client).await;
        let _ = client.shutdown().await;
        return;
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
            let _ = gateway.shutdown().await;
            let _ = stream.shutdown().await;
            return;
        }

        let Some(closed_request_head) = rewrite_head_connection_close(request_head) else {
            let _ = stream
                .write_all(answer(Answer::BadRequest).as_bytes())
                .await;
            return;
        };
        let sent_head = tokio::select! {
            result = gateway.write_all(&closed_request_head) => result,
            () = runtime.gone() => return,
        };
        if sent_head.is_err() {
            return;
        }
        let (mut client_read, mut client_write) = tokio::io::split(stream);
        let (mut gw_read, mut gw_write) = tokio::io::split(gateway);
        {
            let req_fut = forward_request_body(
                parsed.body,
                request_remainder,
                &mut client_read,
                &mut gw_write,
            );
            let resp_fut = forward_http_response(&mut gw_read, &mut client_write);
            tokio::pin!(req_fut);
            tokio::pin!(resp_fut);
            tokio::select! {
                () = runtime.gone() => {}
                () = &mut resp_fut => {}
                req_res = &mut req_fut => {
                    if req_res.is_ok() {
                        tokio::select! {
                            () = runtime.gone() => {}
                            () = &mut resp_fut => {}
                        }
                    }
                }
            }
        }
        let _ = gw_write.shutdown().await;
        let _ = client_write.shutdown().await;
    }
}

#[cfg(test)]
#[path = "../../tests/unit/front_tests.rs"]
mod tests;
