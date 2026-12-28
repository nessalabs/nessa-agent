use nessa_auth::domain::ResourceId;
use nessa_auth_pairing::application::pairing::ReceiverOutcome;
use nessa_conversation::domain::{PairedReceiver, ReceiverBinding};
use nessa_conversation_stores::infrastructure::{LocalReceiverAuthority, ReceiverChangeError};
use nessa_device_pairing::application::{
    PairingReceivers, PublicationGuard, ReceiverDispatch, ReceiverError, ReceiverRequest,
};
use nessa_device_pairing::infrastructure::hex;
use std::sync::Arc;

pub struct ConversationReceivers(Arc<LocalReceiverAuthority>);
impl ConversationReceivers {
    pub fn new(authority: Arc<LocalReceiverAuthority>) -> Self {
        Self(authority)
    }
}

fn stage_request(request: &ReceiverRequest) -> String {
    format!("pairing-stage-{}", hex(request.request().bytes()))
}
fn fence_request(request: &ReceiverRequest) -> String {
    format!("pairing-fence-{}", hex(request.request().bytes()))
}

fn paired(request: &ReceiverRequest, receiver: &ResourceId, paired_epoch: u64) -> PairedReceiver {
    PairedReceiver {
        receiver_id: receiver.as_str().to_owned(),
        credential_id: request.credential().clone(),
        organization_id: request.organization().clone(),
        owner_id: request.owner().clone(),
        paired_epoch,
    }
}

fn receiver_error(error: ReceiverChangeError) -> ReceiverError {
    match error {
        ReceiverChangeError::Unavailable => ReceiverError::Unavailable,
        ReceiverChangeError::Conflict => ReceiverError::Conflict,
        ReceiverChangeError::Missing => ReceiverError::Missing,
        ReceiverChangeError::Exhausted => ReceiverError::Exhausted,
    }
}

fn outcome(
    request: &ReceiverRequest,
    binding: ReceiverBinding,
) -> Result<ReceiverOutcome, ReceiverError> {
    let receiver = ResourceId::new(binding.receiver_id).map_err(|_| ReceiverError::Conflict)?;
    ReceiverOutcome::new(
        binding.credential_id,
        request.request(),
        receiver,
        binding.access_epoch,
        request.generation(),
    )
    .map_err(|_| ReceiverError::Conflict)
}

impl PairingReceivers for ConversationReceivers {
    fn lock_publication(&self) -> Result<PublicationGuard, ReceiverError> {
        self.0
            .lock_publication()
            .map(PublicationGuard::held)
            .map_err(|_| ReceiverError::Unavailable)
    }

    fn pair(&self, dispatch: &ReceiverDispatch<'_>) -> Result<ReceiverOutcome, ReceiverError> {
        let request = dispatch.pair_request()?;
        let binding = self
            .0
            .pair_now(
                request.credential().clone(),
                request.organization().clone(),
                request.owner().clone(),
                request.owner().clone(),
                stage_request(request),
            )
            .map_err(receiver_error)?;
        outcome(request, binding)
    }

    fn paired(&self, request: &ReceiverRequest) -> Result<Option<ReceiverOutcome>, ReceiverError> {
        self.0
            .paired(request.owner(), &stage_request(request))
            .map_err(receiver_error)?
            .map(|binding| outcome(request, binding))
            .transpose()
    }

    fn holding(
        &self,
        request: &ReceiverRequest,
        receiver: &ResourceId,
        paired_epoch: u64,
    ) -> Result<Option<u64>, ReceiverError> {
        self.0
            .holding(&paired(request, receiver, paired_epoch))
            .map(|current| current.map(|binding| binding.access_epoch))
            .map_err(receiver_error)
    }

    fn fence(
        &self,
        dispatch: &ReceiverDispatch<'_>,
        receiver: &ResourceId,
        paired_epoch: u64,
    ) -> Result<ReceiverOutcome, ReceiverError> {
        let request = dispatch.fence_request(receiver, paired_epoch)?;
        let binding = self
            .0
            .fence(
                &paired(request, receiver, paired_epoch),
                fence_request(request),
            )
            .map_err(receiver_error)?;
        outcome(request, binding)
    }
}
