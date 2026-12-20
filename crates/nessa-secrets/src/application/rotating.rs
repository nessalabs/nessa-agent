use std::{
    num::NonZeroUsize,
    sync::{Arc, Mutex, MutexGuard, PoisonError},
};

use nessa_deployment_core::Epoch;
use ring::signature::{Ed25519KeyPair, KeyPair};

use super::{
    signer::{made, made_once, parsed_key, Signature, SignerError, SignerPublic, SigningDomain},
    store::{Sealed, SecretStore},
    wrap::{bound, unbound},
};
use crate::domain::{SecretApplied, SecretBody, SecretRef, SecretRevision, SecretScope};

pub const ROTATING_SIGNER_SUBJECT: &str = "rotating-signer";

pub fn rotating_signer_key() -> SecretRef {
    SecretRef::new(SecretScope::Deployment, ROTATING_SIGNER_SUBJECT)
        .unwrap_or_else(|error| unreachable!("the rotating signer subject is fixed: {error}"))
}

#[derive(Clone, Copy)]
pub struct RotationPolicy {
    pub domain: SigningDomain,
    pub body: fn(&SignerPublic, &SignerPublic) -> Vec<u8>,
    pub kept: NonZeroUsize,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct KeyRotation {
    pub from: SignerPublic,
    pub to: SignerPublic,
    pub signature: Signature,
}

#[must_use]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RotationEvidence {
    pub epoch: Epoch,
    pub from: SignerPublic,
    pub to: SignerPublic,
    pub before: SecretRevision,
    pub after: SecretRevision,
}

#[must_use]
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Rotated {
    Rotated(RotationEvidence),
    Moved,
}

pub struct Keyring {
    key: Ed25519KeyPair,
    rotations: Vec<KeyRotation>,
}

impl Keyring {
    pub fn public(&self) -> SignerPublic {
        public_of(&self.key)
    }

    pub fn sign(&self, domain: SigningDomain, body: &[u8]) -> Signature {
        signed(&self.key, domain, body)
    }

    pub fn rotations(&self) -> &[KeyRotation] {
        &self.rotations
    }
}

fn public_of(key: &Ed25519KeyPair) -> SignerPublic {
    SignerPublic::from_bytes(key.public_key().as_ref())
        .unwrap_or_else(|error| unreachable!("an Ed25519 public key has its length: {error}"))
}

fn signed(key: &Ed25519KeyPair, domain: SigningDomain, body: &[u8]) -> Signature {
    key.sign(&domain.message(body))
        .as_ref()
        .try_into()
        .unwrap_or_else(|_| unreachable!("an Ed25519 signature has its length"))
}

fn damaged(detail: &str) -> SignerError {
    SignerError::Damaged(detail.into())
}

fn sealed(pkcs8: &[u8], rotations: &[KeyRotation]) -> SecretBody {
    let mut fields: Vec<&[u8]> = vec![pkcs8];
    for rotation in rotations {
        fields.extend([
            rotation.from.bytes(),
            rotation.to.bytes(),
            rotation.signature.as_slice(),
        ]);
    }
    SecretBody::new(&bound(&fields))
}

fn rotation(fields: &[&[u8]]) -> Result<KeyRotation, SignerError> {
    let [from, to, signature] = fields else {
        return Err(damaged("a kept rotation is incomplete"));
    };
    Ok(KeyRotation {
        from: SignerPublic::from_bytes(from)?,
        to: SignerPublic::from_bytes(to)?,
        signature: (*signature)
            .try_into()
            .map_err(|_| damaged("a kept rotation's signature has the wrong length"))?,
    })
}

fn opened(body: &SecretBody, policy: &RotationPolicy) -> Result<Keyring, SignerError> {
    let fields = unbound(body.expose()).ok_or_else(|| damaged("the keyring is truncated"))?;
    let (pkcs8, rest) = fields
        .split_first()
        .ok_or_else(|| damaged("the keyring holds no key"))?;
    if rest.len() % 3 != 0 {
        return Err(damaged("a kept rotation is incomplete"));
    }
    let rotations = rest
        .chunks_exact(3)
        .map(rotation)
        .collect::<Result<Vec<_>, _>>()?;
    let key = parsed_key(pkcs8)?;
    if rotations.len() > policy.kept.get() {
        return Err(damaged("the keyring keeps more rotations than its policy"));
    }
    if rotations.windows(2).any(|pair| pair[0].to != pair[1].from) {
        return Err(damaged("the kept rotations are not one chain"));
    }
    if rotations
        .last()
        .is_some_and(|last| last.to != public_of(&key))
    {
        return Err(damaged("the kept rotations do not end at the current key"));
    }
    if rotations.iter().any(|rotation| {
        !rotation.from.verify(
            policy.domain,
            &(policy.body)(&rotation.from, &rotation.to),
            &rotation.signature,
        )
    }) {
        return Err(damaged("a kept rotation's signature does not check"));
    }
    Ok(Keyring { key, rotations })
}

fn applied(answer: SecretApplied) -> Result<Option<SecretRevision>, SignerError> {
    match answer {
        SecretApplied::Applied(revision) => Ok(Some(revision)),
        SecretApplied::Stale(_) => Ok(None),
        SecretApplied::Deposed => Err(SignerError::Deposed),
    }
}

struct Held {
    revision: SecretRevision,
    keyring: Arc<Keyring>,
}

pub struct RotatingSigner {
    store: SecretStore,
    policy: RotationPolicy,
    held: Mutex<Option<Held>>,
}

impl RotatingSigner {
    pub fn ensure(
        store: SecretStore,
        epoch: Epoch,
        policy: RotationPolicy,
    ) -> Result<Self, SignerError> {
        made_once(
            &store,
            epoch,
            &rotating_signer_key(),
            || Ok(sealed(made()?.expose(), &[])),
            |body| opened(body, &policy).map(drop),
        )?;
        Ok(Self {
            store,
            policy,
            held: Mutex::new(None),
        })
    }

    fn held(&self) -> MutexGuard<'_, Option<Held>> {
        self.held.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn keyring(&self) -> Result<Arc<Keyring>, SignerError> {
        let known = self
            .held()
            .as_ref()
            .map(|held| (held.revision, Arc::clone(&held.keyring)));
        let revision = known
            .as_ref()
            .map_or(SecretRevision::ABSENT, |(revision, _)| *revision);
        match self.store.sealed_unless(&rotating_signer_key(), revision)? {
            Sealed::Absent => Err(SignerError::Missing),
            Sealed::Unchanged => known
                .map(|(_, keyring)| keyring)
                .ok_or(SignerError::Missing),
            Sealed::Changed(stored) => {
                let keyring = Arc::new(opened(&stored.body, &self.policy)?);
                let mut held = self.held();
                if held
                    .as_ref()
                    .is_none_or(|held| held.revision.get() < stored.revision.get())
                {
                    *held = Some(Held {
                        revision: stored.revision,
                        keyring: Arc::clone(&keyring),
                    });
                }
                Ok(keyring)
            }
        }
    }

    pub fn rotate(&self, epoch: Epoch, from: &SignerPublic) -> Result<Rotated, SignerError> {
        let at = rotating_signer_key();
        let stored = self.store.sealed(&at)?.ok_or(SignerError::Missing)?;
        let keyring = opened(&stored.body, &self.policy)?;
        if keyring.public() != *from {
            return Ok(Rotated::Moved);
        }
        let next = made()?;
        let to = public_of(&parsed_key(next.expose())?);
        let signature = keyring.sign(self.policy.domain, &(self.policy.body)(from, &to));
        let mut rotations = keyring.rotations;
        rotations.push(KeyRotation {
            from: from.clone(),
            to: to.clone(),
            signature,
        });
        let first = rotations.len().saturating_sub(self.policy.kept.get());
        let written = sealed(next.expose(), &rotations[first..]);
        Ok(
            match applied(
                self.store
                    .create_or_replace(epoch, &at, stored.revision, &written)?,
            )? {
                Some(after) => Rotated::Rotated(RotationEvidence {
                    epoch,
                    from: from.clone(),
                    to,
                    before: stored.revision,
                    after,
                }),
                None => Rotated::Moved,
            },
        )
    }
}
