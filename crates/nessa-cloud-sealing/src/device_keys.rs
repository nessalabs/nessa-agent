use ed25519_dalek::{Signature, Signer, SigningKey, VerifyingKey};
use hpke::{kem::X25519HkdfSha256, Deserializable, Kem, Serializable};

use crate::{SealingProblem, SealingSecret, SigningSecret};

pub fn public_half(secret: &SealingSecret) -> Result<[u8; 32], SealingProblem> {
    let secret = <X25519HkdfSha256 as Kem>::PrivateKey::from_bytes(secret.expose())
        .map_err(|_| SealingProblem::Malformed)?;
    let mut half = [0u8; 32];
    X25519HkdfSha256::sk_to_pk(&secret).write_exact(&mut half);
    Ok(half)
}

pub fn signing_half(secret: &SigningSecret) -> [u8; 32] {
    SigningKey::from_bytes(secret.expose())
        .verifying_key()
        .to_bytes()
}

pub fn sign_as_device(secret: &SigningSecret, statement: &[u8]) -> [u8; 64] {
    SigningKey::from_bytes(secret.expose())
        .sign(statement)
        .to_bytes()
}

pub fn signed_by(signing: &[u8; 32], statement: &[u8], signature: &[u8]) -> bool {
    let Ok(signature) = Signature::from_slice(signature) else {
        return false;
    };
    VerifyingKey::from_bytes(signing)
        .is_ok_and(|key| key.verify_strict(statement, &signature).is_ok())
}
