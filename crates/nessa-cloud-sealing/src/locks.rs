use std::convert::Infallible;

use hpke::{
    aead::AesGcm256,
    kdf::HkdfSha256,
    kem::X25519HkdfSha256,
    rand_core::{TryCryptoRng, TryRng},
    single_shot_open, single_shot_seal_with_rng, Deserializable, Kem, OpModeR, OpModeS,
    Serializable,
};
use nessa_cloud_contract::KeyRef;
use zeroize::Zeroizing;

use crate::{
    bound, from_text, to_text, AccountSecret, ArtifactSecret, Entropy, Field, SealingProblem,
    SealingSecret,
};

pub(crate) const KEY_LOCK: &[u8] = b"nessa-key-lock/v1";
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

pub fn can_be_locked_for(
    entropy: &dyn Entropy,
    sealing: &[u8; 32],
) -> Result<bool, SealingProblem> {
    match lock(entropy, KEY_LOCK, &[0; 32], sealing, &[]) {
        Ok(_) => Ok(true),
        Err(SealingProblem::UnusableKey) => Ok(false),
        Err(problem) => Err(problem),
    }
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
pub enum AccountSecretFor<'a> {
    Device(&'a str),
    Recovery,
    Nessa,
    Newest(u32),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AccountSecretLock<'a> {
    pub account: &'a str,
    pub version: u32,
    pub holder: AccountSecretFor<'a>,
}

impl AccountSecretLock<'_> {
    fn additional(&self) -> Vec<u8> {
        let mut fields = vec![
            Field::Text("account_secret"),
            Field::Text(self.account),
            Field::Number(self.version.into()),
        ];
        match self.holder {
            AccountSecretFor::Device(device) => {
                fields.extend([Field::Text("device"), Field::Text(device)]);
            }
            AccountSecretFor::Recovery => fields.push(Field::Text("recovery")),
            AccountSecretFor::Nessa => fields.push(Field::Text("nessa")),
            AccountSecretFor::Newest(newest) => {
                fields.extend([Field::Text("newest"), Field::Number(newest.into())]);
            }
        }
        bound(&fields)
    }
}

pub fn lock_account_secret(
    entropy: &dyn Entropy,
    secret: &AccountSecret,
    lock_for: AccountSecretLock<'_>,
    sealing: &[u8; 32],
) -> Result<String, SealingProblem> {
    lock(
        entropy,
        KEY_LOCK,
        secret.expose(),
        sealing,
        &lock_for.additional(),
    )
}

pub fn open_account_secret(
    with: &SealingSecret,
    lock_for: AccountSecretLock<'_>,
    locked: &str,
) -> Result<AccountSecret, SealingProblem> {
    AccountSecret::read(&unlock(with, KEY_LOCK, &lock_for.additional(), locked)?)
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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ArtifactKeyLock<'a> {
    pub key: &'a KeyRef,
    pub owner: &'a str,
    pub account: &'a str,
    pub account_key_version: u32,
}

impl ArtifactKeyLock<'_> {
    fn additional(&self) -> Vec<u8> {
        bound(&[
            Field::Text("artifact_key"),
            Field::Text(self.owner),
            Field::Text(&self.key.key),
            Field::Number(self.key.version.into()),
            Field::Text(self.account),
            Field::Number(self.account_key_version.into()),
        ])
    }
}

pub fn lock_artifact_key(
    entropy: &dyn Entropy,
    secret: &ArtifactSecret,
    lock_for: ArtifactKeyLock<'_>,
    sealing: &[u8; 32],
) -> Result<String, SealingProblem> {
    lock(
        entropy,
        KEY_LOCK,
        secret.expose(),
        sealing,
        &lock_for.additional(),
    )
}

pub fn open_artifact_key(
    with: &SealingSecret,
    lock_for: ArtifactKeyLock<'_>,
    locked: &str,
) -> Result<ArtifactSecret, SealingProblem> {
    ArtifactSecret::read(&unlock(with, KEY_LOCK, &lock_for.additional(), locked)?)
}
