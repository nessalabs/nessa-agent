//! Account introductions: a phone signed in to the gateway's Nessa Cloud
//! account asks to pair, and the gateway's single owner is shown the request.
//!
//! The account check (issuer token, phone signature, same user) is the
//! introduction verifier's, outside Auth. This use case owns what happens to
//! a verified introduction: the owner it is made for, the record, and the
//! caps that keep introductions from crowding out code pairing.
use super::{PairingStore, PairingStoreError};
use crate::{
    application::ports::{Clock, PortFuture},
    domain::{
        pairing::{
            AccountIntroduction, AttemptId, ConsentClass, ConsentIntent, ConsentIntentId,
            DeviceKey, IntroductionRefusal, InvitationId, PairingError, PairingPhase,
            PairingPolicy, PairingRecord, TerminalCause,
        },
        AudienceId, MembershipId, PrincipalId, Resource,
    },
};

/// Most introduced enrollments waiting for the owner at once. `pairing.waiting`
/// carries all of them, so its list is always whole.
pub const MAX_OPEN_INTRODUCTIONS: usize = 4;

/// How long after the owner declines a phone the same phone is refused.
pub const DECLINE_COOL_DOWN_MS: u64 = 600_000;

/// An introduction the verifier accepted: the phone is of this gateway's
/// account, by a token the issuer signed or by the account's device list, and
/// the phone's key signed this gateway's native key and the connection's
/// device key.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct VerifiedIntroduction {
    phone_key: [u8; 32],
    device_name: String,
    platform: String,
    attempt: AttemptId,
    digest: [u8; 32],
}
impl VerifiedIntroduction {
    /// Facts the introduction verifier checked. `digest` is SHA-256 of the
    /// phone token the introduction was signed over, or of the statement a
    /// listed phone signed.
    pub fn new(
        phone_key: [u8; 32],
        device_name: String,
        platform: String,
        attempt: AttemptId,
        digest: [u8; 32],
    ) -> Self {
        Self {
            phone_key,
            device_name,
            platform,
            attempt,
            digest,
        }
    }
    /// The phone's Nessa Cloud key.
    pub fn phone_key(&self) -> &[u8; 32] {
        &self.phone_key
    }
    /// The name the phone gave for itself.
    pub fn device_name(&self) -> &str {
        &self.device_name
    }
    /// The phone's platform.
    pub fn platform(&self) -> &str {
        &self.platform
    }
    /// The attempt the phone chose; the claimed record's one attempt.
    pub fn attempt(&self) -> AttemptId {
        self.attempt
    }
    /// SHA-256 of the phone token or of the signed statement.
    pub fn digest(&self) -> &[u8; 32] {
        &self.digest
    }
    /// The introduction as the record keeps it.
    pub fn account_introduction(&self) -> AccountIntroduction {
        AccountIntroduction::new(
            self.device_name.clone(),
            self.platform.clone(),
            self.phone_key,
            self.digest,
        )
    }
}

/// Who an introduced enrollment is made for: the one person this gateway
/// serves, as the owner's desktop acts for them.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct IntroductionOwner {
    principal: PrincipalId,
    membership: MembershipId,
}
impl IntroductionOwner {
    /// The principal and membership the store found for the single owner.
    pub fn new(principal: PrincipalId, membership: MembershipId) -> Self {
        Self {
            principal,
            membership,
        }
    }
    /// The principal that approves and owns the enrollment.
    pub fn principal(&self) -> &PrincipalId {
        &self.principal
    }
    /// That principal's membership in the gateway's organization.
    pub fn membership(&self) -> &MembershipId {
        &self.membership
    }
}

/// The record an introduction committed, or the one it already had.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Introduced {
    /// A new claimed record was committed for this introduction.
    Created(PairingRecord),
    /// The same phone already introduced the same device key; nothing changed.
    Existing(PairingRecord),
}
impl Introduced {
    /// The record as it stands.
    pub fn record(&self) -> &PairingRecord {
        match self {
            Self::Created(record) | Self::Existing(record) => record,
        }
    }
}

/// Why an introduction was not committed.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum IntroductionFailure {
    /// A rule refused it, with the cause the phone is told.
    Refused(IntroductionRefusal),
    /// The enrollment store failed or refused for a reason of its own.
    Store(PairingStoreError),
    /// The introduction's evidence could not be recorded, so nothing was
    /// committed.
    Unaudited,
}
impl IntroductionFailure {
    /// The cause the phone is told. A store failure says only that the
    /// gateway cannot decide now.
    pub fn refusal(self) -> IntroductionRefusal {
        match self {
            Self::Refused(refusal) => refusal,
            Self::Store(_) | Self::Unaudited => IntroductionRefusal::Unavailable,
        }
    }
}

/// Durable evidence that an introduction is about to be committed. The store
/// asks it after every check and before the record is written, then checks
/// again; an error, or a registry that changed meanwhile, commits nothing.
pub trait IntroductionEvidence: Send + Sync {
    /// Record that `record` is the introduced enrollment about to be committed.
    fn introduced<'a>(&'a self, record: &'a PairingRecord) -> PortFuture<'a, (), ()>;
}

/// Introduced enrollments share the credential registry's transaction.
pub trait IntroductionStore: Send + Sync {
    /// The single owner of this gateway. A gateway serving more than one
    /// person refuses with `Unavailable`.
    fn introduction_owner(&self) -> Result<IntroductionOwner, IntroductionFailure>;
    /// Ask [`admit_introduction`] under the registry's mutation lock, record
    /// `evidence` for the new record, then commit `initial` with its
    /// `Introduce` event by `device` under the lock again if the same record
    /// is still admitted, or return the record the same phone and key already
    /// have.
    fn introduce<'a>(
        &'a self,
        initial: &'a PairingRecord,
        device: DeviceKey,
        verified: &'a VerifiedIntroduction,
        evidence: &'a dyn IntroductionEvidence,
        clock: &'a dyn Clock,
    ) -> PortFuture<'a, Introduced, IntroductionFailure>;
}

/// Whether a verified introduction for `phone_key` and `device` may make a
/// new record, given every stored record: `Ok(Some(record))` when the same
/// phone already introduced the same key (it is returned as it stands),
/// `Ok(None)` when a new record may be made. Open means claimed and not yet
/// Active or ended.
pub fn admit_introduction(
    records: &[PairingRecord],
    phone_key: &[u8; 32],
    device: DeviceKey,
    now_ms: u64,
) -> Result<Option<PairingRecord>, IntroductionRefusal> {
    let introduced = || {
        records.iter().filter_map(|record| {
            record
                .introduction()
                .map(|introduction| (record, introduction))
        })
    };
    let same_phone = |introduction: &AccountIntroduction| introduction.phone_key() == phone_key;
    let open = |record: &PairingRecord| {
        matches!(
            record.phase(),
            PairingPhase::Available
                | PairingPhase::Claimed
                | PairingPhase::Approved
                | PairingPhase::Staging
        )
    };
    if let Some((record, _)) = introduced().find(|(record, introduction)| {
        same_phone(introduction)
            && record.phase() != PairingPhase::Terminal
            && record.claim_binding().map(|(_, key)| key) == Some(device)
    }) {
        return Ok(Some(record.clone()));
    }
    let declined = introduced().any(|(record, introduction)| {
        same_phone(introduction)
            && record
                .terminal()
                .is_some_and(|(cause, _)| cause == TerminalCause::Denied)
            && record
                .ended_at_ms()
                .is_some_and(|ended| now_ms.saturating_sub(ended) < DECLINE_COOL_DOWN_MS)
    });
    if declined {
        return Err(IntroductionRefusal::RecentlyDeclined);
    }
    if introduced().any(|(record, introduction)| same_phone(introduction) && open(record)) {
        return Err(IntroductionRefusal::Busy);
    }
    if introduced().filter(|(record, _)| open(record)).count() >= MAX_OPEN_INTRODUCTIONS {
        return Err(IntroductionRefusal::Busy);
    }
    Ok(None)
}

/// Make the introduced record for a verified introduction.
pub struct AccountIntroductions<'a> {
    /// The registry's introduction port.
    pub introductions: &'a dyn IntroductionStore,
    /// The registry's enrollment port, asked to settle expiry first.
    pub enrollments: &'a dyn PairingStore,
    /// Where a new record's evidence is written before it is committed.
    pub evidence: &'a dyn IntroductionEvidence,
    /// The gateway resource every invitation is for, from composition.
    pub gateway: &'a Resource,
    /// Injected absolute clock.
    pub clock: &'a dyn Clock,
}
impl AccountIntroductions<'_> {
    /// Commit a Claimed record for `verified` under the key `transport_key`
    /// the connection proved, owned by the gateway's single owner, or return
    /// the record the same phone and key already have. Past-due introduced
    /// records are expired first, so a lapsed one neither answers nor counts.
    pub async fn introduce(
        &self,
        transport_key: DeviceKey,
        verified: &VerifiedIntroduction,
        invitation: InvitationId,
        consent: ConsentIntentId,
    ) -> Result<Introduced, IntroductionFailure> {
        for record in self
            .enrollments
            .pending_pairings()
            .map_err(IntroductionFailure::Store)?
        {
            if record.account_introduced() && record.intent().resource() == self.gateway {
                self.enrollments
                    .expire_pairing_if_due(record.id(), self.clock)
                    .map_err(IntroductionFailure::Store)?;
            }
        }
        let owner = self.introductions.introduction_owner()?;
        let domain =
            |error: PairingError| IntroductionFailure::Store(PairingStoreError::Domain(error));
        let audience = AudienceId::new(self.gateway.id().as_str())
            .map_err(|_| domain(PairingError::Invalid))?;
        let intent = ConsentIntent::new(
            consent,
            1,
            audience,
            owner.principal().clone(),
            owner.membership().clone(),
            self.gateway.clone(),
            ConsentClass::OwnerPhoneReadWrite,
        )
        .map_err(domain)?;
        let record = PairingRecord::new_account_introduced(
            invitation,
            intent,
            self.clock.unix_milliseconds(),
            PairingPolicy::introduced(),
        )
        .map_err(domain)?;
        self.introductions
            .introduce(&record, transport_key, verified, self.evidence, self.clock)
            .await
    }
}
