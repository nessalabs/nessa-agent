#![doc = include_str!("../README.md")]
#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_types))]
use std::convert::Infallible;

use hpke::{
    aead::ChaCha20Poly1305,
    kdf::HkdfSha256,
    kem::X25519HkdfSha256,
    rand_core::{TryCryptoRng, TryRng},
    single_shot_open, single_shot_seal_with_rng, Deserializable, Kem, OpModeR, OpModeS,
    Serializable,
};
use zeroize::Zeroizing;

type PrivateKey = <X25519HkdfSha256 as Kem>::PrivateKey;
type PublicKey = <X25519HkdfSha256 as Kem>::PublicKey;
type EncappedKey = <X25519HkdfSha256 as Kem>::EncappedKey;

pub const OVERHEAD: usize = 32 + 16;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HpkeError;

struct Given<'a> {
    left: &'a [u8],
    short: bool,
}

impl TryRng for Given<'_> {
    type Error = Infallible;

    fn try_next_u32(&mut self) -> Result<u32, Infallible> {
        let mut bytes = [0; 4];
        self.try_fill_bytes(&mut bytes)?;
        Ok(u32::from_le_bytes(bytes))
    }

    fn try_next_u64(&mut self) -> Result<u64, Infallible> {
        let mut bytes = [0; 8];
        self.try_fill_bytes(&mut bytes)?;
        Ok(u64::from_le_bytes(bytes))
    }

    fn try_fill_bytes(&mut self, bytes: &mut [u8]) -> Result<(), Infallible> {
        match self.left.split_at_checked(bytes.len()) {
            Some((given, left)) => {
                bytes.copy_from_slice(given);
                self.left = left;
            }
            None => self.short = true,
        }
        Ok(())
    }
}

impl TryCryptoRng for Given<'_> {}

pub fn public_key(secret: &[u8; 32]) -> [u8; 32] {
    let secret = PrivateKey::from_bytes(secret).expect("an X25519 private key is any 32 bytes");
    X25519HkdfSha256::sk_to_pk(&secret).to_bytes().into()
}

pub fn open(
    encapped_key: &[u8; 32],
    recipient_secret: &[u8; 32],
    info: &[u8],
    aad: &[u8],
    ciphertext_and_tag: &[u8],
) -> Result<Zeroizing<Vec<u8>>, HpkeError> {
    let secret = PrivateKey::from_bytes(recipient_secret).map_err(|_| HpkeError)?;
    let encapped = EncappedKey::from_bytes(encapped_key).map_err(|_| HpkeError)?;
    single_shot_open::<ChaCha20Poly1305, HkdfSha256, X25519HkdfSha256>(
        &OpModeR::Base,
        &secret,
        &encapped,
        info,
        ciphertext_and_tag,
        aad,
    )
    .map(Zeroizing::new)
    .map_err(|_| HpkeError)
}

pub fn seal(
    entropy: &[u8; 32],
    recipient_public: &[u8; 32],
    info: &[u8],
    aad: &[u8],
    plaintext: &[u8],
) -> Result<Vec<u8>, HpkeError> {
    let recipient = PublicKey::from_bytes(recipient_public).map_err(|_| HpkeError)?;
    let mut given = Given {
        left: entropy,
        short: false,
    };
    let (encapped, ciphertext) = single_shot_seal_with_rng::<
        ChaCha20Poly1305,
        HkdfSha256,
        X25519HkdfSha256,
    >(&OpModeS::Base, &recipient, info, plaintext, aad, &mut given)
    .map_err(|_| HpkeError)?;
    if given.short {
        return Err(HpkeError);
    }
    let mut sealed = Vec::with_capacity(plaintext.len() + OVERHEAD);
    sealed.extend_from_slice(&encapped.to_bytes());
    sealed.extend_from_slice(&ciphertext);
    Ok(sealed)
}
