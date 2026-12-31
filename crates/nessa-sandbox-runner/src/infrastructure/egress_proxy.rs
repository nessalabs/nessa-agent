use std::{
    io,
    net::{IpAddr, SocketAddr},
    sync::Arc,
    time::Duration,
};

use tokio::{
    io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt},
    net::{lookup_host, TcpListener, TcpStream},
    task::JoinSet,
};

use crate::{
    application::ports::Inbox,
    domain::{
        proxy_request::{
            head_end, parse_head, socket_owner, ProxyBody, ProxyRefusal, ProxyRequest,
            MAX_HEAD_BYTES,
        },
        runner::Event,
    },
    infrastructure::{marked::Dialer, sockets::Tickets},
};

const CONNECT_TIMEOUT: Duration = Duration::from_secs(15);
const HEAD_TIMEOUT: Duration = Duration::from_secs(15);

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ProxySetup {
    pub attribution: Attribution,
    pub dialer: Dialer,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Attribution {
    ProcNet,
    Fixed(u32),
}

pub fn reachable(ip: IpAddr) -> bool {
    let ip = match ip {
        IpAddr::V6(v6) => v6.to_ipv4_mapped().map_or(IpAddr::V6(v6), IpAddr::V4),
        v4 => v4,
    };
    match ip {
        IpAddr::V4(v4) => {
            let [a, b, _, _] = v4.octets();
            let cgnat = a == 100 && (b & 0b1100_0000) == 64;
            let benchmark = a == 198 && (b == 18 || b == 19);
            let reserved = a >= 240;
            !(v4.is_private()
                || cgnat
                || benchmark
                || reserved
                || v4.is_loopback()
                || v4.is_link_local()
                || v4.is_unspecified()
                || v4.is_multicast()
                || v4.is_broadcast()
                || v4.is_documentation())
        }
        IpAddr::V6(v6) => {
            let s = v6.segments();
            (s[0] & 0xe000) == 0x2000
                && !(s[0] == 0x2001 && (s[1] < 0x0200 || s[1] == 0x0db8))
                && s[0] != 0x2002
                && !(s[0] == 0x3fff && s[1] < 0x1000)
        }
    }
}

fn owner(attribution: Attribution, client: SocketAddr, listener: SocketAddr) -> Option<u32> {
    match attribution {
        Attribution::Fixed(uid) => Some(uid),
        Attribution::ProcNet => ["/proc/net/tcp", "/proc/net/tcp6"]
            .iter()
            .find_map(|table| {
                std::fs::read_to_string(table)
                    .ok()
                    .and_then(|table| socket_owner(&table, client, listener))
            }),
    }
}

async fn read_head(stream: &mut TcpStream) -> io::Result<(Vec<u8>, Vec<u8>)> {
    let mut buffer = Vec::with_capacity(1024);
    let mut chunk = [0u8; 1024];
    loop {
        if let Some(end) = head_end(&buffer) {
            let rest = buffer.split_off(end);
            return Ok((buffer, rest));
        }
        if buffer.len() >= MAX_HEAD_BYTES {
            return Err(io::Error::new(io::ErrorKind::InvalidData, "head too long"));
        }
        let read = stream.read(&mut chunk).await?;
        if read == 0 {
            return Err(io::ErrorKind::UnexpectedEof.into());
        }
        buffer.extend_from_slice(&chunk[..read]);
    }
}

fn reachable_literal_ip(ip: IpAddr) -> bool {
    let ip = match ip {
        IpAddr::V6(v6) => v6.to_ipv4_mapped().map_or(IpAddr::V6(v6), IpAddr::V4),
        v4 => v4,
    };
    match ip {
        IpAddr::V4(v4) => {
            !(v4.is_loopback()
                || v4.is_link_local()
                || v4.is_unspecified()
                || v4.is_multicast()
                || v4.is_broadcast())
        }
        IpAddr::V6(v6) => {
            !(v6.is_loopback()
                || v6.is_unspecified()
                || v6.is_multicast()
                || v6.is_unicast_link_local())
        }
    }
}

async fn dial(dialer: Dialer, host: &str, port: u16) -> io::Result<TcpStream> {
    let addresses: Vec<SocketAddr> = if let Ok(literal) = host.parse::<IpAddr>() {
        if reachable_literal_ip(literal) {
            vec![SocketAddr::new(literal, port)]
        } else {
            Vec::new()
        }
    } else {
        lookup_host((host, port))
            .await?
            .filter(|address| reachable(address.ip()))
            .collect()
    };
    let mut last = io::Error::new(io::ErrorKind::NotFound, "no reachable address");
    for address in addresses {
        match nessa_timer::clock::timeout(CONNECT_TIMEOUT, dialer.connect(address)).await {
            Ok(Ok(stream)) => return Ok(stream),
            Ok(Err(error)) => last = error,
            Err(_) => last = io::ErrorKind::TimedOut.into(),
        }
    }
    Err(last)
}

async fn answer(stream: &mut TcpStream, status: &str) {
    let _ = stream
        .write_all(
            format!("HTTP/1.1 {status}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n")
                .as_bytes(),
        )
        .await;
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

    async fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        if self.offset < self.prefix.len() {
            let take = (self.prefix.len() - self.offset).min(buf.len());
            buf[..take].copy_from_slice(&self.prefix[self.offset..self.offset + take]);
            self.offset += take;
            return Ok(take);
        }
        self.stream.read(buf).await
    }

    async fn read_line(&mut self, max_len: usize) -> io::Result<Vec<u8>> {
        let mut line = Vec::new();
        let mut byte = [0u8; 1];
        loop {
            if line.len() >= max_len {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    "chunk header line too long",
                ));
            }
            let n = self.read(&mut byte).await?;
            if n == 0 {
                return Err(io::Error::from(io::ErrorKind::UnexpectedEof));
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
    ) -> io::Result<u64> {
        let mut buf = [0u8; 8192];
        let mut copied = 0u64;
        while remaining > 0 {
            let want = usize::try_from(remaining)
                .unwrap_or(buf.len())
                .min(buf.len());
            let n = self.read(&mut buf[..want]).await?;
            if n == 0 {
                return Err(io::Error::from(io::ErrorKind::UnexpectedEof));
            }
            dst.write_all(&buf[..n]).await?;
            remaining -= n as u64;
            copied += n as u64;
        }
        Ok(copied)
    }
}

async fn forward_chunked_body<R: AsyncRead + Unpin, W: AsyncWrite + Unpin>(
    early: &[u8],
    client: &mut R,
    upstream: &mut W,
) -> io::Result<u64> {
    let mut reader = BufferedReader::new(early, client);
    let mut sent = 0u64;
    loop {
        let line = reader.read_line(1024).await?;
        let size_text = std::str::from_utf8(&line[..line.len() - 2])
            .map_err(|_| io::Error::from(io::ErrorKind::InvalidData))?;
        if size_text.bytes().any(|b| b == b'\r' || b == b'\n') {
            return Err(io::Error::from(io::ErrorKind::InvalidData));
        }
        let hex_part = size_text.split(';').next().unwrap_or("");
        if hex_part.is_empty() || !hex_part.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Err(io::Error::from(io::ErrorKind::InvalidData));
        }
        let chunk_len = u64::from_str_radix(hex_part, 16)
            .map_err(|_| io::Error::from(io::ErrorKind::InvalidData))?;
        upstream.write_all(&line).await?;
        sent += line.len() as u64;
        if chunk_len == 0 {
            let mut trailer_bytes = 0usize;
            loop {
                let trailer = reader.read_line(4096).await?;
                trailer_bytes = trailer_bytes.saturating_add(trailer.len());
                if trailer_bytes > MAX_HEAD_BYTES {
                    return Err(io::Error::from(io::ErrorKind::InvalidData));
                }
                upstream.write_all(&trailer).await?;
                sent += trailer.len() as u64;
                if trailer == b"\r\n" {
                    return Ok(sent);
                }
            }
        }
        sent += reader.copy_exact(chunk_len, upstream).await?;
        let crlf = reader.read_line(2).await?;
        if crlf != b"\r\n" {
            return Err(io::Error::from(io::ErrorKind::InvalidData));
        }
        upstream.write_all(&crlf).await?;
        sent += crlf.len() as u64;
    }
}

async fn forward_single_transaction(
    client: &mut TcpStream,
    upstream: &mut TcpStream,
    head: &[u8],
    early: &[u8],
    body: ProxyBody,
) -> (u64, u64) {
    if let ProxyBody::ContentLength(content_length) = body {
        if early.len() as u64 > content_length {
            answer(client, "400 Bad Request").await;
            return (0, 0);
        }
    }
    if upstream.write_all(head).await.is_err() {
        return (0, 0);
    }
    let head_len = head.len() as u64;
    let (mut client_read, mut client_write) = client.split();
    let (mut upstream_read, mut upstream_write) = upstream.split();

    let (up, down) = {
        let req_fut = async {
            let mut body_up = 0u64;
            match body {
                ProxyBody::ContentLength(content_length) => {
                    if !early.is_empty() {
                        upstream_write.write_all(early).await?;
                        body_up += early.len() as u64;
                    }
                    let remaining = content_length - early.len() as u64;
                    if remaining > 0 {
                        let copied = tokio::io::copy(
                            &mut (&mut client_read).take(remaining),
                            &mut upstream_write,
                        )
                        .await?;
                        body_up += copied;
                        if copied < remaining {
                            return Err(io::Error::from(io::ErrorKind::UnexpectedEof));
                        }
                    }
                    Ok(body_up)
                }
                ProxyBody::Chunked => {
                    forward_chunked_body(early, &mut client_read, &mut upstream_write).await
                }
            }
        };
        let resp_fut = tokio::io::copy(&mut upstream_read, &mut client_write);
        tokio::pin!(req_fut);
        tokio::pin!(resp_fut);

        tokio::select! {
            resp_res = &mut resp_fut => (head_len, resp_res.unwrap_or(0)),
            req_res = &mut req_fut => match req_res {
                Ok(body_up) => {
                    let down = resp_fut.await.unwrap_or(0);
                    (head_len + body_up, down)
                }
                Err(_) => (head_len, 0),
            },
        }
    };
    let _ = upstream_write.shutdown().await;
    let _ = client_write.shutdown().await;
    (up, down)
}

async fn serve_one(
    mut client: TcpStream,
    peer: SocketAddr,
    local: SocketAddr,
    setup: ProxySetup,
    tickets: Arc<Tickets>,
    inbox: Inbox,
) {
    let Ok(Ok((head, early))) =
        nessa_timer::clock::timeout(HEAD_TIMEOUT, read_head(&mut client)).await
    else {
        answer(&mut client, "400 Bad Request").await;
        return;
    };
    let request = match parse_head(&head) {
        Ok(request) => request,
        Err(ProxyRefusal::Method) => return answer(&mut client, "405 Method Not Allowed").await,
        Err(ProxyRefusal::Malformed) => return answer(&mut client, "400 Bad Request").await,
    };
    if let ProxyRequest::Forward {
        body: ProxyBody::ContentLength(content_length),
        ..
    } = &request
    {
        if early.len() as u64 > *content_length {
            return answer(&mut client, "400 Bad Request").await;
        }
    }
    let Some(uid) = owner(setup.attribution, peer, local) else {
        return answer(&mut client, "403 Forbidden").await;
    };
    let (ticket, allowed) = tickets.open_egress();
    if inbox
        .send(Event::EgressAsked {
            ticket,
            uid,
            host: request.host().to_owned(),
            port: request.port(),
        })
        .is_err()
    {
        return answer(&mut client, "503 Service Unavailable").await;
    }
    if !allowed.await.unwrap_or(false) {
        return answer(&mut client, "403 Forbidden").await;
    }
    let (mut up, mut down) = (0u64, 0u64);
    match dial(setup.dialer, request.host(), request.port()).await {
        Err(_) => answer(&mut client, "502 Bad Gateway").await,
        Ok(mut upstream) => match &request {
            ProxyRequest::Connect { .. } => {
                let opened = client
                    .write_all(b"HTTP/1.1 200 Connection Established\r\n\r\n")
                    .await
                    .is_ok();
                if opened && (early.is_empty() || upstream.write_all(&early).await.is_ok()) {
                    up += early.len() as u64;
                    if let Ok((sent, received)) =
                        tokio::io::copy_bidirectional(&mut client, &mut upstream).await
                    {
                        up += sent;
                        down += received;
                    }
                }
            }
            ProxyRequest::Forward { head, body, .. } => {
                let (sent, received) =
                    forward_single_transaction(&mut client, &mut upstream, head, &early, *body)
                        .await;
                up += sent;
                down += received;
            }
        },
    }
    let _ = inbox.send(Event::EgressClosed {
        ticket,
        bytes_up: up,
        bytes_down: down,
    });
}

pub fn serve(
    listener: TcpListener,
    setup: ProxySetup,
    tickets: Arc<Tickets>,
    inbox: Inbox,
    tasks: &mut JoinSet<()>,
) {
    tasks.spawn(async move {
        let Ok(local) = listener.local_addr() else {
            return;
        };
        let mut connections = JoinSet::new();
        while let Ok((client, peer)) = listener.accept().await {
            while connections.try_join_next().is_some() {}
            connections.spawn(serve_one(
                client,
                peer,
                local,
                setup,
                tickets.clone(),
                inbox.clone(),
            ));
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reachable_rejects_private_cgnat_ula_link_local_and_mapped_addresses() {
        let blocked = [
            "10.0.0.1",
            "172.16.0.1",
            "172.31.255.254",
            "192.168.1.1",
            "100.64.0.1",
            "100.127.255.254",
            "127.0.0.1",
            "169.254.169.254",
            "0.0.0.0",
            "255.255.255.255",
            "192.0.2.1",
            "198.51.100.1",
            "203.0.113.1",
            "224.0.0.1",
            "240.0.0.1",
            "::1",
            "::",
            "fc00::1",
            "fd12:3456::1",
            "fe80::1",
            "ff02::1",
            "2001:db8::1",
            "2001:10::1",
            "2001:2::1",
            "2002::1",
            "2001::1",
            "3fff::1",
            "64:ff9b::1",
            "100::1",
            "::ffff:10.0.0.1",
            "::ffff:100.64.0.1",
            "::ffff:169.254.169.254",
            "::ffff:127.0.0.1",
            "::ffff:192.168.1.1",
            "::10.0.0.1",
        ];
        for ip in blocked {
            let parsed: IpAddr = ip.parse().unwrap();
            assert!(!reachable(parsed), "expected {ip} to be blocked");
        }
        for allowed in [
            "1.1.1.1",
            "8.8.8.8",
            "93.184.216.34",
            "2606:2800:220:1:248:1893:25c8:1946",
        ] {
            let parsed: IpAddr = allowed.parse().unwrap();
            assert!(reachable(parsed), "expected {allowed} to be reachable");
        }
    }

    #[tokio::test]
    async fn forward_single_transaction_blocks_pipelined_second_request() {
        let upstream_listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let upstream_addr = upstream_listener.local_addr().unwrap();
        let proxy_listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let proxy_addr = proxy_listener.local_addr().unwrap();

        let upstream_task = tokio::spawn(async move {
            let (mut sock, _) = upstream_listener.accept().await.unwrap();
            let mut received = Vec::new();
            let mut chunk = [0u8; 512];
            let head_len = loop {
                if let Some(end) = head_end(&received) {
                    break end;
                }
                let n = sock.read(&mut chunk).await.unwrap();
                assert!(n > 0);
                received.extend_from_slice(&chunk[..n]);
            };
            while received.len() < head_len + 4 {
                let n = sock.read(&mut chunk).await.unwrap();
                assert!(n > 0);
                received.extend_from_slice(&chunk[..n]);
            }
            nessa_timer::clock::sleep(Duration::from_millis(20)).await;
            let mut probe = [0u8; 1];
            assert!(
                !matches!(sock.try_read(&mut probe), Ok(0)),
                "upstream must not receive premature EOF before replying"
            );
            sock.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\nConnection: close\r\n\r\nok")
                .await
                .unwrap();
            sock.shutdown().await.unwrap();
            let mut tail = Vec::new();
            let _ = sock.read_to_end(&mut tail).await;
            received.extend_from_slice(&tail);
            received
        });

        let proxy_task = tokio::spawn(async move {
            let (mut client, _) = proxy_listener.accept().await.unwrap();
            let mut upstream = TcpStream::connect(upstream_addr).await.unwrap();
            let head = b"POST /first HTTP/1.1\r\nHost: example.com\r\nConnection: close\r\nContent-Length: 4\r\n\r\n";
            forward_single_transaction(
                &mut client,
                &mut upstream,
                head,
                b"body",
                ProxyBody::ContentLength(4),
            )
            .await
        });

        let mut client = TcpStream::connect(proxy_addr).await.unwrap();
        client
            .write_all(b"GET /smuggled HTTP/1.1\r\nHost: evil.internal\r\n\r\n")
            .await
            .unwrap();
        let mut response = Vec::new();
        let _ = client.read_to_end(&mut response).await;

        let upstream_received = upstream_task.await.unwrap();
        let upstream_text = String::from_utf8_lossy(&upstream_received);
        assert!(upstream_text.contains("Host: example.com\r\n"));
        assert!(upstream_text.contains("Connection: close\r\n"));
        assert!(upstream_text.ends_with("body"));
        assert!(!upstream_text.contains("/smuggled"));
        let (_up, down) = proxy_task.await.unwrap();
        assert!(down > 0);
        if !response.is_empty() {
            assert!(String::from_utf8_lossy(&response).ends_with("ok"));
        }
    }

    #[tokio::test]
    async fn forward_single_transaction_forwards_chunked_body_and_drops_smuggled_tail() {
        let upstream_listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let upstream_addr = upstream_listener.local_addr().unwrap();
        let proxy_listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let proxy_addr = proxy_listener.local_addr().unwrap();

        let upstream_task = tokio::spawn(async move {
            let (mut sock, _) = upstream_listener.accept().await.unwrap();
            let mut received = Vec::new();
            let mut chunk = [0u8; 512];
            while !received.windows(5).any(|w| w == b"0\r\n\r\n") {
                let n = sock.read(&mut chunk).await.unwrap();
                assert!(n > 0);
                received.extend_from_slice(&chunk[..n]);
            }
            sock.write_all(
                b"HTTP/1.1 200 OK\r\nContent-Length: 4\r\nConnection: close\r\n\r\ndone",
            )
            .await
            .unwrap();
            sock.shutdown().await.unwrap();
            let mut tail = Vec::new();
            let _ = sock.read_to_end(&mut tail).await;
            received.extend_from_slice(&tail);
            received
        });

        let proxy_task = tokio::spawn(async move {
            let (mut client, _) = proxy_listener.accept().await.unwrap();
            let mut upstream = TcpStream::connect(upstream_addr).await.unwrap();
            let head = b"POST /chunked HTTP/1.1\r\nHost: example.com\r\nConnection: close\r\nTransfer-Encoding: chunked\r\n\r\n";
            forward_single_transaction(
                &mut client,
                &mut upstream,
                head,
                b"5\r\nhello\r\n",
                ProxyBody::Chunked,
            )
            .await
        });

        let mut client = TcpStream::connect(proxy_addr).await.unwrap();
        client
            .write_all(b"0\r\n\r\nGET /smuggled HTTP/1.1\r\nHost: evil.internal\r\n\r\n")
            .await
            .unwrap();
        let mut response = Vec::new();
        let _ = client.read_to_end(&mut response).await;

        let upstream_received = upstream_task.await.unwrap();
        let upstream_text = String::from_utf8_lossy(&upstream_received);
        assert!(
            upstream_text.ends_with("5\r\nhello\r\n0\r\n\r\n"),
            "{upstream_text}"
        );
        assert!(!upstream_text.contains("/smuggled"), "{upstream_text}");
        let (_up, down) = proxy_task.await.unwrap();
        assert!(down > 0);
        assert!(String::from_utf8_lossy(&response).ends_with("done"));
    }

    #[tokio::test]
    async fn forward_single_transaction_forwards_100_continue_before_body() {
        let upstream_listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let upstream_addr = upstream_listener.local_addr().unwrap();
        let proxy_listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let proxy_addr = proxy_listener.local_addr().unwrap();

        let upstream_task = tokio::spawn(async move {
            let (mut sock, _) = upstream_listener.accept().await.unwrap();
            let mut buf = Vec::new();
            let mut chunk = [0u8; 512];
            while head_end(&buf).is_none() {
                let n = sock.read(&mut chunk).await.unwrap();
                assert!(n > 0);
                buf.extend_from_slice(&chunk[..n]);
            }
            sock.write_all(b"HTTP/1.1 100 Continue\r\n\r\n")
                .await
                .unwrap();
            sock.flush().await.unwrap();
            let head_len = head_end(&buf).unwrap();
            while buf.len() < head_len + 4 {
                let n = sock.read(&mut chunk).await.unwrap();
                assert!(n > 0);
                buf.extend_from_slice(&chunk[..n]);
            }
            sock.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\nConnection: close\r\n\r\nok")
                .await
                .unwrap();
            sock.shutdown().await.unwrap();
        });

        let proxy_task = tokio::spawn(async move {
            let (mut client, _) = proxy_listener.accept().await.unwrap();
            let mut upstream = TcpStream::connect(upstream_addr).await.unwrap();
            let head = b"POST /upload HTTP/1.1\r\nHost: example.com\r\nExpect: 100-continue\r\nContent-Length: 4\r\nConnection: close\r\n\r\n";
            forward_single_transaction(
                &mut client,
                &mut upstream,
                head,
                b"",
                ProxyBody::ContentLength(4),
            )
            .await
        });

        let mut client = TcpStream::connect(proxy_addr).await.unwrap();
        let mut interim = vec![0u8; 25];
        nessa_timer::clock::timeout(Duration::from_secs(2), client.read_exact(&mut interim))
            .await
            .expect("100 Continue must arrive before body is sent")
            .unwrap();
        assert_eq!(&interim, b"HTTP/1.1 100 Continue\r\n\r\n");

        client.write_all(b"body").await.unwrap();
        let mut final_resp = Vec::new();
        nessa_timer::clock::timeout(Duration::from_secs(2), client.read_to_end(&mut final_resp))
            .await
            .unwrap()
            .unwrap();
        assert!(String::from_utf8_lossy(&final_resp).ends_with("\r\n\r\nok"));
        upstream_task.await.unwrap();
        let (_up, down) = proxy_task.await.unwrap();
        assert!(down > 0);
    }
}
