use std::convert::Infallible;

use hpke::{
    aead::AesGcm256,
    kdf::HkdfSha256,
    kem::X25519HkdfSha256,
    rand_core::{TryCryptoRng, TryRng},
    single_shot_open, single_shot_seal_with_rng, Deserializable, Kem, OpModeR, OpModeS,
    Serializable,
};
use zeroize::Zeroizing;

use crate::{bound, from_text, to_text, Entropy, Field, SealingProblem, SealingSecret};

const KEY_LOCK: &[u8] = b"nessa-key-lock/v1";
const SENT_BYTES: usize = 32;

struct Drawn<'a> {
    entropy: &'a dyn Entropy,
    failed: bool,
}

impl TryRng for Drawn<'_> {
    type Error = Infallible;

    fn try_next_u32(&mut self) -> Result<u32, Infallible> {
        let mut bytes = [0u8; 4];
        self.try_fill_bytes(&mut bytes)?;
        Ok(u32::from_le_bytes(bytes))
    }

    fn try_next_u64(&mut self) -> Result<u64, Infallible> {
        let mut bytes = [0u8; 8];
        self.try_fill_bytes(&mut bytes)?;
        Ok(u64::from_le_bytes(bytes))
    }

    fn try_fill_bytes(&mut self, bytes: &mut [u8]) -> Result<(), Infallible> {
        self.failed |= self.entropy.fill(bytes).is_err();
        Ok(())
    }
}

impl TryCryptoRng for Drawn<'_> {}

pub(crate) fn lock(
    entropy: &dyn Entropy,
    purpose: &[u8],
    plain: &[u8],
    sealing: &[u8; 32],
    additional: &[u8],
) -> Result<String, SealingProblem> {
    let to = <X25519HkdfSha256 as Kem>::PublicKey::from_bytes(sealing)
        .map_err(|_| SealingProblem::UnusableKey)?;
    let mut drawn = Drawn {
        entropy,
        failed: false,
    };
    let (sent, locked) = single_shot_seal_with_rng::<AesGcm256, HkdfSha256, X25519HkdfSha256>(
        &OpModeS::Base,
        &to,
        purpose,
        plain,
        additional,
        &mut drawn,
    )
    .map_err(|_| SealingProblem::UnusableKey)?;
    if drawn.failed {
        return Err(SealingProblem::NoRandomness);
    }
    let mut out = sent.to_bytes().to_vec();
    out.extend_from_slice(&locked);
    Ok(to_text(&out))
}

pub(crate) fn unlock(
    secret: &SealingSecret,
    purpose: &[u8],
    additional: &[u8],
    locked: &str,
) -> Result<Zeroizing<Vec<u8>>, SealingProblem> {
    let locked = from_text(locked)?;
    let (sent, sealed) = locked
        .split_at_checked(SENT_BYTES)
        .ok_or(SealingProblem::Malformed)?;
    let mine = <X25519HkdfSha256 as Kem>::PrivateKey::from_bytes(secret.expose())
        .map_err(|_| SealingProblem::Malformed)?;
    let sent = <X25519HkdfSha256 as Kem>::EncappedKey::from_bytes(sent)
        .map_err(|_| SealingProblem::Malformed)?;
    single_shot_open::<AesGcm256, HkdfSha256, X25519HkdfSha256>(
        &OpModeR::Base,
        &mine,
        &sent,
        purpose,
        sealed,
        additional,
    )
    .map(Zeroizing::new)
    .map_err(|_| SealingProblem::CannotOpen)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SignInLock<'a> {
    pub device: &'a str,
    pub state: &'a str,
}

impl SignInLock<'_> {
    fn additional(&self) -> Vec<u8> {
        bound(&[
            Field::Text("sign_in_answer"),
            Field::Text(self.device),
            Field::Text(self.state),
        ])
    }
}

pub fn lock_sign_in(
    entropy: &dyn Entropy,
    answer: &[u8],
    lock_for: SignInLock<'_>,
    sealing: &[u8; 32],
) -> Result<String, SealingProblem> {
    lock(entropy, KEY_LOCK, answer, sealing, &lock_for.additional())
}

pub fn open_sign_in(
    with: &SealingSecret,
    lock_for: SignInLock<'_>,
    locked: &str,
) -> Result<Zeroizing<Vec<u8>>, SealingProblem> {
    unlock(with, KEY_LOCK, &lock_for.additional(), locked)
}
