use std::collections::BTreeMap;

use subtle::ConstantTimeEq;

use super::connector_row::ConnectorGrant;

pub const ATTEMPT_TTL_MS: u64 = 600_000;
pub const MAX_ATTEMPTS: usize = 256;

const ALPHABET: &[u8; 32] = b"abcdefghijklmnopqrstuvwxyz234567";

#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct AttemptNonce([u8; 16]);

impl AttemptNonce {
    pub fn new(bytes: [u8; 16]) -> Self {
        Self(bytes)
    }

    pub fn text(&self) -> String {
        base32(&self.0)
    }

    pub fn parse(text: &str) -> Option<Self> {
        let bytes = unbase32(text)?;
        let fixed: [u8; 16] = bytes.try_into().ok()?;
        (base32(&fixed) == text).then_some(Self(fixed))
    }
}

#[derive(Clone, Copy, Eq, PartialEq)]
pub struct Secret32([u8; 32]);

impl Secret32 {
    pub fn new(bytes: [u8; 32]) -> Self {
        Self(bytes)
    }

    pub fn text(&self) -> String {
        base32(&self.0)
    }

    pub fn parse(text: &str) -> Option<Self> {
        let bytes = unbase32(text)?;
        let fixed: [u8; 32] = bytes.try_into().ok()?;
        (base32(&fixed) == text).then_some(Self(fixed))
    }

    fn matches(&self, other: &Self) -> bool {
        bool::from(self.0.ct_eq(&other.0))
    }
}

impl std::fmt::Debug for Secret32 {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("Secret32(..)")
    }
}

#[derive(Clone, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct AttemptKey {
    pub organization: String,
    pub connector: String,
}

#[derive(Clone, Eq, PartialEq)]
pub struct AttemptPlan {
    pub consent_url: String,
    pub verifier: String,
    pub redirect_uri: String,
    pub grant: ConnectorGrant,
}

impl std::fmt::Debug for AttemptPlan {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("AttemptPlan")
            .field("grant", &self.grant)
            .finish_non_exhaustive()
    }
}

#[derive(Clone, Eq, PartialEq)]
pub enum Exchanged {
    Tokens {
        access_token: String,
        refresh_token: Option<String>,
        expires_at_ms: Option<u64>,
        account: Option<String>,
    },
    Failed,
}

impl std::fmt::Debug for Exchanged {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Tokens { account, .. } => formatter
                .debug_struct("Tokens")
                .field("account", account)
                .finish_non_exhaustive(),
            Self::Failed => formatter.write_str("Failed"),
        }
    }
}

#[derive(Clone, Debug)]
enum Stage {
    Open {
        start: Secret32,
    },
    Bound {
        binder: Secret32,
    },
    Delivered {
        binder: Option<Secret32>,
        result: Option<Exchanged>,
    },
    Shown {
        binder: Secret32,
        result: Exchanged,
        confirm: Secret32,
    },
}

#[derive(Clone, Debug)]
struct Attempt {
    key: AttemptKey,
    plan: AttemptPlan,
    deadline_ms: u64,
    stage: Stage,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CallbackRefusal {
    UnknownDeployment,
    NoSuchAttempt,
    Superseded,
    Expired,
    LeaderUnreachable,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Delivery {
    Exchange {
        verifier: String,
        redirect_uri: String,
        token_endpoint: String,
        client_id: String,
        resource: String,
    },
    Denied,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Arrival {
    Show {
        account: Option<String>,
        connector: String,
        confirm: Secret32,
    },
    Exchanging,
    Failed,
    Refused,
    NoSuchAttempt,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Confirmed {
    pub key: AttemptKey,
    pub grant: ConnectorGrant,
    pub access_token: String,
    pub refresh_token: Option<String>,
    pub expires_at_ms: Option<u64>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct AttemptsFull;

#[derive(Default)]
pub struct ConsentAttempts {
    attempts: BTreeMap<AttemptNonce, Attempt>,
}

impl ConsentAttempts {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn start(
        &mut self,
        key: AttemptKey,
        plan: AttemptPlan,
        nonce: AttemptNonce,
        start: Secret32,
        now_ms: u64,
    ) -> Result<u64, AttemptsFull> {
        self.expire(now_ms);
        self.attempts.retain(|_, attempt| attempt.key != key);
        if self.attempts.len() >= MAX_ATTEMPTS || self.attempts.contains_key(&nonce) {
            return Err(AttemptsFull);
        }
        let deadline_ms = now_ms.saturating_add(ATTEMPT_TTL_MS);
        self.attempts.insert(
            nonce,
            Attempt {
                key,
                plan,
                deadline_ms,
                stage: Stage::Open { start },
            },
        );
        Ok(deadline_ms)
    }

    pub fn open(
        &mut self,
        start: &Secret32,
        binder: Secret32,
        now_ms: u64,
    ) -> Option<(AttemptNonce, String)> {
        self.expire(now_ms);
        let (nonce, attempt) = self.attempts.iter_mut().find(
            |(_, attempt)| matches!(&attempt.stage, Stage::Open { start: held } if held.matches(start)),
        )?;
        attempt.stage = Stage::Bound { binder };
        Some((*nonce, attempt.plan.consent_url.clone()))
    }

    pub fn deliver(
        &mut self,
        nonce: &AttemptNonce,
        denied: bool,
        now_ms: u64,
    ) -> Result<Delivery, CallbackRefusal> {
        let attempt = self.live(nonce, now_ms)?;
        let binder = match &attempt.stage {
            Stage::Open { .. } => None,
            Stage::Bound { binder } => Some(*binder),
            Stage::Delivered { .. } | Stage::Shown { .. } => {
                return Err(CallbackRefusal::NoSuchAttempt)
            }
        };
        attempt.stage = Stage::Delivered {
            binder,
            result: denied.then_some(Exchanged::Failed),
        };
        if denied {
            return Ok(Delivery::Denied);
        }
        let plan = &attempt.plan;
        Ok(Delivery::Exchange {
            verifier: plan.verifier.clone(),
            redirect_uri: plan.redirect_uri.clone(),
            token_endpoint: plan.grant.token_endpoint.clone(),
            client_id: plan.grant.client_id.clone(),
            resource: plan.grant.resource.clone(),
        })
    }

    pub fn exchanged(&mut self, nonce: &AttemptNonce, exchanged: Exchanged) {
        if let Some(Attempt {
            stage: Stage::Delivered { result, .. },
            ..
        }) = self.attempts.get_mut(nonce)
        {
            if result.is_none() {
                *result = Some(exchanged);
            }
        }
    }

    pub fn arrive(
        &mut self,
        nonce: &AttemptNonce,
        binder: Option<&Secret32>,
        confirm: Secret32,
        now_ms: u64,
    ) -> Arrival {
        let Ok(attempt) = self.live(nonce, now_ms) else {
            return Arrival::NoSuchAttempt;
        };
        let connector = attempt.key.connector.clone();
        let same = |held: &Secret32| binder.is_some_and(|binder| held.matches(binder));
        match &attempt.stage {
            Stage::Open { .. } | Stage::Bound { .. } => Arrival::NoSuchAttempt,
            Stage::Shown {
                binder: held,
                result,
                confirm,
            } => match (same(held), result) {
                (true, Exchanged::Tokens { account, .. }) => Arrival::Show {
                    account: account.clone(),
                    connector,
                    confirm: *confirm,
                },
                _ => Arrival::NoSuchAttempt,
            },
            Stage::Delivered {
                binder: Some(held),
                result,
            } if same(held) => match result.clone() {
                None => Arrival::Exchanging,
                Some(Exchanged::Failed) => {
                    self.attempts.remove(nonce);
                    Arrival::Failed
                }
                Some(result) => {
                    let account = match &result {
                        Exchanged::Tokens { account, .. } => account.clone(),
                        Exchanged::Failed => None,
                    };
                    let held = *held;
                    attempt.stage = Stage::Shown {
                        binder: held,
                        result,
                        confirm,
                    };
                    Arrival::Show {
                        account,
                        connector,
                        confirm,
                    }
                }
            },
            Stage::Delivered { .. } => {
                self.attempts.remove(nonce);
                Arrival::Refused
            }
        }
    }

    pub fn confirm(
        &mut self,
        nonce: &AttemptNonce,
        binder: &Secret32,
        confirm: &Secret32,
        now_ms: u64,
    ) -> Option<Confirmed> {
        let attempt = self.live(nonce, now_ms).ok()?;
        let Stage::Shown {
            binder: held,
            result:
                Exchanged::Tokens {
                    access_token,
                    refresh_token,
                    expires_at_ms,
                    account,
                },
            confirm: expected,
        } = &attempt.stage
        else {
            return None;
        };
        if !held.matches(binder) || !expected.matches(confirm) {
            return None;
        }
        let confirmed = Confirmed {
            key: attempt.key.clone(),
            grant: ConnectorGrant {
                account: account.clone(),
                ..attempt.plan.grant.clone()
            },
            access_token: access_token.clone(),
            refresh_token: refresh_token.clone(),
            expires_at_ms: *expires_at_ms,
        };
        self.attempts.remove(nonce);
        Some(confirmed)
    }

    pub fn cancel(&mut self, nonce: &AttemptNonce, binder: &Secret32) -> bool {
        let owned = matches!(
            self.attempts.get(nonce).map(|attempt| &attempt.stage),
            Some(Stage::Shown { binder: held, .. }) if held.matches(binder)
        );
        if owned {
            self.attempts.remove(nonce);
        }
        owned
    }

    pub fn pending(&mut self, key: &AttemptKey, now_ms: u64) -> bool {
        self.expire(now_ms);
        self.attempts.values().any(|attempt| &attempt.key == key)
    }

    pub fn forget(&mut self, key: &AttemptKey) {
        self.attempts.retain(|_, attempt| &attempt.key != key);
    }

    fn live(&mut self, nonce: &AttemptNonce, now_ms: u64) -> Result<&mut Attempt, CallbackRefusal> {
        let expired = self
            .attempts
            .get(nonce)
            .ok_or(CallbackRefusal::NoSuchAttempt)?
            .deadline_ms
            <= now_ms;
        if expired {
            self.attempts.remove(nonce);
            return Err(CallbackRefusal::Expired);
        }
        self.attempts
            .get_mut(nonce)
            .ok_or(CallbackRefusal::NoSuchAttempt)
    }

    fn expire(&mut self, now_ms: u64) {
        self.attempts
            .retain(|_, attempt| attempt.deadline_ms > now_ms);
    }
}

fn base32(bytes: &[u8]) -> String {
    let mut text = String::with_capacity(bytes.len() * 8 / 5 + 1);
    let mut buffer: u32 = 0;
    let mut bits = 0;
    for byte in bytes {
        buffer = (buffer << 8) | u32::from(*byte);
        bits += 8;
        while bits >= 5 {
            bits -= 5;
            text.push(char::from(ALPHABET[((buffer >> bits) & 31) as usize]));
        }
    }
    if bits > 0 {
        text.push(char::from(ALPHABET[((buffer << (5 - bits)) & 31) as usize]));
    }
    text
}

fn unbase32(text: &str) -> Option<Vec<u8>> {
    let mut bytes = Vec::with_capacity(text.len() * 5 / 8);
    let mut buffer: u32 = 0;
    let mut bits = 0;
    for letter in text.bytes() {
        let value = ALPHABET.iter().position(|candidate| *candidate == letter)? as u32;
        buffer = (buffer << 5) | value;
        bits += 5;
        if bits >= 8 {
            bits -= 8;
            bytes.push(((buffer >> bits) & 0xff) as u8);
        }
    }
    Some(bytes)
}
