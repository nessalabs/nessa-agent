use crate::application::{EnterpriseSigner, SignedView, SignerFault};
use crate::domain::{
    apply_view, AuthorityRotation, CheckedChain, Dropped, EnterpriseView, PinnedKeys,
    SignedRotation, ViewApplied, MAX_KEPT_ROTATIONS, SIGNATURE_BYTES,
};
use crate::infrastructure::wire::{rotation_bytes, view_bytes};
use async_trait::async_trait;
use nessa_auth::domain::pairing::DeviceKey;
use nessa_deployment::Epoch;
use nessa_secrets::application::{
    KeyRotation, Rotated, RotatingSigner, RotationPolicy, SecretStore, SignerError, SignerPublic,
    SigningDomain, PUBLIC_KEY_LEN, SIGNATURE_LEN,
};
use std::num::NonZeroUsize;
use std::sync::Arc;

const _: () = assert!(DeviceKey::LENGTH == PUBLIC_KEY_LEN);
const _: () = assert!(SIGNATURE_BYTES == SIGNATURE_LEN);

pub const VIEW_DOMAIN: SigningDomain = SigningDomain::new(b"nessa-enterprise-view/v1");
pub const ROTATION_DOMAIN: SigningDomain = SigningDomain::new(b"nessa-enterprise-rotation/v1");

fn rotation_body(from: &SignerPublic, to: &SignerPublic) -> Vec<u8> {
    rotation_bytes(&device(from), &device(to))
}

const POLICY: RotationPolicy = RotationPolicy {
    domain: ROTATION_DOMAIN,
    body: rotation_body,
    kept: NonZeroUsize::new(MAX_KEPT_ROTATIONS).expect("the authority keeps rotations"),
};

fn verifies(key: &DeviceKey, domain: SigningDomain, body: &[u8], signature: &[u8]) -> bool {
    SignerPublic::from_bytes(key.bytes()).is_ok_and(|public| public.verify(domain, body, signature))
}

fn signed_by_from(kept: &SignedRotation) -> bool {
    let rotation = &kept.rotation;
    SignerPublic::from_bytes(rotation.from.bytes()).is_ok_and(|from| {
        SignerPublic::from_bytes(rotation.to.bytes()).is_ok_and(|to| {
            from.verify(ROTATION_DOMAIN, &(POLICY.body)(&from, &to), &kept.signature)
        })
    })
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Received {
    pub pinned: PinnedKeys,
    pub rotated: Vec<AuthorityRotation>,
    pub view: ViewApplied,
}

pub fn receive(
    held: Option<&EnterpriseView>,
    signed: &SignedView,
    pinned: &PinnedKeys,
) -> Received {
    let checked: Vec<(AuthorityRotation, bool)> = signed
        .rotations
        .iter()
        .map(|kept| (kept.rotation, signed_by_from(kept)))
        .collect();
    let mut pinned = pinned.clone();
    let mut rotated = Vec::new();
    for (rotation, _) in checked.iter().filter(|(_, checks)| *checks) {
        if let Some(next) = pinned.rotated(rotation) {
            pinned = next;
            rotated.push(*rotation);
        }
    }
    let body = view_bytes(&signed.view);
    let signer = pinned
        .keys()
        .find(|key| verifies(key, VIEW_DOMAIN, &body, &signed.signature))
        .copied();
    let chain = CheckedChain {
        rotations: &checked,
        last_signed_view: checked
            .last()
            .is_some_and(|(last, _)| verifies(&last.to, VIEW_DOMAIN, &body, &signed.signature)),
    };
    let view = match signer {
        Some(signer) => apply_view(held, &signed.view, &signer, &pinned),
        None if pinned.behind(&chain) => ViewApplied::Dropped(Dropped::BehindRotations),
        None => ViewApplied::Dropped(Dropped::UnknownKey),
    };
    Received {
        pinned,
        rotated,
        view,
    }
}

fn device(public: &SignerPublic) -> DeviceKey {
    let bytes: [u8; DeviceKey::LENGTH] = public
        .bytes()
        .try_into()
        .unwrap_or_else(|_| unreachable!("a signer's public key is as long as a device key"));
    DeviceKey::new(bytes)
}

fn kept(rotation: &KeyRotation) -> SignedRotation {
    SignedRotation {
        rotation: AuthorityRotation {
            from: device(&rotation.from),
            to: device(&rotation.to),
        },
        signature: rotation.signature,
    }
}

#[must_use]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct KeyRotated {
    pub epoch: Epoch,
    pub rotation: AuthorityRotation,
    pub before: u64,
    pub after: u64,
}

pub struct AuthoritySigner {
    keyring: RotatingSigner,
}

impl AuthoritySigner {
    pub fn ensure(store: SecretStore, epoch: Epoch) -> Result<Self, SignerError> {
        Ok(Self {
            keyring: RotatingSigner::ensure(store, epoch, POLICY)?,
        })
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
