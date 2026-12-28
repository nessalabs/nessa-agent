use crate::application::app_credential::{AppCredentialBinding, AppCredentialSnapshot, AppRights};
use crate::application::pairing::{
    NoReceiverCleanupProof, OwnerPhoneOriginalReceipt, OwnerPhonePurpose, PairingAdmission,
    PairingStore, StageOwnership,
};
use crate::application::ports::{AccessError, AccessSnapshot};
use crate::domain::pairing::{OwnerPhoneRequest, PairingEvent, PairingRecord};
use crate::domain::{AuthContext, CredentialId, MembershipId, PrincipalId, Resource};
use std::sync::Arc;

pub use crate::application::pairing::stage::{StageGate, StagePermit};
pub use crate::domain::models::{AppCall, AppCallUsage};
pub use crate::domain::pairing::aggregates::invitation::Event as PairingEventKind;

pub fn with_owner_membership(resource: Resource, owner: MembershipId) -> Resource {
    resource.with_owner_membership(owner)
}

pub fn owner_membership(resource: &Resource) -> Option<&MembershipId> {
    resource.owner_membership()
}

pub fn with_panel_membership(resource: Resource, panel: MembershipId) -> Resource {
    resource.with_panel_membership(panel)
}

pub fn panel_membership(resource: &Resource) -> Option<&MembershipId> {
    resource.panel_membership()
}

pub fn account_person(resource: &Resource) -> Option<&PrincipalId> {
    resource.account_person()
}

pub fn app_call(resource: &Resource) -> Option<&AppCall> {
    resource.app_call()
}

#[cfg(feature = "contract-tests")]
pub fn with_app_call(resource: Resource, call: AppCall) -> Resource {
    resource.with_app_call(call)
}

#[cfg(feature = "contract-tests")]
pub fn auth_context(
    principal_id: PrincipalId,
    organization_id: crate::domain::OrganizationId,
    membership_id: MembershipId,
    credential_id: CredentialId,
    audience_id: crate::domain::AudienceId,
) -> AuthContext {
    AuthContext::new(
        principal_id,
        organization_id,
        membership_id,
        credential_id,
        audience_id,
    )
}

pub fn restore_app_rights(names: &[String]) -> AppRights {
    AppRights::restore(names)
}

pub fn app_credential_snapshot(
    access: AccessSnapshot,
    binding: AppCredentialBinding,
) -> AppCredentialSnapshot {
    AppCredentialSnapshot { access, binding }
}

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
