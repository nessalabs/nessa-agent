use hpke::{
    aead::AesGcm256, kdf::HkdfSha256, kem::X25519HkdfSha256, single_shot_open, Deserializable,
    HpkeError, Kem, OpModeR, OpModeS, Serializable,
};
use nessa_cloud_contract::KeyRef;
use zeroize::Zeroizing;

use crate::{
    bound, from_text, secrets::fill, to_text, AccountSecret, ArtifactSecret, Field, SealingProblem,
    SealingSecret,
};

const KEY_LOCK: &[u8] = b"nessa-key-lock/v1";
const SENT_BYTES: usize = 32;

fn randomness_is_available() -> Result<(), SealingProblem> {
    fill(&mut [0u8; 32])
}

fn lock(plain: &[u8; 32], sealing: &[u8; 32], additional: &[u8]) -> Result<String, SealingProblem> {
    randomness_is_available()?;
    let to = <X25519HkdfSha256 as Kem>::PublicKey::from_bytes(sealing)
        .map_err(|_| SealingProblem::UnusableKey)?;
    let (sent, locked) = hpke::single_shot_seal::<AesGcm256, HkdfSha256, X25519HkdfSha256>(
        &OpModeS::Base,
        &to,
        KEY_LOCK,
        plain,
        additional,
    )
    .map_err(|_| SealingProblem::UnusableKey)?;
    let mut out = sent.to_bytes().to_vec();
    out.extend_from_slice(&locked);
    Ok(to_text(&out))
}

fn unlock(
    secret: &SealingSecret,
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
        KEY_LOCK,
        sealed,
        additional,
    )
    .map(Zeroizing::new)
    .map_err(|problem: HpkeError| match problem {
        HpkeError::IncorrectInputLength(..) => SealingProblem::Malformed,
        _ => SealingProblem::CannotOpen,
    })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AccountSecretFor<'a> {
    Device(&'a str),
    Recovery,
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
            AccountSecretFor::Newest(newest) => {
                fields.extend([Field::Text("newest"), Field::Number(newest.into())]);
            }
        }
        bound(&fields)
    }
}

pub fn lock_account_secret(
    secret: &AccountSecret,
    lock_for: AccountSecretLock<'_>,
    sealing: &[u8; 32],
) -> Result<String, SealingProblem> {
    lock(secret.expose(), sealing, &lock_for.additional())
}

pub fn open_account_secret(
    with: &SealingSecret,
    lock_for: AccountSecretLock<'_>,
    locked: &str,
) -> Result<AccountSecret, SealingProblem> {
    AccountSecret::read(&unlock(with, &lock_for.additional(), locked)?)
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
    secret: &ArtifactSecret,
    lock_for: ArtifactKeyLock<'_>,
    sealing: &[u8; 32],
) -> Result<String, SealingProblem> {
    lock(secret.expose(), sealing, &lock_for.additional())
}

pub fn open_artifact_key(
    with: &SealingSecret,
    lock_for: ArtifactKeyLock<'_>,
    locked: &str,
) -> Result<ArtifactSecret, SealingProblem> {
    ArtifactSecret::read(&unlock(with, &lock_for.additional(), locked)?)
}
