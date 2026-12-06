use std::fmt;

use nessa_deployment::Epoch;
use ring::{
    rand::SystemRandom,
    signature::{Ed25519KeyPair, KeyPair, UnparsedPublicKey, ED25519},
};

use super::store::{SecretError, SecretReader, SecretStore};
use crate::domain::{SecretApplied, SecretBody, SecretRef, SecretRevision, SecretScope};

pub const DEPLOYMENT_SIGNER_SUBJECT: &str = "deployment-signer";

const ATTEMPTS: usize = 4;

pub fn signer_key() -> SecretRef {
    SecretRef::new(SecretScope::Deployment, DEPLOYMENT_SIGNER_SUBJECT)
        .unwrap_or_else(|error| unreachable!("the signer subject is fixed: {error}"))
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum SignerError {
    Deposed,
    Missing,
    Contended,
    Damaged(String),
    Store(SecretError),
}

impl fmt::Display for SignerError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Deposed => formatter.write_str("a newer leader holds the signing key"),
            Self::Missing => formatter.write_str("the deployment has no signing key yet"),
            Self::Contended => {
                formatter.write_str("the signing key kept changing while it was read")
            }
            Self::Damaged(detail) => write!(formatter, "the signing key is damaged: {detail}"),
            Self::Store(error) => write!(formatter, "the signing key could not be read: {error}"),
        }
    }
}

impl std::error::Error for SignerError {}

impl From<SecretError> for SignerError {
    fn from(error: SecretError) -> Self {
        Self::Store(error)
    }
}

pub struct DeploymentSigner {
    key: Ed25519KeyPair,
    revision: SecretRevision,
}

fn parsed(body: &SecretBody) -> Result<Ed25519KeyPair, SignerError> {
    let key = Ed25519KeyPair::from_pkcs8(&body.secret)
        .map_err(|_| SignerError::Damaged("the stored key did not parse".into()))?;
    if key.public_key().as_ref() != body.public.as_slice() {
        return Err(SignerError::Damaged(
            "the stored public half is not the key's".into(),
        ));
    }
    Ok(key)
}

fn made() -> Result<SecretBody, SignerError> {
    let document = Ed25519KeyPair::generate_pkcs8(&SystemRandom::new())
        .map_err(|_| SignerError::Damaged("no key could be made".into()))?;
    let key = Ed25519KeyPair::from_pkcs8(document.as_ref())
        .map_err(|_| SignerError::Damaged("a made key did not parse".into()))?;
    Ok(SecretBody::with_public(
        document.as_ref(),
        key.public_key().as_ref(),
    ))
}

impl DeploymentSigner {
    pub fn ensure(store: &SecretStore, epoch: Epoch) -> Result<Self, SignerError> {
        let at = signer_key();
        for _ in 0..ATTEMPTS {
            if let Some(stored) = store.load(&at)? {
                return Ok(Self {
                    key: parsed(&stored.body)?,
                    revision: stored.revision,
                });
            }
            let body = made()?;
            match store.apply(epoch, &at, SecretRevision::ABSENT, &body)? {
                SecretApplied::Applied(revision) => {
                    return Ok(Self {
                        key: parsed(&body)?,
                        revision,
                    })
                }
                SecretApplied::Stale(_) => {}
                SecretApplied::Deposed => return Err(SignerError::Deposed),
            }
        }
        Err(SignerError::Contended)
    }

    pub fn sign(&self, message: &[u8]) -> Vec<u8> {
        self.key.sign(message).as_ref().to_vec()
    }

    pub fn public(&self) -> SignerPublic {
        SignerPublic {
            key: self.key.public_key().as_ref().to_vec(),
            revision: self.revision,
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SignerPublic {
    key: Vec<u8>,
    revision: SecretRevision,
}

impl SignerPublic {
    pub fn read(reader: &SecretReader) -> Result<Self, SignerError> {
        let stored = reader.public(&signer_key())?.ok_or(SignerError::Missing)?;
        if stored.public.len() != ring::signature::ED25519_PUBLIC_KEY_LEN {
            return Err(SignerError::Damaged(
                "the stored public half has the wrong length".into(),
            ));
        }
        Ok(Self {
            key: stored.public,
            revision: stored.revision,
        })
    }

    pub fn verify(&self, message: &[u8], signature: &[u8]) -> bool {
        UnparsedPublicKey::new(&ED25519, &self.key)
            .verify(message, signature)
            .is_ok()
    }

    pub fn bytes(&self) -> &[u8] {
        &self.key
    }

    pub fn revision(&self) -> SecretRevision {
        self.revision
    }
}
