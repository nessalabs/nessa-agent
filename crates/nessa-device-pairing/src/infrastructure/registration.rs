use nessa_auth_pairing::{
    adapters::pairing::CryptoRng, adapters::pairing::ManualCode, adapters::pairing::NativeIdentity,
    adapters::pairing::PairingCryptoError, adapters::pairing::RngCore,
    adapters::pairing::ServerInvitation, domain::pairing::InvitationId,
};
use std::sync::Arc;
use tokio::sync::{Notify, OwnedSemaphorePermit, Semaphore};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RegistrationError {
    Busy,
    Crypto(PairingCryptoError),
}
pub struct RegisteredInvitation {
    pub setup: ServerInvitation,
    pub code: ManualCode,
    _permit: PhysicalPermit,
}
pub struct RegistrationWorker {
    capacity: Arc<Semaphore>,
    drained: Arc<Notify>,
}
impl RegistrationWorker {
    pub fn new() -> Self {
        Self {
            capacity: Arc::new(Semaphore::new(1)),
            drained: Arc::new(Notify::new()),
        }
    }
    pub fn register<R: RngCore + CryptoRng>(
        &self,
        mut entropy: R,
        id: InvitationId,
        gateway: &NativeIdentity,
    ) -> Result<RegisteredInvitation, RegistrationError> {
        let permit = self
            .capacity
            .clone()
            .try_acquire_owned()
            .map_err(|_| RegistrationError::Busy)?;
        let permit = PhysicalPermit {
            permit: Some(permit),
            drained: self.drained.clone(),
        };
        let code = ManualCode::generate(&mut entropy);
        let setup = ServerInvitation::register(&mut entropy, &code, id, gateway.public_spki())
            .map_err(RegistrationError::Crypto)?;
        Ok(RegisteredInvitation {
            setup,
            code,
            _permit: permit,
        })
    }
    pub async fn shutdown(&self) {
        self.capacity.close();
        loop {
            let notified = self.drained.notified();
            tokio::pin!(notified);
            notified.as_mut().enable();
            if self.capacity.available_permits() == 1 {
                return;
            }
            notified.await;
        }
    }
}
impl Default for RegistrationWorker {
    fn default() -> Self {
        Self::new()
    }
}
struct PhysicalPermit {
    permit: Option<OwnedSemaphorePermit>,
    drained: Arc<Notify>,
}
impl Drop for PhysicalPermit {
    fn drop(&mut self) {
        drop(self.permit.take());
        self.drained.notify_waiters();
    }
}
