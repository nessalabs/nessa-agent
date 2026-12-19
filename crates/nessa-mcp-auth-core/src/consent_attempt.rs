use std::collections::BTreeMap;

use crate::connector_row::ConnectorGrant;

pub const ATTEMPT_TTL_MS: u64 = 600_000;
pub const MAX_ATTEMPTS: usize = 1024;
pub const MAX_ATTEMPTS_PER_ORGANIZATION: usize = 32;

const ALPHABET: &[u8; 32] = b"abcdefghijklmnopqrstuvwxyz234567";

/// Constant-time comparison over 32-byte secrets without external crates.
fn constant_time_eq_32(left: &[u8; 32], right: &[u8; 32]) -> bool {
    let mut diff = 0u8;
    let mut index = 0;
    while index < 32 {
        diff |= left[index] ^ right[index];
        index += 1;
    }
    core::hint::black_box(diff) == 0
}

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
        constant_time_eq_32(&self.0, &other.0)
    }
}

impl std::fmt::Debug for Secret32 {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("Secret32(..)")
    }
}

/// Pure single-attempt lifecycle stage parameterized over secret and exchange
/// payload types so Kani can verify single-use and browser-binding transitions
/// on small copy types.
#[derive(Clone, Debug, Eq, PartialEq)]
#[cfg_attr(kani, derive(kani::Arbitrary))]
pub(crate) enum StageCore<Secret, Result> {
    Open {
        start: Secret,
    },
    Bound {
        binder: Secret,
    },
    Delivered {
        binder: Secret,
        result: Option<Result>,
    },
    Shown {
        binder: Secret,
        result: Result,
        confirm: Secret,
    },
}

pub(crate) fn compute_attempt_deadline_ms(now_ms: u64) -> u64 {
    now_ms.saturating_add(ATTEMPT_TTL_MS)
}

pub(crate) fn attempt_expired(deadline_ms: u64, now_ms: u64) -> bool {
    deadline_ms <= now_ms
}

pub(crate) fn retirement_live(retired_at_ms: u64, now_ms: u64) -> bool {
    retired_at_ms.saturating_add(ATTEMPT_TTL_MS) > now_ms
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) enum DeliverTransition<Secret, Result> {
    Accepted {
        next: StageCore<Secret, Result>,
        denied: bool,
    },
    Discard {
        cause: &'static str,
        refusal: CallbackRefusal,
    },
    Refused(CallbackRefusal),
}

pub(crate) fn transition_deliver<Secret: Copy, Result>(
    stage: &StageCore<Secret, Result>,
    arriving: Option<&Secret>,
    denied: bool,
    denied_result: impl FnOnce() -> Result,
    matches_secret: impl Fn(&Secret, &Secret) -> bool,
) -> DeliverTransition<Secret, Result> {
    match stage {
        StageCore::Open { .. } => DeliverTransition::Discard {
            cause: "unopened",
            refusal: CallbackRefusal::NoSuchAttempt,
        },
        StageCore::Bound { binder }
            if arriving.is_some_and(|candidate| matches_secret(binder, candidate)) =>
        {
            DeliverTransition::Accepted {
                next: StageCore::Delivered {
                    binder: *binder,
                    result: denied.then(denied_result),
                },
                denied,
            }
        }
        StageCore::Bound { .. } => DeliverTransition::Discard {
            cause: "other_browser",
            refusal: CallbackRefusal::OtherBrowser,
        },
        StageCore::Delivered { .. } | StageCore::Shown { .. } => {
            DeliverTransition::Refused(CallbackRefusal::NoSuchAttempt)
        }
    }
}

#[derive(Clone, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct AttemptKey {
    pub organization: String,
    pub connector: String,
}

#[derive(Clone, Eq, PartialEq)]
pub struct AttemptPlan {
    pub connector_name: String,
    pub started_by: String,
    pub request: String,
    pub consent_url: String,
    pub verifier: String,
    pub redirect_uri: String,
    pub grant: ConnectorGrant,
}

impl std::fmt::Debug for AttemptPlan {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("AttemptPlan")
            .field("connector_name", &self.connector_name)
            .field("started_by", &self.started_by)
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

type Stage = StageCore<Secret32, Exchanged>;

#[derive(Clone, Debug)]
struct Attempt {
    key: AttemptKey,
    plan: AttemptPlan,
    start: Secret32,
    deadline_ms: u64,
    stage: Stage,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[cfg_attr(kani, derive(kani::Arbitrary))]
pub enum CallbackRefusal {
    UnknownDeployment,
    NoSuchAttempt,
    Superseded,
    Expired,
    LeaderUnreachable,
    OtherBrowser,
}

#[derive(Clone, Eq, PartialEq)]
pub struct ExchangePlan {
    pub key: AttemptKey,
    pub deadline_ms: u64,
    pub verifier: String,
    pub redirect_uri: String,
    pub grant: ConnectorGrant,
}

#[derive(Clone, Eq, PartialEq)]
pub enum Delivery {
    Exchange(Box<ExchangePlan>),
    Denied,
}

impl std::fmt::Debug for Delivery {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Exchange(plan) => formatter
                .debug_struct("Exchange")
                .field("key", &plan.key)
                .field("grant", &plan.grant)
                .finish_non_exhaustive(),
            Self::Denied => formatter.write_str("Denied"),
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Starting {
    pub nonce: AttemptNonce,
    pub connector_name: String,
    pub resource: String,
    pub consent_url: String,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Arrival {
    Show {
        account: String,
        issuer: String,
        connector: String,
        resource: String,
        confirm: Secret32,
    },
    Exchanging,
    Failed,
    Refused,
    NoSuchAttempt,
    Unnamed,
    Unavailable,
}

#[derive(Clone, Eq, PartialEq)]
pub struct Confirmed {
    pub key: AttemptKey,
    pub started_by: String,
    pub grant: ConnectorGrant,
    pub access_token: String,
    pub refresh_token: Option<String>,
    pub expires_at_ms: Option<u64>,
}

impl std::fmt::Debug for Confirmed {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("Confirmed")
            .field("key", &self.key)
            .field("started_by", &self.started_by)
            .field("grant", &self.grant)
            .finish_non_exhaustive()
    }
}

#[derive(Clone, Eq, PartialEq)]
pub struct Dropped {
    pub key: AttemptKey,
    pub started_by: String,
    pub cause: &'static str,
    pub grant: ConnectorGrant,
    pub access_token: Option<String>,
    pub refresh_token: Option<String>,
}

impl std::fmt::Debug for Dropped {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("Dropped")
            .field("key", &self.key)
            .field("started_by", &self.started_by)
            .field("cause", &self.cause)
            .field("grant", &self.grant)
            .finish_non_exhaustive()
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[cfg_attr(kani, derive(kani::Arbitrary))]
pub enum StartRefused {
    Full,
    Retired,
}

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
#[cfg_attr(kani, derive(kani::Arbitrary))]
pub struct RetireTicket(u64);

#[derive(Default)]
pub struct ConsentAttempts {
    attempts: BTreeMap<AttemptNonce, Attempt>,
    retired: u64,
    retirements: BTreeMap<AttemptKey, Retirement>,
    dropped: Vec<Dropped>,
}

#[derive(Clone, Copy, Debug)]
struct Retirement {
    serial: u64,
    at_ms: u64,
}

impl ConsentAttempts {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn ticket(&self) -> RetireTicket {
        RetireTicket(self.retired)
    }

    pub fn retired(&self, key: &AttemptKey, ticket: RetireTicket) -> bool {
        self.retirements
            .get(key)
            .is_some_and(|retirement| retirement.serial > ticket.0)
    }

    pub fn start(
        &mut self,
        key: AttemptKey,
        plan: AttemptPlan,
        nonce: AttemptNonce,
        start: Secret32,
        ticket: RetireTicket,
        now_ms: u64,
    ) -> Result<u64, StartRefused> {
        self.admits(&key, ticket, now_ms)?;
        if self.attempts.contains_key(&nonce) {
            return Err(StartRefused::Full);
        }
        self.remove_where("superseded", |attempt| attempt.key == key);
        let deadline_ms = compute_attempt_deadline_ms(now_ms);
        self.attempts.insert(
            nonce,
            Attempt {
                key,
                plan,
                start,
                deadline_ms,
                stage: Stage::Open { start },
            },
        );
        Ok(deadline_ms)
    }

    pub fn admits(
        &mut self,
        key: &AttemptKey,
        ticket: RetireTicket,
        now_ms: u64,
    ) -> Result<(), StartRefused> {
        self.expire(now_ms);
        if self.retired(key, ticket) {
            return Err(StartRefused::Retired);
        }
        let others = self.attempts.values().filter(|attempt| &attempt.key != key);
        let (total, in_organization) = others.fold((0, 0), |(total, mine), attempt| {
            let same = attempt.key.organization == key.organization;
            (total + 1, mine + usize::from(same))
        });
        if total >= MAX_ATTEMPTS || in_organization >= MAX_ATTEMPTS_PER_ORGANIZATION {
            return Err(StartRefused::Full);
        }
        Ok(())
    }

    pub fn starting(&mut self, start: &Secret32, now_ms: u64) -> Option<Starting> {
        self.expire(now_ms);
        let (nonce, attempt) = self.waiting(start)?;
        Some(Starting {
            nonce,
            connector_name: attempt.plan.connector_name.clone(),
            resource: attempt.plan.grant.resource.clone(),
            consent_url: attempt.plan.consent_url.clone(),
        })
    }

    pub fn open(
        &mut self,
        start: &Secret32,
        binder: Secret32,
        now_ms: u64,
    ) -> Option<(AttemptNonce, String)> {
        self.expire(now_ms);
        let (nonce, _) = self.waiting(start)?;
        let attempt = self.attempts.get_mut(&nonce)?;
        attempt.stage = Stage::Bound { binder };
        Some((nonce, attempt.plan.consent_url.clone()))
    }

    fn waiting(&self, start: &Secret32) -> Option<(AttemptNonce, &Attempt)> {
        self.attempts
            .iter()
            .find(|(_, attempt)| {
                matches!(&attempt.stage, Stage::Open { start: held } if held.matches(start))
            })
            .map(|(nonce, attempt)| (*nonce, attempt))
    }

    pub fn key_of(&self, nonce: &AttemptNonce) -> Option<AttemptKey> {
        self.attempts.get(nonce).map(|attempt| attempt.key.clone())
    }

    pub fn take_dropped(&mut self) -> Vec<Dropped> {
        std::mem::take(&mut self.dropped)
    }

    pub fn deliver(
        &mut self,
        nonce: &AttemptNonce,
        arriving: Option<&Secret32>,
        denied: bool,
        now_ms: u64,
    ) -> Result<Delivery, CallbackRefusal> {
        let attempt = self.live(nonce, now_ms)?;
        match transition_deliver(
            &attempt.stage,
            arriving,
            denied,
            || Exchanged::Failed,
            Secret32::matches,
        ) {
            DeliverTransition::Discard { cause, refusal } => {
                self.discard(nonce, cause);
                Err(refusal)
            }
            DeliverTransition::Refused(refusal) => Err(refusal),
            DeliverTransition::Accepted { next, denied } => {
                attempt.stage = next;
                if denied {
                    return Ok(Delivery::Denied);
                }
                let plan = &attempt.plan;
                Ok(Delivery::Exchange(Box::new(ExchangePlan {
                    key: attempt.key.clone(),
                    deadline_ms: attempt.deadline_ms,
                    verifier: plan.verifier.clone(),
                    redirect_uri: plan.redirect_uri.clone(),
                    grant: plan.grant.clone(),
                })))
            }
        }
    }

    pub fn exchanged(
        &mut self,
        nonce: &AttemptNonce,
        key: AttemptKey,
        grant: ConnectorGrant,
        exchanged: Exchanged,
    ) {
        if let Some(Attempt {
            stage: Stage::Delivered { result, .. },
            ..
        }) = self.attempts.get_mut(nonce)
        {
            if result.is_none() {
                *result = Some(exchanged);
                return;
            }
        }
        if let Exchanged::Tokens {
            access_token,
            refresh_token,
            ..
        } = exchanged
        {
            self.dropped.push(Dropped {
                key,
                started_by: "system".to_owned(),
                cause: "ended",
                grant,
                access_token: Some(access_token),
                refresh_token,
            });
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
        let connector = attempt.plan.connector_name.clone();
        let resource = attempt.plan.grant.resource.clone();
        let issuer = attempt.plan.grant.issuer.clone();
        let same = |held: &Secret32| binder.is_some_and(|binder| held.matches(binder));
        if matches!(&attempt.stage, Stage::Shown { binder: held, .. } if !same(held)) {
            self.discard(nonce, "other_browser");
            return Arrival::Refused;
        }
        match &attempt.stage {
            Stage::Open { .. } | Stage::Bound { .. } => Arrival::NoSuchAttempt,
            Stage::Shown {
                binder: held,
                result,
                confirm,
            } => match (same(held), result) {
                (
                    true,
                    Exchanged::Tokens {
                        account: Some(account),
                        ..
                    },
                ) => Arrival::Show {
                    account: account.clone(),
                    issuer,
                    connector,
                    resource,
                    confirm: *confirm,
                },
                _ => Arrival::NoSuchAttempt,
            },
            Stage::Delivered {
                binder: held,
                result,
            } if same(held) => match result.clone() {
                None => Arrival::Exchanging,
                Some(Exchanged::Failed) => {
                    self.attempts.remove(nonce);
                    Arrival::Failed
                }
                Some(result) => {
                    let account = match &result {
                        Exchanged::Tokens {
                            account: Some(account),
                            ..
                        } => account.clone(),
                        _ => {
                            self.discard(nonce, "unnamed");
                            return Arrival::Unnamed;
                        }
                    };
                    let held = *held;
                    attempt.stage = Stage::Shown {
                        binder: held,
                        result,
                        confirm,
                    };
                    Arrival::Show {
                        account,
                        issuer,
                        connector,
                        resource,
                        confirm,
                    }
                }
            },
            Stage::Delivered { .. } => {
                self.discard(nonce, "other_browser");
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
            started_by: attempt.plan.started_by.clone(),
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
            self.discard(nonce, "cancelled");
        }
        owned
    }

    pub fn pending(&mut self, key: &AttemptKey, now_ms: u64) -> bool {
        self.expire(now_ms);
        self.attempts.values().any(|attempt| &attempt.key == key)
    }

    pub fn replay(
        &mut self,
        key: &AttemptKey,
        request: &str,
        now_ms: u64,
    ) -> Option<(AttemptNonce, Secret32, u64)> {
        self.expire(now_ms);
        self.attempts
            .iter()
            .find(|(_, attempt)| &attempt.key == key && attempt.plan.request == request)
            .map(|(nonce, attempt)| (*nonce, attempt.start, attempt.deadline_ms))
    }

    pub fn forget(&mut self, key: &AttemptKey, now_ms: u64, removed: bool) {
        self.remove_where("retired", |attempt| &attempt.key == key);
        if !removed {
            return;
        }
        self.retired = self.retired.saturating_add(1);
        self.retirements.insert(
            key.clone(),
            Retirement {
                serial: self.retired,
                at_ms: now_ms,
            },
        );
    }

    fn live(&mut self, nonce: &AttemptNonce, now_ms: u64) -> Result<&mut Attempt, CallbackRefusal> {
        let expired = attempt_expired(
            self.attempts
                .get(nonce)
                .ok_or(CallbackRefusal::NoSuchAttempt)?
                .deadline_ms,
            now_ms,
        );
        if expired {
            self.discard(nonce, "expired");
            return Err(CallbackRefusal::Expired);
        }
        self.attempts
            .get_mut(nonce)
            .ok_or(CallbackRefusal::NoSuchAttempt)
    }

    fn expire(&mut self, now_ms: u64) {
        self.remove_where("expired", |attempt| {
            attempt_expired(attempt.deadline_ms, now_ms)
        });
        self.retirements
            .retain(|_, retirement| retirement_live(retirement.at_ms, now_ms));
    }

    fn remove_where(&mut self, cause: &'static str, ended: impl Fn(&Attempt) -> bool) {
        let nonces: Vec<AttemptNonce> = self
            .attempts
            .iter()
            .filter(|(_, attempt)| ended(attempt))
            .map(|(nonce, _)| *nonce)
            .collect();
        for nonce in nonces {
            self.discard(&nonce, cause);
        }
    }

    fn discard(&mut self, nonce: &AttemptNonce, cause: &'static str) {
        let Some(attempt) = self.attempts.remove(nonce) else {
            return;
        };
        let result = match attempt.stage {
            Stage::Delivered {
                result: Some(result),
                ..
            }
            | Stage::Shown { result, .. } => result,
            _ => return,
        };
        if let Exchanged::Tokens {
            access_token,
            refresh_token,
            ..
        } = result
        {
            self.dropped.push(Dropped {
                key: attempt.key,
                started_by: attempt.plan.started_by,
                cause,
                grant: attempt.plan.grant,
                access_token: Some(access_token),
                refresh_token,
            });
        }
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
