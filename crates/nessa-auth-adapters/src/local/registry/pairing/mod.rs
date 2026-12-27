//! Registry-owned pairing persistence, conditional publication, and key authentication.
//! Restored history asks the domain transition to correlate cancellation and revocation.
use super::RegistryFile;
use nessa_auth::{domain::pairing::InvitationId, for_stores::StageGate};
use std::{
    collections::HashMap,
    sync::{Arc, Mutex},
};

pub struct DeviceStore {
    pub(super) file: Arc<RegistryFile>,
    pub(super) stage_gates: Mutex<HashMap<InvitationId, Arc<StageGate>>>,
}

impl DeviceStore {
    pub fn new(file: Arc<RegistryFile>) -> Self {
        Self {
            file,
            stage_gates: Mutex::new(HashMap::new()),
        }
    }
}

mod credential_device;
mod device_verifier;
mod discovery;
pub use discovery::GrantorPeer;
mod enrollment;
mod introductions;
mod owner_phone;
mod owner_phone_original;
mod owner_phone_purpose;
mod projection;
pub use device_verifier::DeviceCredentialVerifier;
pub(super) use projection::StoredPairing;

#[cfg(all(test, unix))]
mod tests;

mod person_links;
pub(super) use person_links::owner_principal;
