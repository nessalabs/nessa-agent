use ring::aead::{Aad, LessSafeKey, Nonce, UnboundKey, AES_256_GCM, NONCE_LEN};
use zeroize::Zeroizing;

use super::wrap::{bound, DataKey, KeyWraps, WrapError};
use crate::domain::{SecretBody, SecretRef};

pub const SEAL_VERSION: &[u8] = b"nessa-secret/v1";

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SealedRow {
    pub wrapped: Vec<u8>,
    pub nonce: Vec<u8>,
    pub ciphertext: Vec<u8>,
}

fn cipher(key: &DataKey) -> Result<LessSafeKey, WrapError> {
    UnboundKey::new(&AES_256_GCM, key.expose())
        .map(LessSafeKey::new)
        .map_err(|_| WrapError::Damaged("a data key the cipher refused".into()))
}

pub fn encrypt(key: &DataKey, aad: &[u8], plain: &[u8]) -> Result<(Vec<u8>, Vec<u8>), WrapError> {
    let mut nonce = [0u8; NONCE_LEN];
    getrandom::fill(&mut nonce).map_err(|error| WrapError::Unavailable(error.to_string()))?;
    let mut text = plain.to_vec();
    cipher(key)?
        .seal_in_place_append_tag(
            Nonce::assume_unique_for_key(nonce),
            Aad::from(aad),
            &mut text,
        )
        .map_err(|_| WrapError::Unavailable("the cipher did not seal".into()))?;
    Ok((nonce.to_vec(), text))
}

pub fn decrypt(
    key: &DataKey,
    aad: &[u8],
    nonce: &[u8],
    ciphertext: &[u8],
) -> Result<Zeroizing<Vec<u8>>, WrapError> {
    let nonce = Nonce::try_assume_unique_for_key(nonce)
        .map_err(|_| WrapError::Damaged("a nonce of the wrong length".into()))?;
    let mut text = Zeroizing::new(ciphertext.to_vec());
    let length = cipher(key)?
        .open_in_place(nonce, Aad::from(aad), text.as_mut_slice())
        .map_err(|_| WrapError::Damaged("it was sealed for another address".into()))?
        .len();
    text.truncate(length);
    Ok(text)
}

pub(crate) fn seal(
    wraps: &KeyWraps,
    at: &SecretRef,
    body: &SecretBody,
) -> Result<SealedRow, WrapError> {
    let (context, wrap) = wraps.of(at);
    let key = DataKey::generate()?;
    let aad = bound(&[SEAL_VERSION, &context.bound()]);
    let (nonce, ciphertext) = encrypt(&key, &aad, body.expose())?;
    Ok(SealedRow {
        wrapped: wrap.wrap(&context, &key)?,
        nonce,
        ciphertext,
    })
}

pub(crate) fn open(
    wraps: &KeyWraps,
    at: &SecretRef,
    row: &SealedRow,
) -> Result<SecretBody, WrapError> {
    let (context, wrap) = wraps.of(at);
    let key = wrap.unwrap(&context, &row.wrapped)?;
    let aad = bound(&[SEAL_VERSION, &context.bound()]);
    decrypt(&key, &aad, &row.nonce, &row.ciphertext).map(SecretBody::from)
}
