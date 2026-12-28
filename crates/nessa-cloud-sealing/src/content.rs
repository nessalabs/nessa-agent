use nessa_cloud_contract::KeyRef;
use ring::aead::{Aad, LessSafeKey, Nonce, UnboundKey, AES_256_GCM, NONCE_LEN};
use zeroize::Zeroizing;

use crate::{bound, ArtifactSecret, Entropy, Field, SealingProblem};

pub const CONTENT_OVERHEAD: usize = NONCE_LEN + 16;

fn cipher(key: &[u8; 32]) -> Result<LessSafeKey, SealingProblem> {
    UnboundKey::new(&AES_256_GCM, key)
        .map(LessSafeKey::new)
        .map_err(|_| SealingProblem::Malformed)
}

pub(crate) fn encrypt(
    entropy: &dyn Entropy,
    key: &[u8; 32],
    additional: &[u8],
    plain: &[u8],
) -> Result<Vec<u8>, SealingProblem> {
    let mut nonce = [0u8; NONCE_LEN];
    entropy.fill(&mut nonce)?;
    let mut out = Vec::with_capacity(plain.len() + CONTENT_OVERHEAD);
    out.extend_from_slice(&nonce);
    out.extend_from_slice(plain);
    let tag = cipher(key)?
        .seal_in_place_separate_tag(
            Nonce::assume_unique_for_key(nonce),
            Aad::from(additional),
            &mut out[NONCE_LEN..],
        )
        .map_err(|_| SealingProblem::Malformed)?;
    out.extend_from_slice(tag.as_ref());
    Ok(out)
}

pub(crate) fn decrypt(
    key: &[u8; 32],
    additional: &[u8],
    sealed: &[u8],
) -> Result<Zeroizing<Vec<u8>>, SealingProblem> {
    let (nonce, sealed) = sealed
        .split_first_chunk::<NONCE_LEN>()
        .ok_or(SealingProblem::Malformed)?;
    let mut held = Zeroizing::new(sealed.to_vec());
    let length = cipher(key)?
        .open_in_place(
            Nonce::assume_unique_for_key(*nonce),
            Aad::from(additional),
            &mut held,
        )
        .map_err(|_| SealingProblem::CannotOpen)?
        .len();
    held.truncate(length);
    Ok(held)
}

fn additional(key: &KeyRef, fields: &[Field<'_>]) -> Vec<u8> {
    let mut all = vec![
        Field::Text("nessa-seal/v1"),
        Field::Text(&key.key),
        Field::Number(key.version.into()),
    ];
    all.extend_from_slice(fields);
    bound(&all)
}

pub fn seal_content(
    entropy: &dyn Entropy,
    secret: &ArtifactSecret,
    key: &KeyRef,
    fields: &[Field<'_>],
    plain: &[u8],
) -> Result<Vec<u8>, SealingProblem> {
    encrypt(entropy, secret.expose(), &additional(key, fields), plain)
}

pub fn open_content(
    secret: &ArtifactSecret,
    key: &KeyRef,
    fields: &[Field<'_>],
    sealed: &[u8],
) -> Result<Zeroizing<Vec<u8>>, SealingProblem> {
    decrypt(secret.expose(), &additional(key, fields), sealed)
}
