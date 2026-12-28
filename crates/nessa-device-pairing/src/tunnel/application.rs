use nessa_protocol::tunnel::TunnelAddress;
use sha2::{Digest, Sha256};
use std::{fmt, net::SocketAddr};
use tokio::sync::watch;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TunnelStatus {
    Starting,
    Ready(TunnelAddress),
    Failed(TunnelFailure),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TunnelFailure {
    Unavailable(&'static str),
    Start,
    NotReady,
}

impl TunnelFailure {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Unavailable(reason) => reason,
            Self::Start => "start",
            Self::NotReady => "not_ready",
        }
    }
}

pub type LaunchRefusal = std::sync::Arc<std::sync::Mutex<Option<TunnelFailure>>>;

pub const DEFAULT_TUNNEL_INGRESS: SocketAddr =
    SocketAddr::new(std::net::IpAddr::V4(std::net::Ipv4Addr::LOCALHOST), 47651);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TunnelMode {
    Quick,
    Named,
}

impl TunnelMode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Quick => "quick",
            Self::Named => "named",
        }
    }
}

#[derive(Clone, PartialEq, Eq)]
pub struct TunnelSetting {
    pub ingress: SocketAddr,
    pub provider: TunnelProvider,
}

#[derive(Clone, PartialEq, Eq)]
pub enum TunnelProvider {
    Cloudflare(CloudflareTunnel),
}

#[derive(Clone, PartialEq, Eq)]
pub enum CloudflareTunnel {
    Quick,
    Named {
        address: TunnelAddress,
        token: TunnelToken,
    },
}

#[derive(Clone, PartialEq, Eq)]
pub struct TunnelToken(String);

impl TunnelToken {
    pub const MAX_BYTES: usize = 4096;

    pub fn new(token: String) -> Option<Self> {
        (!token.is_empty()
            && token.len() <= Self::MAX_BYTES
            && token.bytes().all(|byte| byte.is_ascii_graphic()))
        .then_some(Self(token))
    }

    pub fn fingerprint(&self) -> String {
        use sha2::{Digest, Sha256};
        Sha256::digest(self.0.as_bytes())[..8]
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect()
    }

    pub fn expose(&self) -> &str {
        &self.0
    }

    pub fn digest(&self) -> String {
        Sha256::digest(self.0.as_bytes())
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect()
    }
}

impl fmt::Debug for TunnelToken {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("TunnelToken(..)")
    }
}

impl fmt::Debug for TunnelSetting {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("TunnelSetting")
            .field("ingress", &self.ingress)
            .field("mode", &self.mode())
            .finish()
    }
}

impl TunnelSetting {
    pub fn mode(&self) -> TunnelMode {
        match &self.provider {
            TunnelProvider::Cloudflare(CloudflareTunnel::Quick) => TunnelMode::Quick,
            TunnelProvider::Cloudflare(CloudflareTunnel::Named { .. }) => TunnelMode::Named,
        }
    }
    pub fn identity(&self) -> String {
        let provider = match &self.provider {
            TunnelProvider::Cloudflare(CloudflareTunnel::Quick) => "cloudflare quick".to_owned(),
            TunnelProvider::Cloudflare(CloudflareTunnel::Named { address, token }) => {
                format!("cloudflare named {} {}", address.as_str(), token.digest())
            }
        };
        format!("{provider} ingress {}", self.ingress)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SecretRevocation {
    Unpaired,
    CredentialRevoked,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SecretError {
    Audit,
    Storage,
}

pub trait DeviceTunnelSecrets: Send + Sync {
    fn issue(
        &self,
        credential_id: &str,
        device_key: &[u8; 32],
        initiator: &str,
    ) -> Result<[u8; 32], SecretError>;

    fn revoke(
        &self,
        credential_id: &str,
        cause: SecretRevocation,
        initiator: &str,
    ) -> Result<(), SecretError>;

    fn accepts(&self, presented: &[u8]) -> bool;

    fn authorize_lookup(
        &self,
        gateway: &nessa_protocol::relay::GatewayKey,
        nonce: &[u8; 32],
        mac: &[u8; 32],
    ) -> bool;
}

#[derive(Default)]
pub struct MemoryDeviceSecrets {
    rows: std::sync::Mutex<Vec<MemorySecret>>,
}

struct MemorySecret {
    credential_id: String,
    secret: [u8; 32],
}

impl MemoryDeviceSecrets {
    pub fn new() -> Self {
        Self::default()
    }
}

impl DeviceTunnelSecrets for MemoryDeviceSecrets {
    fn issue(
        &self,
        credential_id: &str,
        _device_key: &[u8; 32],
        _initiator: &str,
    ) -> Result<[u8; 32], SecretError> {
        let mut rows = self.rows.lock().unwrap_or_else(|error| error.into_inner());
        if let Some(row) = rows.iter().find(|row| row.credential_id == credential_id) {
            return Ok(row.secret);
        }
        let mut secret = [0; 32];
        getrandom::fill(&mut secret).map_err(|_| SecretError::Storage)?;
        rows.push(MemorySecret {
            credential_id: credential_id.to_owned(),
            secret,
        });
        Ok(secret)
    }

    fn revoke(
        &self,
        credential_id: &str,
        _cause: SecretRevocation,
        _initiator: &str,
    ) -> Result<(), SecretError> {
        let mut rows = self.rows.lock().unwrap_or_else(|error| error.into_inner());
        rows.retain(|row| row.credential_id != credential_id);
        Ok(())
    }

    fn accepts(&self, presented: &[u8]) -> bool {
        let rows = self.rows.lock().unwrap_or_else(|error| error.into_inner());
        any_match(
            presented,
            &rows.iter().map(|row| row.secret).collect::<Vec<_>>(),
        )
    }

    fn authorize_lookup(
        &self,
        gateway: &nessa_protocol::relay::GatewayKey,
        nonce: &[u8; 32],
        mac: &[u8; 32],
    ) -> bool {
        let rows = self.rows.lock().unwrap_or_else(|error| error.into_inner());
        any_mac(
            &rows.iter().map(|row| row.secret).collect::<Vec<_>>(),
            gateway,
            nonce,
            mac,
        )
    }
}

pub fn any_match(presented: &[u8], secrets: &[[u8; 32]]) -> bool {
    use subtle::{Choice, ConstantTimeEq};
    let mut candidate = [0; 32];
    let length_ok = Choice::from(u8::from(presented.len() == 32));
    if presented.len() == 32 {
        candidate.copy_from_slice(presented);
    }
    let mut matched = Choice::from(0);
    if secrets.is_empty() {
        let _ = candidate.ct_eq(&[0; 32]);
        return false;
    }
    for secret in secrets {
        matched |= candidate.ct_eq(secret);
    }
    bool::from(matched & length_ok)
}

pub fn any_mac(
    secrets: &[[u8; 32]],
    gateway: &nessa_protocol::relay::GatewayKey,
    nonce: &[u8; 32],
    mac: &[u8; 32],
) -> bool {
    use nessa_protocol::relay::tunnel_lookup_mac;
    use subtle::{Choice, ConstantTimeEq};
    let dummy = [0; 32];
    let list: &[[u8; 32]] = if secrets.is_empty() {
        std::slice::from_ref(&dummy)
    } else {
        secrets
    };
    let mut matched = Choice::from(0);
    for secret in list {
        matched |= mac.ct_eq(&tunnel_lookup_mac(secret, gateway, nonce));
    }
    bool::from(matched & Choice::from(u8::from(!secrets.is_empty())))
}

#[derive(Clone)]
pub struct TunnelView {
    pub status: watch::Receiver<TunnelStatus>,
}

impl TunnelView {
    pub fn address(&self) -> Option<TunnelAddress> {
        match &*self.status.borrow() {
            TunnelStatus::Ready(address) => Some(address.clone()),
            _ => None,
        }
    }
}
