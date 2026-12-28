use std::{
    io,
    net::{IpAddr, SocketAddr},
    sync::Arc,
    time::Duration,
};

use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::{lookup_host, TcpListener, TcpStream},
    task::JoinSet,
};

use crate::{
    application::ports::Inbox,
    domain::{
        proxy_request::{
            head_end, parse_head, socket_owner, ProxyRefusal, ProxyRequest, MAX_HEAD_BYTES,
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
                || (v6.segments()[0] & 0xffc0) == 0xfe80)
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

async fn dial(dialer: Dialer, host: &str, port: u16) -> io::Result<TcpStream> {
    let addresses: Vec<SocketAddr> = lookup_host((host, port))
        .await?
        .filter(|address| reachable(address.ip()))
        .collect();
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
        Ok(mut upstream) => {
            let opened = match &request {
                ProxyRequest::Connect { .. } => client
                    .write_all(b"HTTP/1.1 200 Connection Established\r\n\r\n")
                    .await
                    .is_ok(),
                ProxyRequest::Forward { head, .. } => {
                    up += head.len() as u64;
                    upstream.write_all(head).await.is_ok()
                }
            };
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
