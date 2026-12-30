use crate::application::{PeerConnectFuture, PeerConnector};
use nessa_protocol::relay::wire::join;
use nessa_protocol::relay::{GatewayKey, RelayAddress};
use std::future::Future;
use std::io;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr, TcpStream};
use std::sync::{Mutex, PoisonError};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct IpSubnet {
    network: IpAddr,
    prefix_len: u8,
}

impl IpSubnet {
    pub fn new(network: IpAddr, prefix_len: u8) -> Option<Self> {
        match network {
            IpAddr::V4(_) => (prefix_len <= 32).then_some(Self {
                network,
                prefix_len,
            }),
            IpAddr::V6(v6) => {
                if prefix_len > 128 {
                    return None;
                }
                if let Some(v4) = v6.to_ipv4_mapped() {
                    if prefix_len < 96 {
                        return None;
                    }
                    return Some(Self {
                        network: IpAddr::V4(v4),
                        prefix_len: prefix_len - 96,
                    });
                }
                Some(Self {
                    network,
                    prefix_len,
                })
            }
        }
    }

    pub fn contains(&self, ip: IpAddr) -> bool {
        let ip = normalize_ip(ip);
        let network = normalize_ip(self.network);
        match (network, ip) {
            (IpAddr::V4(net), IpAddr::V4(addr)) => {
                if self.prefix_len == 0 {
                    return true;
                }
                let mask = u32::MAX << (32 - self.prefix_len);
                (u32::from(net) & mask) == (u32::from(addr) & mask)
            }
            (IpAddr::V6(net), IpAddr::V6(addr)) => {
                if self.prefix_len == 0 {
                    return true;
                }
                let mask = u128::MAX << (128 - self.prefix_len);
                (u128::from(net) & mask) == (u128::from(addr) & mask)
            }
            _ => false,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PeerAddressPolicy {
    allowed_subnets: Vec<IpSubnet>,
    allow_private: bool,
    allow_loopback: bool,
}

impl PeerAddressPolicy {
    pub fn public_only() -> Self {
        Self {
            allowed_subnets: Vec::new(),
            allow_private: false,
            allow_loopback: false,
        }
    }

    pub fn enrolled_peers() -> Self {
        Self {
            allowed_subnets: Vec::new(),
            allow_private: true,
            allow_loopback: false,
        }
    }

    pub fn with_allowed_subnets(subnets: Vec<IpSubnet>) -> Self {
        Self {
            allowed_subnets: subnets,
            allow_private: false,
            allow_loopback: false,
        }
    }

    #[cfg(any(test, feature = "test-support"))]
    pub fn public_and_loopback() -> Self {
        Self {
            allowed_subnets: Vec::new(),
            allow_private: true,
            allow_loopback: true,
        }
    }

    pub fn allows(&self, ip: IpAddr) -> bool {
        let normalized = normalize_ip(ip);
        if public_address(normalized) {
            return true;
        }
        if self.allow_private && private_peer_address(normalized) {
            return true;
        }
        if self.allow_loopback && normalized.is_loopback() {
            return true;
        }
        self.allowed_subnets
            .iter()
            .any(|subnet| subnet.contains(normalized))
    }
}

pub struct PolicyTcpPeerConnector {
    policy: PeerAddressPolicy,
}

impl PolicyTcpPeerConnector {
    pub fn new(policy: PeerAddressPolicy) -> Self {
        Self { policy }
    }

    pub fn public_only() -> Self {
        Self::new(PeerAddressPolicy::public_only())
    }
}

impl PeerConnector for PolicyTcpPeerConnector {
    fn connect(&self, address: SocketAddr) -> PeerConnectFuture<'_> {
        let policy = self.policy.clone();
        Box::pin(async move { connect_checked(address, &policy).await })
    }

    fn relay<'a>(&'a self, relay: &'a RelayAddress, key: GatewayKey) -> PeerConnectFuture<'a> {
        let policy = self.policy.clone();
        Box::pin(async move { relay_leg_checked(relay, key, &policy).await })
    }
}

pub struct TcpPeerConnector;

impl TcpPeerConnector {
    fn default_policy() -> PeerAddressPolicy {
        #[cfg(any(test, feature = "test-support"))]
        {
            PeerAddressPolicy::public_and_loopback()
        }
        #[cfg(not(any(test, feature = "test-support")))]
        {
            PeerAddressPolicy::enrolled_peers()
        }
    }
}

impl PeerConnector for TcpPeerConnector {
    fn connect(&self, address: SocketAddr) -> PeerConnectFuture<'_> {
        let policy = Self::default_policy();
        Box::pin(async move { connect_checked(address, &policy).await })
    }

    fn relay<'a>(&'a self, relay: &'a RelayAddress, key: GatewayKey) -> PeerConnectFuture<'a> {
        let policy = Self::default_policy();
        Box::pin(async move { relay_leg_checked(relay, key, &policy).await })
    }
}

fn refused_address(ip: IpAddr) -> io::Error {
    io::Error::new(
        io::ErrorKind::PermissionDenied,
        format!("peer address {ip} is not allowed by network policy"),
    )
}

async fn connect_checked(address: SocketAddr, policy: &PeerAddressPolicy) -> io::Result<TcpStream> {
    if !policy.allows(address.ip()) {
        return Err(refused_address(address.ip()));
    }
    let stream = tokio::net::TcpStream::connect(address).await?;
    blocking(stream)
}

fn blocking(stream: tokio::net::TcpStream) -> io::Result<TcpStream> {
    let stream = stream.into_std()?;
    stream.set_nonblocking(false)?;
    Ok(stream)
}

pub(super) async fn raced(
    direct: impl Future<Output = io::Result<TcpStream>>,
    relay: Option<impl Future<Output = io::Result<TcpStream>>>,
    head_start: impl Future<Output = ()>,
    refused: &Mutex<Option<io::Error>>,
) -> io::Result<TcpStream> {
    let Some(leg) = relay else {
        return direct.await;
    };
    tokio::pin!(direct);
    let direct_failed = tokio::select! {
        biased;
        connected = &mut direct => match connected {
            Ok(stream) => return Ok(stream),
            Err(_) => true,
        },
        () = head_start => false,
    };
    tokio::pin!(leg);
    if direct_failed {
        return leg.await;
    }
    tokio::select! {
        connected = &mut direct => match connected {
            Ok(stream) => Ok(stream),
            Err(_) => leg.await,
        },
        joined = &mut leg => match joined {
            Ok(stream) => Ok(stream),
            Err(error) => {
                *refused.lock().unwrap_or_else(PoisonError::into_inner) = Some(error);
                let connected = direct.await;
                let error = refused.lock().unwrap_or_else(PoisonError::into_inner).take();
                connected.map_err(|direct| error.unwrap_or(direct))
            }
        },
    }
}

async fn resolve_validated(
    address: &RelayAddress,
    policy: &PeerAddressPolicy,
) -> io::Result<Vec<SocketAddr>> {
    let resolved: Vec<SocketAddr> = tokio::net::lookup_host(address.as_str()).await?.collect();
    if resolved.is_empty() {
        return Err(io::Error::new(
            io::ErrorKind::AddrNotAvailable,
            "relay address resolved to no sockets",
        ));
    }
    for socket in &resolved {
        if !policy.allows(socket.ip()) {
            return Err(refused_address(socket.ip()));
        }
    }
    Ok(resolved)
}

async fn relay_leg_checked(
    address: &RelayAddress,
    key: GatewayKey,
    policy: &PeerAddressPolicy,
) -> io::Result<TcpStream> {
    let validated = resolve_validated(address, policy).await?;
    let mut last_error = None;
    for socket in validated {
        match tokio::net::TcpStream::connect(socket).await {
            Ok(mut stream) => {
                stream.set_nodelay(true)?;
                join(&mut stream, key, None).await?;
                return blocking(stream);
            }
            Err(error) => last_error = Some(error),
        }
    }
    Err(last_error.unwrap_or_else(|| io::Error::from(io::ErrorKind::AddrNotAvailable)))
}

fn normalize_ip(ip: IpAddr) -> IpAddr {
    match ip {
        IpAddr::V6(v6) => match v6.to_ipv4_mapped() {
            Some(v4) => IpAddr::V4(v4),
            None => IpAddr::V6(v6),
        },
        other => other,
    }
}

fn private_peer_address(ip: IpAddr) -> bool {
    match normalize_ip(ip) {
        IpAddr::V4(v4) => {
            let [a, b, _, _] = v4.octets();
            v4.is_private() || (a == 100 && (64..128).contains(&b))
        }
        IpAddr::V6(v6) => (v6.segments()[0] & 0xfe00) == 0xfc00,
    }
}

fn public_address(ip: IpAddr) -> bool {
    match normalize_ip(ip) {
        IpAddr::V4(ip) => public_v4(ip),
        IpAddr::V6(ip) => public_v6(ip),
    }
}

fn public_v4(ip: Ipv4Addr) -> bool {
    let [a, b, c, _] = ip.octets();
    (1..224).contains(&a)
        && a != 10
        && a != 127
        && !(a == 100 && (64..128).contains(&b))
        && !(a == 169 && b == 254)
        && !(a == 172 && (16..32).contains(&b))
        && !(a == 192 && ((b == 0 && (c == 0 || c == 2)) || b == 168 || (b == 88 && c == 99)))
        && !(a == 198 && (b == 18 || b == 19 || (b == 51 && c == 100)))
        && !(a == 203 && b == 0 && c == 113)
}

fn public_v6(ip: Ipv6Addr) -> bool {
    let s = ip.segments();
    (s[0] & 0xe000) == 0x2000
        && !(s[0] == 0x2001 && (s[1] < 0x0200 || s[1] == 0x0db8))
        && s[0] != 0x2002
        && !(s[0] == 0x3fff && s[1] < 0x1000)
}

#[cfg(test)]
#[path = "../../tests/connector.rs"]
mod tests;
