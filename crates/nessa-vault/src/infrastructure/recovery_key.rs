use crate::domain::{Failure, RecoveryCode, RecoveryPublicKey};
use ring::{
    hkdf::{Salt, HKDF_SHA256},
    signature::{Ed25519KeyPair, KeyPair},
};
use zeroize::Zeroizing;

const SEALING_LABEL: &[u8] = b"nessa recovery code v1";
const SIGNING_LABEL: &[u8] = b"nessa recovery code signing v1";

pub struct RecoveryKey {
    secret: Zeroizing<[u8; 32]>,
    pub public_key: RecoveryPublicKey,
}
impl RecoveryKey {
    pub fn of(code: &RecoveryCode) -> Result<Self, Failure> {
        let secret = Self::derived(code, SEALING_LABEL)?;
        let seed = Self::derived(code, SIGNING_LABEL)?;
        let signing =
            Ed25519KeyPair::from_seed_unchecked(&*seed).map_err(|_| Failure::Unavailable)?;
        let public_key = RecoveryPublicKey {
            sealing: super::hpke::public_key(&secret),
            approver: signing
                .public_key()
                .as_ref()
                .try_into()
                .map_err(|_| Failure::Unavailable)?,
        };
        Ok(Self { secret, public_key })
    }
    fn derived(code: &RecoveryCode, label: &[u8]) -> Result<Zeroizing<[u8; 32]>, Failure> {
        let mut derived = Zeroizing::new([0; 32]);
        Salt::new(HKDF_SHA256, &[])
            .extract(code.bytes())
            .expand(&[label], HKDF_SHA256)
            .and_then(|material| material.fill(derived.as_mut()))
            .map_err(|_| Failure::Unavailable)?;
        Ok(derived)
    }
    pub fn private_key(&self) -> &[u8; 32] {
        &self.secret
    }
    pub fn open(&self, info: &[u8], aad: &[u8], sealed: &[u8]) -> Option<Zeroizing<Vec<u8>>> {
        let (ephemeral, ciphertext) = sealed.split_first_chunk::<32>()?;
        super::hpke::open(ephemeral, &self.secret, info, aad, ciphertext).ok()
    }
}
