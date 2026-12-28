use crate::application::pairing::{
    NoReceiverCleanupProof, OwnerPhoneOriginalReceipt, OwnerPhonePurpose, PairingAdmission,
    PairingStore, StageOwnership,
};
use crate::application::ports::AccessError;
use crate::domain::pairing::{OwnerPhoneRequest, PairingEvent, PairingRecord};
use crate::domain::{AuthContext, CredentialId};
use std::sync::Arc;

pub use crate::application::pairing::stage::{StageGate, StagePermit};
pub use crate::domain::pairing::aggregates::invitation::Event as PairingEventKind;
pub use nessa_auth_ports::for_stores::{
    account_person, app_call, app_credential_snapshot, owner_membership, panel_membership,
    restore_app_rights, with_owner_membership, with_panel_membership, AppCall, AppCallUsage,
};
#[cfg(feature = "contract-tests")]
pub use nessa_auth_ports::for_stores::{auth_context, with_app_call};

pub fn restored_owner_phone_original(
    original: OwnerPhoneRequest,
    digest: [u8; 32],
    record: PairingRecord,
) -> OwnerPhoneOriginalReceipt {
    OwnerPhoneOriginalReceipt::restored(original, digest, record)
}

pub fn owner_phone_purpose_from_registry(
    record: &PairingRecord,
    context: &AuthContext,
) -> Result<OwnerPhonePurpose, AccessError> {
    OwnerPhonePurpose::from_registry(record, context)
}

pub fn stage_ownership(
    record: PairingRecord,
    store: Arc<dyn PairingStore>,
    permit: StagePermit,
) -> StageOwnership {
    StageOwnership::new(record, store, permit)
}

pub fn no_receiver_cleanup_record(proof: &NoReceiverCleanupProof) -> &PairingRecord {
    proof.record()
}

pub fn no_receiver_cleanup_belongs_to(
    proof: &NoReceiverCleanupProof,
    gate: &Arc<StageGate>,
) -> bool {
    proof.belongs_to(gate)
}

pub fn admission_revision(admission: &PairingAdmission) -> u64 {
    admission.revision()
}

pub fn admission_credential(admission: &PairingAdmission) -> &CredentialId {
    admission.credential()
}

pub fn admission_deadline_seconds(admission: &PairingAdmission) -> Option<u64> {
    admission.deadline_seconds()
}

pub fn pairing_event_kind(event: &PairingEvent) -> &PairingEventKind {
    event.kind()
}
