use super::super::{DeviceProofBinding, StoredProof};
use super::DeviceStore;
use nessa_auth::{
    application::ports::AccessError, application::ports::Clock, application::ports::PortFuture,
    application::session::AuthenticatedSession, application::session::ReadCurrentSession,
    application::session::GUEST_CREDENTIAL_PREFIX, application::session::VISITOR_CREDENTIAL_PREFIX,
};
use nessa_auth_pairing::{
    application::pairing::OwnerPhonePurpose, application::pairing::OwnerPhonePurposeSource,
    domain::pairing::ConsentClass,
};
impl OwnerPhonePurposeSource for DeviceStore {
    fn owner_phone_purpose<'a>(
        &'a self,
        session: &'a AuthenticatedSession,
        clock: &'a dyn Clock,
    ) -> PortFuture<'a, Option<OwnerPhonePurpose>> {
        Box::pin(async move {
            let credential_id = session.context().credential_id().as_str();
            if credential_id.starts_with(GUEST_CREDENTIAL_PREFIX)
                || credential_id.starts_with(VISITOR_CREDENTIAL_PREFIX)
            {
                return Ok(None);
            }
            let access = self.file.access_reader();
            let snapshot = ReadCurrentSession {
                access: &access,
                clock,
            }
            .execute(session)
            .await?;
            self.file.with_published_registry(|registry| {
                if registry.revision != snapshot.revision {
                    return Err(AccessError::StaleRevision);
                }
                let credential = registry
                    .credentials
                    .iter()
                    .find(|entry| entry.metadata.id == session.context().credential_id().as_str())
                    .ok_or(AccessError::Unavailable)?;
                let StoredProof::Device(DeviceProofBinding::DevicePairing {
                    invitation,
                    generation,
                }) = &credential.verifier
                else {
                    return Ok(None);
                };
                let pairing = registry
                    .pairings
                    .iter()
                    .find(|entry| entry.id().bytes() == invitation)
                    .ok_or(AccessError::Unavailable)?;
                let record = pairing
                    .restore(&registry.transitions)
                    .map_err(|_| AccessError::Unavailable)?;
                if record.intent().generation() != *generation
                    || record.credential() != Some(session.context().credential_id())
                {
                    return Err(AccessError::IdentityMismatch);
                }
                if record.intent().class() != ConsentClass::OwnerPhoneReadWrite {
                    return Ok(None);
                }
                if !pairing.still_given(record.intent(), &credential.metadata) {
                    return Err(AccessError::InvalidCredential);
                }
                nessa_auth_pairing::for_stores::owner_phone_purpose_from_registry(
                    &record,
                    session.context(),
                )
                .map(Some)
            })
        })
    }
}
