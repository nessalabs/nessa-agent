//! Account introduction: verifier, then Auth's `AccountIntroductions`, then audit.
use nessa_auth::{
    application::{
        pairing::{
            AccountIntroductions, Introduced, IntroductionFailure, IntroductionStore, PairingStore,
            VerifiedIntroduction,
        },
        ports::{Clock, PortFuture},
    },
    domain::{
        pairing::{ConsentIntentId, DeviceKey, IntroductionRefusal, InvitationId},
        Resource,
    },
};
use nessa_protocol::pairing::wire::AccountIntroduction;

/// Checks an untrusted introduction against the gateway's account. Every
/// refusal says nothing about whether, or to whom, the gateway is signed in.
pub trait IntroductionVerifier: Send + Sync {
    /// Verify `wire` for the gateway key `gateway_key` and the key
    /// `device_key` the connection proved, at `now_ms`.
    fn verify<'a>(
        &'a self,
        wire: &'a AccountIntroduction,
        gateway_key: [u8; 32],
        device_key: DeviceKey,
        now_ms: u64,
    ) -> PortFuture<'a, VerifiedIntroduction, IntroductionRefusal>;
}

/// How an introduction ended, for the audit.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum IntroductionAuditOutcome {
    /// A new Claimed record was committed.
    Introduced {
        /// The committed record.
        invitation: InvitationId,
        /// The phone's account key.
        phone_key: [u8; 32],
    },
    /// The introduction was refused and nothing was committed.
    Refused(IntroductionRefusal),
}

/// One audited introduction.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct IntroductionAuditRecord {
    /// The key the connection proved.
    pub device: DeviceKey,
    /// What happened.
    pub outcome: IntroductionAuditOutcome,
}

/// The audit could not be written.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct IntroductionAuditUnavailable;

/// Durable audit of introductions.
pub trait IntroductionAudit: Send + Sync {
    /// Write `record`.
    fn record<'a>(
        &'a self,
        record: &'a IntroductionAuditRecord,
    ) -> PortFuture<'a, (), IntroductionAuditUnavailable>;
}

/// The phone's answer: a record, or a refusal it may show.
pub type IntroductionAnswer = Result<Introduced, IntroductionRefusal>;

/// One introduction from verification to audit.
pub struct IntroducePhone<'a> {
    /// The account check.
    pub verifier: &'a dyn IntroductionVerifier,
    /// The audit sink.
    pub audit: &'a dyn IntroductionAudit,
    /// Auth's introduction port.
    pub introductions: &'a dyn IntroductionStore,
    /// Auth's enrollment port.
    pub enrollments: &'a dyn PairingStore,
    /// The gateway resource every invitation is for.
    pub gateway: &'a Resource,
    /// Injected absolute clock.
    pub clock: &'a dyn Clock,
}
impl IntroducePhone<'_> {
    /// Verify, commit and audit. A new record or a refusal is audited; the
    /// same phone and key again is answered with its record unaudited. An
    /// audit that cannot be written answers `Unavailable`.
    pub async fn execute(
        &self,
        wire: &AccountIntroduction,
        gateway_key: [u8; 32],
        device: DeviceKey,
        ids: (InvitationId, ConsentIntentId),
    ) -> IntroductionAnswer {
        let now_ms = self.clock.unix_milliseconds();
        let result = match self
            .verifier
            .verify(wire, gateway_key, device, now_ms)
            .await
        {
            Ok(verified) => AccountIntroductions {
                introductions: self.introductions,
                enrollments: self.enrollments,
                gateway: self.gateway,
                clock: self.clock,
            }
            .introduce(device, &verified, ids.0, ids.1)
            .await
            .map_err(|failure| failure_refusal(&failure)),
            Err(refusal) => Err(refusal),
        };
        let outcome = match &result {
            Ok(Introduced::Existing(_)) => return result,
            Ok(Introduced::Created(record)) => IntroductionAuditOutcome::Introduced {
                invitation: record.id(),
                phone_key: wire.phone_key,
            },
            Err(refusal) => IntroductionAuditOutcome::Refused(*refusal),
        };
        let record = IntroductionAuditRecord { device, outcome };
        match self.audit.record(&record).await {
            Ok(()) => result,
            Err(IntroductionAuditUnavailable) => {
                tracing::warn!(outcome = ?record.outcome, "introduction audit unavailable");
                Err(IntroductionRefusal::Unavailable)
            }
        }
    }
}

fn failure_refusal(failure: &IntroductionFailure) -> IntroductionRefusal {
    if let IntroductionFailure::Store(error) = failure {
        tracing::warn!(?error, "introduction store refused");
    }
    failure.refusal()
}
