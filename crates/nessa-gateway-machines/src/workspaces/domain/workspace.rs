//! Validated connection values and durable allocation facts. No IO or clocks.
use super::Agent37Connection;
use nessa_vault::domain::Secret;
use sha2::{Digest, Sha256};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Failure {
    Locked,
    NotConfigured,
    InvalidInput,
    Storage,
    Provider,
    EnvironmentUnavailable,
    WorkerUnavailable,
    Missing,
}

/// Who Nessa is on Boat: the user's infrastructure token. Transient,
/// redacted and zeroizing. It says nothing about any VM.
#[derive(Clone)]
pub struct BoatAccount {
    pub token: Secret,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MadeFrom {
    pub template: String,
    pub environment: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AccountName(String);

impl AccountName {
    pub fn parse(name: impl Into<String>) -> Option<Self> {
        let name = name.into();
        let (kind, rest) = name.split_once(':')?;
        (matches!(kind, SIGNED_IN | BY_KEY) && !rest.is_empty()).then_some(Self(name))
    }

    fn signed_in(login: &str) -> Self {
        Self(format!("{SIGNED_IN}:{login}"))
    }

    fn by_key(key: &Secret) -> Self {
        let digest = Sha256::digest(key.as_slice());
        let short: String = digest[..16].iter().map(|b| format!("{b:02x}")).collect();
        Self(format!("{BY_KEY}:{short}"))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }

    pub fn could_be(&self, other: &Self) -> bool {
        let named = |name: &Self| name.0.starts_with(SIGNED_IN);
        self == other || !named(self) || !named(other)
    }
}

const SIGNED_IN: &str = "login";
const BY_KEY: &str = "key";

pub use nessa_conversation::domain::Cloud;

/// A saved cloud connection: its account, and what new VMs are made from.
#[derive(Clone)]
pub enum CloudConnection {
    Boat(BoatConnection),
    Agent37(Agent37Connection),
}
impl CloudConnection {
    pub fn cloud(&self) -> Cloud {
        match self {
            Self::Boat(_) => Cloud::Boat,
            Self::Agent37(_) => Cloud::Agent37,
        }
    }
    pub fn account_name(&self) -> AccountName {
        match self {
            Self::Boat(connection) => match &connection.grant {
                Some(grant) => AccountName::signed_in(&grant.login),
                None => AccountName::by_key(&connection.account.token),
            },
            Self::Agent37(connection) => AccountName::by_key(&connection.account.key),
        }
    }

    pub fn new_box(&self, pinned: Option<&str>) -> MadeFrom {
        match self {
            Self::Boat(connection) => MadeFrom {
                template: pinned.unwrap_or(&connection.image).to_owned(),
                environment: connection.environment.clone(),
            },
            Self::Agent37(connection) => MadeFrom {
                template: connection.template.clone(),
                environment: connection.template.clone(),
            },
        }
    }
}

/// The saved Boat connection: the account, and the environment and image
/// chosen when it was connected.
#[derive(Clone)]
pub struct BoatConnection {
    pub account: BoatAccount,
    pub environment: String,
    pub image: String,
    /// Present when the account came from Sign in with Boat: what renews
    /// `account`'s token, which then lasts only until `expires_at_ms`.
    /// Absent for a pasted API token, which does not expire.
    pub grant: Option<BoatGrant>,
}

/// What Sign in with Boat left: the refresh token that renews the access
/// token, when that access token stops working, and whose account it is.
/// Boat rotates the refresh token on every renewal, so only the newest one
/// ever works.
#[derive(Clone)]
pub struct BoatGrant {
    pub refresh: Secret,
    /// Wall-clock milliseconds since the Unix epoch.
    pub expires_at_ms: u64,
    /// The Boat login the person signed in as, shown in Settings.
    pub login: String,
}
impl BoatGrant {
    pub fn new(refresh: String, expires_at_ms: u64, login: String) -> Result<Self, Failure> {
        if !token_shaped(&refresh)
            || login.is_empty()
            || login.len() > 256
            || login.chars().any(char::is_control)
        {
            return Err(Failure::InvalidInput);
        }
        Ok(Self {
            refresh: Secret::new(refresh.into_bytes()),
            expires_at_ms,
            login,
        })
    }
    /// Whether the access token is past, or within `margin_ms` of, its end.
    pub fn due(&self, now_ms: u64, margin_ms: u64) -> bool {
        now_ms.saturating_add(margin_ms) >= self.expires_at_ms
    }
}

/// A token Boat could have issued: 1 to 4096 characters, no whitespace.
fn token_shaped(token: &str) -> bool {
    !token.is_empty() && token.chars().count() <= 4096 && !token.chars().any(char::is_whitespace)
}
impl BoatConnection {
    pub fn new(token: String, environment: String, image: String) -> Result<Self, Failure> {
        let name = |value: &str| {
            !value.is_empty()
                && value.len() <= 128
                && value
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'))
        };
        if !token_shaped(&token) || !name(&environment) || !name(&image) {
            return Err(Failure::InvalidInput);
        }
        Ok(Self {
            account: BoatAccount {
                token: Secret::new(token.into_bytes()),
            },
            environment,
            image,
            grant: None,
        })
    }
    /// The same connection, renewed by `grant`: its token is an access
    /// token Sign in with Boat issued.
    pub fn with_grant(mut self, grant: BoatGrant) -> Self {
        self.grant = Some(grant);
        self
    }
}

/// Where a cloud serves one port of a VM at an address of its own, as a
/// client opens a WebSocket there: an `https` host (Boat's
/// `<subdomain>-<port>.on.boat.dev`), or, for a stand-in cloud on this
/// machine, a loopback port. It holds a host and nothing else, so it can
/// never carry a token or a path.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PublicOrigin(Origin);

/// Private, so an origin is only ever made by a checking constructor.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Origin {
    /// Served over TLS at this host (and port, when not 443).
    Secure(String),
    /// Served in the clear on this machine's loopback, at this port.
    Loopback(u16),
}
impl PublicOrigin {
    /// A TLS origin at `authority` (`host` or `host:port`).
    pub fn secure(authority: &str) -> Result<Self, Failure> {
        let plain = !authority.is_empty()
            && authority.len() <= 253 + 6
            && authority
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-' | b':'));
        if plain {
            Ok(Self(Origin::Secure(authority.to_owned())))
        } else {
            Err(Failure::InvalidInput)
        }
    }

    /// A stand-in cloud's origin on this machine's loopback, at `port`.
    pub fn loopback(port: u16) -> Result<Self, Failure> {
        if port == 0 {
            return Err(Failure::InvalidInput);
        }
        Ok(Self(Origin::Loopback(port)))
    }

    /// The WebSocket URL a client opens there.
    pub fn websocket_url(&self) -> String {
        match &self.0 {
            Origin::Secure(authority) => format!("wss://{authority}"),
            Origin::Loopback(port) => format!("ws://127.0.0.1:{port}"),
        }
    }
}
