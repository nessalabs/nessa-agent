use super::CloudFailure;
use nessa_protocol::nessa_cloud::encode_hex;
use ring::signature::{Ed25519KeyPair, KeyPair};
use zeroize::Zeroizing;

/// The phone's Nessa Cloud account key `A_p`: an Ed25519 seed that signs
/// the phone's directory requests, its record and its introductions. The
/// seed stays in zeroizing memory.
pub struct PhoneKey {
    seed: Zeroizing<[u8; 32]>,
    public: [u8; 32],
}

impl PhoneKey {
    /// The key whose seed is `seed`.
    ///
    /// # Errors
    /// [`CloudFailure::Store`] when the seed is not an Ed25519 seed.
    pub fn from_seed(seed: Zeroizing<[u8; 32]>) -> Result<Self, CloudFailure> {
        let pair =
            Ed25519KeyPair::from_seed_unchecked(seed.as_ref()).map_err(|_| CloudFailure::Store)?;
        let public = pair
            .public_key()
            .as_ref()
            .try_into()
            .map_err(|_| CloudFailure::Store)?;
        Ok(Self { seed, public })
    }
    /// The public key.
    pub fn public_key(&self) -> [u8; 32] {
        self.public
    }
    /// The public key in lower hex, as tokens and headers name it.
    pub fn public_hex(&self) -> String {
        encode_hex(&self.public)
    }
    /// The Ed25519 signature over `message`.
    pub fn sign(&self, message: &[u8]) -> [u8; 64] {
        let pair = Ed25519KeyPair::from_seed_unchecked(self.seed.as_ref())
            .expect("a kept seed was accepted when the key was made");
        let mut signature = [0; 64];
        signature.copy_from_slice(pair.sign(message).as_ref());
        signature
    }
    pub(crate) fn seed(&self) -> &[u8; 32] {
        &self.seed
    }
}
