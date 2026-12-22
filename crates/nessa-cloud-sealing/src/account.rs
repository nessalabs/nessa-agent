use hpke::{kem::X25519HkdfSha256, Deserializable, Kem, Serializable};
use ring::{
    hkdf::{self, HKDF_SHA256},
    signature::{Ed25519KeyPair, KeyPair, UnparsedPublicKey, ED25519},
};
use zeroize::Zeroizing;

use crate::{AccountSecret, SealingProblem, SealingSecret};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Halves {
    pub sealing: [u8; 32],
    pub signing: [u8; 32],
}

pub struct AccountKeys {
    sealing_secret: SealingSecret,
    signer: Ed25519KeyPair,
    halves: Halves,
}

struct Length32;

impl hkdf::KeyType for Length32 {
    fn len(&self) -> usize {
        32
    }
}

pub(crate) fn derive(secret: &[u8], label: &str) -> Result<Zeroizing<[u8; 32]>, SealingProblem> {
    let mut out = Zeroizing::new([0u8; 32]);
    hkdf::Salt::new(HKDF_SHA256, &[])
        .extract(secret)
        .expand(&[label.as_bytes()], Length32)
        .and_then(|key| key.fill(out.as_mut()))
        .map_err(|_| SealingProblem::Malformed)?;
    Ok(out)
}

pub fn public_half(secret: &SealingSecret) -> Result<[u8; 32], SealingProblem> {
    let secret = <X25519HkdfSha256 as Kem>::PrivateKey::from_bytes(secret.expose())
        .map_err(|_| SealingProblem::Malformed)?;
    let mut half = [0u8; 32];
    X25519HkdfSha256::sk_to_pk(&secret).write_exact(&mut half);
    Ok(half)
}

impl AccountKeys {
    pub fn of(secret: &AccountSecret) -> Result<Self, SealingProblem> {
        let sealing_secret =
            SealingSecret::from_bytes(derive(secret.expose(), "nessa-account-sealing/v1")?);
        let seed = derive(secret.expose(), "nessa-account-signing/v1")?;
        let signer = Ed25519KeyPair::from_seed_unchecked(seed.as_ref())
            .map_err(|_| SealingProblem::Malformed)?;
        let mut signing = [0u8; 32];
        signing.copy_from_slice(signer.public_key().as_ref());
        let halves = Halves {
            sealing: public_half(&sealing_secret)?,
            signing,
        };
        Ok(Self {
            sealing_secret,
            signer,
            halves,
        })
    }

    pub fn halves(&self) -> Halves {
        self.halves
    }

    pub fn sealing_secret(&self) -> &SealingSecret {
        &self.sealing_secret
    }

    pub fn sign(&self, statement: &[u8]) -> [u8; 64] {
        let mut out = [0u8; 64];
        out.copy_from_slice(self.signer.sign(statement).as_ref());
        out
    }
}

pub fn signed_by(signing: &[u8; 32], statement: &[u8], signature: &[u8]) -> bool {
    UnparsedPublicKey::new(&ED25519, signing)
        .verify(statement, signature)
        .is_ok()
}
