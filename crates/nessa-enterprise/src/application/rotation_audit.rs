use crate::application::{AuditAppended, AuthorityAudit};
use crate::domain::{
    AuditNumber, AuthorityAppend, AuthorityEvent, AuthorityRotation, ImpossibleAuthorityAudit,
    NotMade, Operator,
};
use async_trait::async_trait;
use nessa_auth_pairing::domain::pairing::DeviceKey;
use nessa_deployment::Epoch;

#[must_use]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct KeyRotated {
    pub epoch: Epoch,
    pub rotation: AuthorityRotation,
    pub before: u64,
    pub after: u64,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RotateAttempt {
    Rotated(KeyRotated),
    Moved,
    Deposed,
    Unavailable,
}

#[async_trait]
pub trait KeyRotator: Send + Sync {
    async fn snapshot(&self) -> Result<(DeviceKey, Vec<AuthorityRotation>), RotateAttempt>;
    async fn rotate(&self, from: &DeviceKey) -> RotateAttempt;
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum RotationAuditError {
    AuditUnavailable,
    Deposed,
    ImpossibleAudit(ImpossibleAuthorityAudit),
    SignerUnavailable,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum RotationOutcome {
    Rotated {
        asked: AuditNumber,
        settled: AuditNumber,
        evidence: KeyRotated,
    },
    Moved {
        asked: AuditNumber,
        settled: AuditNumber,
    },
}

pub async fn reconcile_rotation_audit(
    audit: &dyn AuthorityAudit,
    kept: &[AuthorityRotation],
) -> Result<Vec<AuditNumber>, RotationAuditError> {
    let history = audit
        .read()
        .await
        .map_err(|_| RotationAuditError::AuditUnavailable)?;
    let plan = history
        .reconcile(kept)
        .map_err(RotationAuditError::ImpossibleAudit)?;
    if plan.is_empty() {
        return Ok(Vec::new());
    }
    match audit.append(plan).await {
        AuditAppended::Appended(numbers) => Ok(numbers),
        AuditAppended::Deposed => Err(RotationAuditError::Deposed),
        AuditAppended::Refused(err) => Err(RotationAuditError::ImpossibleAudit(err)),
        AuditAppended::Unavailable => Err(RotationAuditError::AuditUnavailable),
    }
}

pub async fn rotate_key_audited<R: KeyRotator>(
    audit: &dyn AuthorityAudit,
    initiator: Operator,
    rotator: &R,
) -> Result<RotationOutcome, RotationAuditError> {
    let (from, kept) = rotator.snapshot().await.map_err(map_rotator_read_error)?;
    reconcile_rotation_audit(audit, &kept).await?;

    let asked = match audit
        .append(vec![AuthorityAppend::asked(initiator.clone(), from)])
        .await
    {
        AuditAppended::Appended(numbers) => match numbers.first().copied() {
            Some(number) => number,
            None => return Err(RotationAuditError::AuditUnavailable),
        },
        AuditAppended::Deposed => return Err(RotationAuditError::Deposed),
        AuditAppended::Refused(err) => return Err(RotationAuditError::ImpossibleAudit(err)),
        AuditAppended::Unavailable => return Err(RotationAuditError::AuditUnavailable),
    };

    match rotator.rotate(&from).await {
        RotateAttempt::Rotated(evidence) => {
            let append = AuthorityAppend::new(
                Some(initiator),
                AuthorityEvent::KeyRotated {
                    asked,
                    epoch: evidence.epoch,
                    rotation: evidence.rotation,
                    before: evidence.before,
                    after: evidence.after,
                },
            );
            let settled = match audit.append(vec![append]).await {
                AuditAppended::Appended(numbers) => match numbers.first().copied() {
                    Some(number) => number,
                    None => return Err(RotationAuditError::AuditUnavailable),
                },
                AuditAppended::Deposed => return Err(RotationAuditError::Deposed),
                AuditAppended::Refused(err) => {
                    return Err(RotationAuditError::ImpossibleAudit(err))
                }
                AuditAppended::Unavailable => return Err(RotationAuditError::AuditUnavailable),
            };
            Ok(RotationOutcome::Rotated {
                asked,
                settled,
                evidence,
            })
        }
        RotateAttempt::Moved => {
            let append = AuthorityAppend::new(
                Some(initiator),
                AuthorityEvent::RotationNotMade {
                    asked,
                    reason: NotMade::Moved,
                },
            );
            let settled = match audit.append(vec![append]).await {
                AuditAppended::Appended(numbers) => match numbers.first().copied() {
                    Some(number) => number,
                    None => return Err(RotationAuditError::AuditUnavailable),
                },
                AuditAppended::Deposed => return Err(RotationAuditError::Deposed),
                AuditAppended::Refused(err) => {
                    return Err(RotationAuditError::ImpossibleAudit(err))
                }
                AuditAppended::Unavailable => return Err(RotationAuditError::AuditUnavailable),
            };
            Ok(RotationOutcome::Moved { asked, settled })
        }
        RotateAttempt::Deposed => Err(RotationAuditError::Deposed),
        RotateAttempt::Unavailable => Err(RotationAuditError::SignerUnavailable),
    }
}

fn map_rotator_read_error(attempt: RotateAttempt) -> RotationAuditError {
    match attempt {
        RotateAttempt::Deposed => RotationAuditError::Deposed,
        RotateAttempt::Unavailable | RotateAttempt::Moved | RotateAttempt::Rotated(_) => {
            RotationAuditError::SignerUnavailable
        }
    }
}
