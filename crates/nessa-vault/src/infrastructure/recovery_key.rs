use crate::domain::{Failure, RecoveryCode, RecoveryPublicKey};
use ring::hkdf::{Salt, HKDF_SHA256};
use zeroize::Zeroizing;

const KEY_LABEL: &[u8] = b"nessa recovery code v1";

pub struct RecoveryKey {
    secret: Zeroizing<[u8; 32]>,
    pub public_key: RecoveryPublicKey,
}
impl RecoveryKey {
    pub fn of(code: &RecoveryCode) -> Result<Self, Failure> {
        let mut secret = Zeroizing::new([0; 32]);
        Salt::new(HKDF_SHA256, &[])
            .extract(code.bytes())
            .expand(&[KEY_LABEL], HKDF_SHA256)
            .and_then(|material| material.fill(secret.as_mut()))
            .map_err(|_| Failure::Unavailable)?;
        let public_key = RecoveryPublicKey(nessa_hpke::public_key(&secret));
        Ok(Self { secret, public_key })
    }
    pub fn private_key(&self) -> &[u8; 32] {
        &self.secret
    }
    pub fn open(&self, info: &[u8], aad: &[u8], sealed: &[u8]) -> Option<Zeroizing<Vec<u8>>> {
        let (ephemeral, ciphertext) = sealed.split_first_chunk::<32>()?;
        nessa_hpke::open(ephemeral, &self.secret, info, aad, ciphertext).ok()
    }
}
