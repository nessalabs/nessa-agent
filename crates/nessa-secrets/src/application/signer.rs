use std::fmt;

use nessa_deployment_core::Epoch;
use ring::{
    rand::SystemRandom,
    signature::{Ed25519KeyPair, KeyPair, UnparsedPublicKey, ED25519, ED25519_PUBLIC_KEY_LEN},
};

use super::{
    rotating::ROTATING_SIGNER_SUBJECT,
    store::{SecretError, SecretReader, SecretStore},
    wrap::{bound, WrapError},
};
use crate::domain::{SecretApplied, SecretBody, SecretRef, SecretRevision, SecretScope};

pub const SIGNER_SUBJECT: &str = "deployment-signer";
pub const SIGNER_PUBLIC_SUBJECT: &str = "deployment-signer-public";
pub const PRIVATE_SUBJECTS: [&str; 2] = [SIGNER_SUBJECT, ROTATING_SIGNER_SUBJECT];
pub const SIGNATURE_LEN: usize = 64;
pub const PUBLIC_KEY_LEN: usize = ED25519_PUBLIC_KEY_LEN;

pub type Signature = [u8; SIGNATURE_LEN];

const ATTEMPTS: usize = 4;

fn fixed(subject: &str) -> SecretRef {
    SecretRef::new(SecretScope::Deployment, subject)
        .unwrap_or_else(|error| unreachable!("the signer subjects are fixed: {error}"))
}

pub fn signer_key() -> SecretRef {
    fixed(SIGNER_SUBJECT)
}

pub fn signer_public_key() -> SecretRef {
    fixed(SIGNER_PUBLIC_SUBJECT)
}

pub(crate) fn reserved(at: &SecretRef) -> bool {
    private(at) || *at == signer_public_key()
}

pub(crate) fn private(at: &SecretRef) -> bool {
    at.scope() == SecretScope::Deployment && PRIVATE_SUBJECTS.contains(&at.subject())
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct SigningDomain(&'static [u8]);

impl SigningDomain {
    pub const fn new(domain: &'static [u8]) -> Self {
        assert!(!domain.is_empty(), "a signing domain names its protocol");
        Self(domain)
    }

    pub fn as_bytes(self) -> &'static [u8] {
        self.0
    }

    pub(crate) fn message(self, body: &[u8]) -> Vec<u8> {
        bound(&[self.0, body])
    }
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
        match error {
            SecretError::Corrupt(_) | SecretError::Wrap(WrapError::Damaged(_)) => {
                Self::Damaged(error.to_string())
            }
            other => Self::Store(other),
        }
    }
}

pub struct DeploymentSigner {
    key: Ed25519KeyPair,
}

pub(super) fn parsed_key(pkcs8: &[u8]) -> Result<Ed25519KeyPair, SignerError> {
    Ed25519KeyPair::from_pkcs8(pkcs8)
        .map_err(|_| SignerError::Damaged("the stored key did not parse".into()))
}

fn parsed(body: &SecretBody) -> Result<Ed25519KeyPair, SignerError> {
    parsed_key(body.expose())
}

pub(super) fn made() -> Result<SecretBody, SignerError> {
    Ed25519KeyPair::generate_pkcs8(&SystemRandom::new())
        .map(|document| SecretBody::new(document.as_ref()))
        .map_err(|_| SignerError::Damaged("no key could be made".into()))
}

pub(super) fn made_once<T>(
    store: &SecretStore,
    epoch: Epoch,
    at: &SecretRef,
    make: impl Fn() -> Result<SecretBody, SignerError>,
    open: impl Fn(&SecretBody) -> Result<T, SignerError>,
) -> Result<T, SignerError> {
    for _ in 0..ATTEMPTS {
        if let Some(stored) = store.sealed(at)? {
            return open(&stored.body);
        }
        let body = make()?;
        match store.create_or_replace(epoch, at, SecretRevision::ABSENT, &body)? {
            SecretApplied::Applied(_) => return open(&body),
            SecretApplied::Stale(_) => {}
            SecretApplied::Deposed => return Err(SignerError::Deposed),
        }
    }
    Err(SignerError::Contended)
}

fn publish(store: &SecretStore, epoch: Epoch, public: &[u8]) -> Result<(), SignerError> {
    let at = signer_public_key();
    for _ in 0..ATTEMPTS {
        let expected = match store.load(&at) {
            Ok(Some(stored)) if stored.body.expose() == public => return Ok(()),
            Ok(Some(stored)) => stored.revision,
            Ok(None) => SecretRevision::ABSENT,
            Err(SecretError::Wrap(WrapError::Damaged(_))) => store.revision(&at)?,
            Err(error) => return Err(error.into()),
        };
        match store.create_or_replace(epoch, &at, expected, &SecretBody::new(public))? {
            SecretApplied::Applied(_) => return Ok(()),
            SecretApplied::Stale(_) => {}
            SecretApplied::Deposed => return Err(SignerError::Deposed),
        }
    }
    Err(SignerError::Contended)
}

impl DeploymentSigner {
    pub fn ensure(store: &SecretStore, epoch: Epoch) -> Result<Self, SignerError> {
        let key = made_once(store, epoch, &signer_key(), made, parsed)?;
        publish(store, epoch, key.public_key().as_ref())?;
        Ok(Self { key })
    }

    pub fn sign(&self, domain: SigningDomain, body: &[u8]) -> Vec<u8> {
        self.key.sign(&domain.message(body)).as_ref().to_vec()
    }

    pub fn public(&self) -> SignerPublic {
        SignerPublic {
            key: self.key.public_key().as_ref().to_vec(),
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SignerPublic {
    key: Vec<u8>,
}

impl SignerPublic {
    pub fn from_bytes(key: &[u8]) -> Result<Self, SignerError> {
        if key.len() != PUBLIC_KEY_LEN {
            return Err(SignerError::Damaged(
                "a public key has the wrong length".into(),
            ));
        }
        Ok(Self { key: key.to_vec() })
    }

    pub fn read(reader: &SecretReader) -> Result<Self, SignerError> {
        let stored = reader
            .load(&signer_public_key())?
            .ok_or(SignerError::Missing)?;
        if stored.body.expose().len() != PUBLIC_KEY_LEN {
            return Err(SignerError::Damaged(
                "the stored public key has the wrong length".into(),
            ));
        }
        Ok(Self {
            key: stored.body.expose().to_vec(),
        })
    }

    pub fn verify(&self, domain: SigningDomain, body: &[u8], signature: &[u8]) -> bool {
        UnparsedPublicKey::new(&ED25519, &self.key)
            .verify(&domain.message(body), signature)
            .is_ok()
    }

    pub fn bytes(&self) -> &[u8] {
        &self.key
    }
}
