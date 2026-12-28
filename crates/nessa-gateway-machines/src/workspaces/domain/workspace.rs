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

#[derive(Clone)]
pub struct BoatConnection {
    pub account: BoatAccount,
    pub environment: String,
    pub image: String,
    pub grant: Option<BoatGrant>,
}

#[derive(Clone)]
pub struct BoatGrant {
    pub refresh: Secret,
    pub expires_at_ms: u64,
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
    pub fn due(&self, now_ms: u64, margin_ms: u64) -> bool {
        now_ms.saturating_add(margin_ms) >= self.expires_at_ms
    }
}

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
    pub fn with_grant(mut self, grant: BoatGrant) -> Self {
        self.grant = Some(grant);
        self
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PublicOrigin(Origin);

#[derive(Clone, Debug, PartialEq, Eq)]
enum Origin {
    Secure(String),
    Loopback(u16),
}
impl PublicOrigin {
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

    pub fn loopback(port: u16) -> Result<Self, Failure> {
        if port == 0 {
            return Err(Failure::InvalidInput);
        }
        Ok(Self(Origin::Loopback(port)))
    }

    pub fn websocket_url(&self) -> String {
        match &self.0 {
            Origin::Secure(authority) => format!("wss://{authority}"),
            Origin::Loopback(port) => format!("ws://127.0.0.1:{port}"),
        }
    }
}
