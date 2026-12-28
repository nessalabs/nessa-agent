use nessa_auth_pairing::{
    application::pairing::AccountIntroductions, application::pairing::Introduced,
    application::pairing::IntroductionEvidence, application::pairing::IntroductionFailure,
    application::pairing::IntroductionStore, application::pairing::PairingStore,
    application::pairing::PairingStoreError, application::pairing::VerifiedIntroduction,
    domain::pairing::ConsentIntentId, domain::pairing::DeviceKey,
    domain::pairing::IntroductionRefusal, domain::pairing::InvitationId,
    domain::pairing::PairingRecord,
};
use nessa_auth_ports::{
    application::ports::Clock, application::ports::PortFuture, domain::Resource,
};
use nessa_protocol::pairing::wire::PhoneOnListIntroduction;

pub trait IntroductionVerifier: Send + Sync {
    fn verify<'a>(
        &'a self,
        introduction: &'a PhoneOnListIntroduction,
        gateway_key: [u8; 32],
        device_key: DeviceKey,
    ) -> PortFuture<'a, VerifiedIntroduction, IntroductionRefusal>;
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum IntroductionAuditOutcome {
    Introduced {
        invitation: InvitationId,
        phone_key: [u8; 32],
    },
    Refused(IntroductionRefusal),
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct IntroductionAuditRecord {
    pub device: DeviceKey,
    pub outcome: IntroductionAuditOutcome,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct IntroductionAuditUnavailable;

pub trait IntroductionAudit: Send + Sync {
    fn record<'a>(
        &'a self,
        record: &'a IntroductionAuditRecord,
    ) -> PortFuture<'a, (), IntroductionAuditUnavailable>;
}

pub trait WaitingIntroductions: Send + Sync {
    fn end_with_sign_in(&self) -> PortFuture<'_, (), PairingStoreError>;
}

pub type IntroductionAnswer = Result<Introduced, IntroductionRefusal>;

struct AuditedIntroduction<'a> {
    audit: &'a dyn IntroductionAudit,
    device: DeviceKey,
    phone_key: [u8; 32],
}

impl IntroductionEvidence for AuditedIntroduction<'_> {
    fn introduced<'a>(&'a self, record: &'a PairingRecord) -> PortFuture<'a, (), ()> {
        Box::pin(async move {
            let audited = IntroductionAuditRecord {
                device: self.device,
                outcome: IntroductionAuditOutcome::Introduced {
                    invitation: record.id(),
                    phone_key: self.phone_key,
                },
            };
            self.audit.record(&audited).await.map_err(|_| {
                tracing::warn!(outcome = ?audited.outcome, "introduction audit unavailable");
            })
        })
    }
}

pub struct IntroducePhone<'a> {
    pub verifier: &'a dyn IntroductionVerifier,
    pub audit: &'a dyn IntroductionAudit,
    pub introductions: &'a dyn IntroductionStore,
    pub enrollments: &'a dyn PairingStore,
    pub gateway: &'a Resource,
    pub clock: &'a dyn Clock,
}
impl IntroducePhone<'_> {
    pub async fn execute(
        &self,
        introduction: &PhoneOnListIntroduction,
        gateway_key: [u8; 32],
        device: DeviceKey,
        ids: (InvitationId, ConsentIntentId),
    ) -> IntroductionAnswer {
        let refusal = match self
            .verifier
            .verify(introduction, gateway_key, device)
            .await
        {
            Ok(verified) => match (AccountIntroductions {
                introductions: self.introductions,
                enrollments: self.enrollments,
                evidence: &AuditedIntroduction {
                    audit: self.audit,
                    device,
                    phone_key: *verified.phone_key(),
                },
                gateway: self.gateway,
                clock: self.clock,
            })
            .introduce(device, &verified, ids.0, ids.1)
            .await
            {
                Ok(introduced) => return Ok(introduced),
                Err(IntroductionFailure::Unaudited) => {
                    return Err(IntroductionRefusal::Unavailable)
                }
                Err(failure) => failure_refusal(&failure),
            },
            Err(refusal) => refusal,
        };
        let record = IntroductionAuditRecord {
            device,
            outcome: IntroductionAuditOutcome::Refused(refusal),
        };
        match self.audit.record(&record).await {
            Ok(()) => Err(refusal),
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
