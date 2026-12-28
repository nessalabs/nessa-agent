use super::recurrence::phase_kind;
use nessa_auth_pairing::{
    application::pairing::PairingStoreError, application::pairing::ReceiverOutcome,
    application::pairing::StageOwnership, domain::pairing::AttemptId,
    domain::pairing::PairingError, domain::pairing::PairingRecord,
};
use nessa_auth_ports::{
    domain::CredentialId, domain::OrganizationId, domain::PrincipalId, domain::ResourceId,
};
use nessa_routing_core::pairing::{can_dispatch_fence, can_dispatch_pair};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReceiverRequest {
    credential: CredentialId,
    request: AttemptId,
    generation: u64,
    organization: OrganizationId,
    owner: PrincipalId,
}

pub struct ReceiverDispatch<'a> {
    _ownership: &'a StageOwnership,
    request: ReceiverRequest,
    kind: DispatchKind,
}
#[derive(PartialEq, Eq)]
enum DispatchKind {
    Pair,
    Fence {
        receiver: ResourceId,
        paired_epoch: u64,
    },
}
impl<'a> ReceiverDispatch<'a> {
    pub fn for_pair(ownership: &'a StageOwnership) -> Result<Self, PairingStoreError> {
        let record = ownership.current()?;
        if !can_dispatch_pair(
            phase_kind(record.phase()),
            record.receiver_binding().is_some(),
        ) {
            return Err(PairingStoreError::Domain(PairingError::Ineligible));
        }
        Self::new(ownership, &record, DispatchKind::Pair)
    }
    pub fn for_fence(ownership: &'a StageOwnership) -> Result<Self, PairingStoreError> {
        let record = ownership.current()?;
        if !can_dispatch_fence(
            record.cleanup_pending(),
            record.receiver_binding().is_some(),
        ) {
            return Err(PairingStoreError::Domain(PairingError::Ineligible));
        }
        let (receiver, paired_epoch) = record
            .receiver_binding()
            .ok_or(PairingStoreError::Domain(PairingError::Ineligible))?;
        Self::new(
            ownership,
            &record,
            DispatchKind::Fence {
                receiver: receiver.clone(),
                paired_epoch,
            },
        )
    }
    fn new(
        ownership: &'a StageOwnership,
        record: &PairingRecord,
        kind: DispatchKind,
    ) -> Result<Self, PairingStoreError> {
        let request = ReceiverRequest::for_stage(record)
            .ok_or(PairingStoreError::Domain(PairingError::Conflict))?;
        Ok(Self {
            _ownership: ownership,
            request,
            kind,
        })
    }
    pub fn pair_request(&self) -> Result<&ReceiverRequest, ReceiverError> {
        if self.kind != DispatchKind::Pair {
            return Err(ReceiverError::Conflict);
        }
        Ok(&self.request)
    }
    pub fn fence_request(
        &self,
        receiver: &ResourceId,
        paired_epoch: u64,
    ) -> Result<&ReceiverRequest, ReceiverError> {
        if !matches!(&self.kind, DispatchKind::Fence { receiver: original, paired_epoch: epoch } if original == receiver && *epoch == paired_epoch)
        {
            return Err(ReceiverError::Conflict);
        }
        Ok(&self.request)
    }
}
impl std::ops::Deref for ReceiverDispatch<'_> {
    type Target = ReceiverRequest;
    fn deref(&self) -> &Self::Target {
        &self.request
    }
}
impl ReceiverRequest {
    pub fn for_stage(record: &PairingRecord) -> Option<Self> {
        let (credential, request) = record.stage_binding()?;
        let intent = record.intent();
        Some(Self {
            credential: credential.clone(),
            request,
            generation: intent.generation(),
            organization: intent.resource().organization_id().clone(),
            owner: intent.owner().clone(),
        })
    }
    pub fn credential(&self) -> &CredentialId {
        &self.credential
    }
    pub fn request(&self) -> AttemptId {
        self.request
    }
    pub fn generation(&self) -> u64 {
        self.generation
    }
    pub fn organization(&self) -> &OrganizationId {
        &self.organization
    }
    pub fn owner(&self) -> &PrincipalId {
        &self.owner
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReceiverError {
    Unavailable,
    Conflict,
    Missing,
    Exhausted,
    NotPaired,
}

pub struct PublicationGuard {
    _file: Option<std::fs::File>,
}

impl PublicationGuard {
    pub fn held(file: std::fs::File) -> Self {
        Self { _file: Some(file) }
    }

    pub fn none() -> Self {
        Self { _file: None }
    }
}

pub trait PairingReceivers: Send + Sync {
    fn lock_publication(&self) -> Result<PublicationGuard, ReceiverError>;
    fn pair(&self, dispatch: &ReceiverDispatch<'_>) -> Result<ReceiverOutcome, ReceiverError>;
    fn paired(&self, request: &ReceiverRequest) -> Result<Option<ReceiverOutcome>, ReceiverError>;
    fn holding(
        &self,
        request: &ReceiverRequest,
        receiver: &ResourceId,
        paired_epoch: u64,
    ) -> Result<Option<u64>, ReceiverError>;
    fn fence(
        &self,
        dispatch: &ReceiverDispatch<'_>,
        receiver: &ResourceId,
        paired_epoch: u64,
    ) -> Result<ReceiverOutcome, ReceiverError>;
}
