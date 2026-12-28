use super::keys::{device, kept, POLICY, VIEW_DOMAIN};
use crate::application::{
    EnterpriseSigner, KeyRotated, KeyRotator, RotateAttempt, SignedView, SignerFault,
};
use crate::domain::{AuthorityRotation, EnterpriseView};
use crate::infrastructure::wire::view_bytes;
use async_trait::async_trait;
use nessa_auth_pairing::domain::pairing::DeviceKey;
use nessa_deployment_core::{Epoch, Fenced};
use nessa_secrets::application::{
    KeyWraps, Rotated, RotatingSigner, SecretError, SecretStore, SignerError, SignerPublic,
};
use nessa_secrets::infrastructure::{MemoryKeyWrap, MemorySealedRows};
use nessa_secrets::ScopeClass;
use std::sync::Arc;

pub struct AuthoritySigner {
    keyring: RotatingSigner,
}

impl AuthoritySigner {
    pub fn ensure(store: SecretStore, epoch: Epoch) -> Result<Self, SignerError> {
        Ok(Self {
            keyring: RotatingSigner::ensure(store, epoch, POLICY)?,
        })
    }

    pub fn ephemeral(organization: &str) -> Result<Self, SignerError> {
        let epoch = Epoch::FIRST;
        let rows = MemorySealedRows::new();
        if rows.raise(epoch) != Fenced::Holds {
            return Err(SignerError::Deposed);
        }
        let wrap = |class| {
            MemoryKeyWrap::generate(class)
                .map_err(|error| SignerError::Store(SecretError::from(error)))
        };
        let wraps = KeyWraps::new(
            organization,
            Arc::new(wrap(ScopeClass::Org)?),
            "embedded",
            Arc::new(wrap(ScopeClass::Cell)?),
        )
        .map_err(|error| SignerError::Store(SecretError::from(error)))?;
        Self::ensure(SecretStore::new(Arc::new(rows), wraps), epoch)
    }

    pub fn sign_view(&self, view: EnterpriseView) -> Result<SignedView, SignerError> {
        let keyring = self.keyring.keyring()?;
        Ok(SignedView {
            signature: keyring.sign(VIEW_DOMAIN, &view_bytes(&view)),
            view: Box::new(view),
            rotations: keyring.rotations().iter().map(kept).collect(),
        })
    }

    pub fn key(&self) -> Result<DeviceKey, SignerError> {
        Ok(device(&self.keyring.keyring()?.public()))
    }

    pub fn snapshot(&self) -> Result<(DeviceKey, Vec<AuthorityRotation>), SignerError> {
        let keyring = self.keyring.keyring()?;
        let current = device(&keyring.public());
        let rotations = keyring
            .rotations()
            .iter()
            .map(|rotation| AuthorityRotation {
                from: device(&rotation.from),
                to: device(&rotation.to),
            })
            .collect();
        Ok((current, rotations))
    }

    pub fn kept_rotations(&self) -> Result<Vec<AuthorityRotation>, SignerError> {
        Ok(self.snapshot()?.1)
    }

    pub fn rotator(self: &Arc<Self>, epoch: Epoch) -> SignerRotator {
        SignerRotator {
            signer: Arc::clone(self),
            epoch,
        }
    }

    pub fn rotate(
        &self,
        epoch: Epoch,
        from: &DeviceKey,
    ) -> Result<Option<KeyRotated>, SignerError> {
        let from = SignerPublic::from_bytes(from.bytes())?;
        Ok(match self.keyring.rotate(epoch, &from)? {
            Rotated::Rotated(evidence) => Some(KeyRotated {
                epoch: evidence.epoch,
                rotation: AuthorityRotation {
                    from: device(&evidence.from),
                    to: device(&evidence.to),
                },
                before: evidence.before.get(),
                after: evidence.after.get(),
            }),
            Rotated::Moved => None,
        })
    }
}

pub struct SignerRotator {
    signer: Arc<AuthoritySigner>,
    epoch: Epoch,
}

fn map_signer_error(error: SignerError) -> RotateAttempt {
    match error {
        SignerError::Deposed => RotateAttempt::Deposed,
        SignerError::Damaged(_)
        | SignerError::Missing
        | SignerError::Contended
        | SignerError::Store(_) => RotateAttempt::Unavailable,
    }
}

#[async_trait]
impl KeyRotator for SignerRotator {
    async fn snapshot(&self) -> Result<(DeviceKey, Vec<AuthorityRotation>), RotateAttempt> {
        let signer = Arc::clone(&self.signer);
        tokio::task::spawn_blocking(move || signer.snapshot())
            .await
            .map_err(|_| RotateAttempt::Unavailable)?
            .map_err(map_signer_error)
    }

    async fn rotate(&self, from: &DeviceKey) -> RotateAttempt {
        let signer = Arc::clone(&self.signer);
        let epoch = self.epoch;
        let from = *from;
        match tokio::task::spawn_blocking(move || signer.rotate(epoch, &from)).await {
            Ok(Ok(Some(rotated))) => RotateAttempt::Rotated(rotated),
            Ok(Ok(None)) => RotateAttempt::Moved,
            Ok(Err(error)) => map_signer_error(error),
            Err(_) => RotateAttempt::Unavailable,
        }
    }
}

fn fault(error: SignerError) -> SignerFault {
    tracing::warn!(%error, "the enterprise view signer could not answer");
    match error {
        SignerError::Damaged(_) | SignerError::Missing => SignerFault::Damaged,
        SignerError::Deposed | SignerError::Contended | SignerError::Store(_) => {
            SignerFault::Unavailable
        }
    }
}

async fn off_runtime<T: Send + 'static>(
    work: impl FnOnce() -> Result<T, SignerError> + Send + 'static,
) -> Result<T, SignerFault> {
    tokio::task::spawn_blocking(work)
        .await
        .map_err(|error| {
            tracing::warn!(%error, "the enterprise view signer stopped");
            SignerFault::Unavailable
        })?
        .map_err(fault)
}

#[async_trait]
impl EnterpriseSigner for Arc<AuthoritySigner> {
    async fn sign(&self, view: EnterpriseView) -> Result<SignedView, SignerFault> {
        let signer = Arc::clone(self);
        off_runtime(move || signer.sign_view(view)).await
    }

    async fn current_key(&self) -> Result<DeviceKey, SignerFault> {
        let signer = Arc::clone(self);
        off_runtime(move || signer.key()).await
    }
}
