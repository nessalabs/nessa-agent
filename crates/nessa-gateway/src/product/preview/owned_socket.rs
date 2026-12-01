//! Before writing any request bytes, match the connected peer's exact TCP
//! tuple to a socket descriptor held by the harness process group. A port
//! number alone could have been rebound between discovery and connect.
use super::connections::{ConnectedPeer, PreviewConnections};
use async_trait::async_trait;
use std::{
    fs, io,
    net::{IpAddr, SocketAddr},
    path::Path,
};
use tokio::net::TcpStream;

/// The gateway host's TCP and procfs adapter. Ownership lookup fails closed
/// when the connected descriptor cannot be inspected.
pub struct GatewayPreviewConnections;

#[async_trait]
impl PreviewConnections for GatewayPreviewConnections {
    async fn connect(&self, target: SocketAddr) -> io::Result<ConnectedPeer> {
        let stream = TcpStream::connect(target).await?;
        Ok(ConnectedPeer {
            service: stream.peer_addr()?,
            client: stream.local_addr()?,
            stream: Box::new(stream),
        })
    }
    async fn held_by(
        &self,
        group: u32,
        service: SocketAddr,
        client: SocketAddr,
    ) -> io::Result<bool> {
        tokio::task::spawn_blocking(move || held(group, service, client)).await?
    }
}

// procfs prints each native-endian 32-bit word separately, even for IPv6.
fn address(ip: IpAddr, port: u16) -> String {
    let words = match ip {
        IpAddr::V4(ip) => format!("{:08X}", u32::from_ne_bytes(ip.octets())),
        IpAddr::V6(ip) => ip
            .octets()
            .as_chunks::<4>()
            .0
            .iter()
            .map(|w| format!("{:08X}", u32::from_ne_bytes(*w)))
            .collect(),
    };
    format!("{words}:{port:04X}")
}

pub(super) fn held(group: u32, service: SocketAddr, client: SocketAddr) -> io::Result<bool> {
    if let (IpAddr::V4(server), IpAddr::V4(peer)) = (service.ip(), client.ip()) {
        if table_holds(
            group,
            "/proc/net/tcp",
            address(server.into(), service.port()),
            address(peer.into(), client.port()),
        )? {
            return Ok(true);
        }
        // A dual-stack listener accepts an IPv4 client as IPv4-mapped IPv6.
        return table_holds(
            group,
            "/proc/net/tcp6",
            address(server.to_ipv6_mapped().into(), service.port()),
            address(peer.to_ipv6_mapped().into(), client.port()),
        );
    }
    table_holds(
        group,
        "/proc/net/tcp6",
        address(service.ip(), service.port()),
        address(client.ip(), client.port()),
    )
}

fn table_holds(group: u32, table: &str, service: String, client: String) -> io::Result<bool> {
    let tcp = fs::read_to_string(table)?;
    let inode = tcp.lines().skip(1).find_map(|line| {
        let mut fields = line.split_whitespace().skip(1);
        (fields.next()? == service && fields.next()? == client && fields.next()? == "01")
            .then(|| fields.nth(5))
            .flatten()
            .filter(|inode| *inode != "0")
    });
    let Some(inode) = inode else { return Ok(false) };
    let sought = format!("socket:[{inode}]");
    for entry in fs::read_dir("/proc")?.flatten() {
        if entry.file_name().to_string_lossy().parse::<u32>().is_err() {
            continue;
        }
        let path = entry.path();
        let Ok(stat) = fs::read_to_string(path.join("stat")) else {
            continue;
        };
        // A comm field may contain spaces and closing parentheses.
        let pgrp = stat
            .rsplit_once(')')
            .and_then(|(_, rest)| rest.split_whitespace().nth(2))
            .and_then(|field| field.parse::<u32>().ok());
        if pgrp != Some(group) {
            continue;
        }
        let Ok(files) = fs::read_dir(path.join("fd")) else {
            continue;
        };
        if files
            .flatten()
            .any(|fd| fs::read_link(fd.path()).is_ok_and(|link| link == Path::new(&sought)))
        {
            return Ok(true);
        }
    }
    Ok(false)
}
