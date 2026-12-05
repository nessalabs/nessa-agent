use ring::{
    rand::SystemRandom,
    signature::{Ed25519KeyPair, KeyPair, UnparsedPublicKey, ED25519},
};

use crate::application::{RunnerTokenSigner, SignError};

pub struct MemoryRunnerTokenSigner {
    key: Ed25519KeyPair,
}

impl MemoryRunnerTokenSigner {
    pub fn generate() -> Result<Self, SignError> {
        let document = Ed25519KeyPair::generate_pkcs8(&SystemRandom::new())
            .map_err(|_| SignError("no Ed25519 key could be generated".to_owned()))?;
        let key = Ed25519KeyPair::from_pkcs8(document.as_ref())
            .map_err(|_| SignError("the generated Ed25519 key did not parse".to_owned()))?;
        Ok(Self { key })
    }
}

impl RunnerTokenSigner for MemoryRunnerTokenSigner {
    fn sign(&self, bytes: &[u8]) -> Result<Vec<u8>, SignError> {
        Ok(self.key.sign(bytes).as_ref().to_vec())
    }

    fn verify(&self, bytes: &[u8], signature: &[u8]) -> bool {
        UnparsedPublicKey::new(&ED25519, self.key.public_key().as_ref())
            .verify(bytes, signature)
            .is_ok()
    }
}
