use super::super::{DeviceProofBinding, Registry, StoredCredential, StoredProof};
use super::DeviceStore;
use nessa_auth::{
    application::ports::AccessError, application::ports::CredentialEvidence,
    application::ports::CredentialVerifier, application::ports::PortFuture,
    application::ports::VerifiedCredential, domain::AudienceId, domain::CredentialId,
};
use nessa_auth_pairing::{application::pairing::DeviceConnectionProof, domain::pairing::DeviceKey};
pub struct DeviceCredentialVerifier<'a> {
    store: &'a DeviceStore,
    proof: &'a DeviceConnectionProof,
}
impl DeviceStore {
    pub fn device_verifier<'a>(
        &'a self,
        proof: &'a DeviceConnectionProof,
    ) -> DeviceCredentialVerifier<'a> {
        DeviceCredentialVerifier { store: self, proof }
    }
}
impl DeviceStore {
    pub fn active_device_credential_ids(
        &self,
        audience: &AudienceId,
    ) -> Result<Vec<CredentialId>, AccessError> {
        self.file.with_published_registry(|registry| {
            let mut ids = Vec::new();
            for credential in &registry.credentials {
                if bound_key(registry, credential, audience).is_err() {
                    continue;
                }
                ids.push(
                    CredentialId::new(credential.metadata.id.as_str())
                        .map_err(|_| AccessError::Unavailable)?,
                );
            }
            Ok(ids)
        })
    }
}
impl DeviceCredentialVerifier<'_> {
    pub fn holds_credential(&self, audience: &AudienceId) -> Result<bool, AccessError> {
        Ok(!self.bound_credentials(audience)?.is_empty())
    }
    pub fn bound_credentials(
        &self,
        audience: &AudienceId,
    ) -> Result<Vec<CredentialId>, AccessError> {
        self.store.file.with_published_registry(|registry| {
            let mut bound = Vec::new();
            for credential in &registry.credentials {
                match bound_to_proof(registry, credential, audience, self.proof) {
                    Ok(()) => bound.push(
                        CredentialId::new(credential.metadata.id.as_str())
                            .map_err(|_| AccessError::Unavailable)?,
                    ),
                    Err(AccessError::InvalidCredential) => {}
                    Err(error) => return Err(error),
                }
            }
            Ok(bound)
        })
    }
}
impl CredentialVerifier for DeviceCredentialVerifier<'_> {
    fn verify<'a>(
        &'a self,
        evidence: &'a CredentialEvidence,
        audience: &'a AudienceId,
    ) -> PortFuture<'a, VerifiedCredential> {
        Box::pin(async move {
            let id = std::str::from_utf8(evidence.expose_bytes())
                .map_err(|_| AccessError::InvalidCredential)?;
            self.store.file.with_published_registry(|registry| {
                let credential = registry
                    .credentials
                    .iter()
                    .find(|entry| entry.metadata.id == id)
                    .ok_or(AccessError::InvalidCredential)?;
                bound_to_proof(registry, credential, audience, self.proof)?;
                Ok(VerifiedCredential {
                    credential_id: CredentialId::new(id).map_err(|_| AccessError::Unavailable)?,
                    expires_at: credential.metadata.expires_at,
                })
            })
        })
    }
}

fn bound_to_proof(
    registry: &Registry,
    credential: &StoredCredential,
    audience: &AudienceId,
    proof: &DeviceConnectionProof,
) -> Result<(), AccessError> {
    if bound_key(registry, credential, audience)? != proof.key() {
        return Err(AccessError::InvalidCredential);
    }
    Ok(())
}
fn bound_key(
    registry: &Registry,
    credential: &StoredCredential,
    audience: &AudienceId,
) -> Result<DeviceKey, AccessError> {
    if credential.metadata.audience_id != audience.as_str()
        || credential.metadata.revoked_at.is_some()
    {
        return Err(AccessError::InvalidCredential);
    }
    let StoredProof::Device(DeviceProofBinding::DevicePairing { invitation, .. }) =
        &credential.verifier
    else {
        return Err(AccessError::InvalidCredential);
    };
    let pairing = registry
        .pairings
        .iter()
        .find(|entry| entry.id().bytes() == invitation)
        .ok_or(AccessError::Unavailable)?;
    let record = pairing
        .restore(&registry.transitions)
        .map_err(|_| AccessError::Unavailable)?;
    if !pairing.still_given(record.intent(), &credential.metadata) {
        return Err(AccessError::InvalidCredential);
    }
    record
        .claim_binding()
        .map(|(_, key)| key)
        .ok_or(AccessError::InvalidCredential)
}
