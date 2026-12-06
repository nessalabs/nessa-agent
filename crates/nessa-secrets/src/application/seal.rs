use ring::aead::{Aad, LessSafeKey, Nonce, UnboundKey, AES_256_GCM, NONCE_LEN};
use zeroize::Zeroizing;

use super::wrap::{admit, DataKey, KeyWrap, WrapContext, WrapError};
use crate::domain::{ScopeClass, SecretBody, SecretRef};

pub const SEAL_VERSION: &[u8] = b"nessa-secret/v1";

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SealedRow {
    pub class: ScopeClass,
    pub wrapped: Vec<u8>,
    pub nonce: Vec<u8>,
    pub ciphertext: Vec<u8>,
    pub public: Vec<u8>,
}

pub(crate) fn bound(fields: &[&[u8]]) -> Vec<u8> {
    let mut bytes = Vec::new();
    for field in fields {
        bytes.extend_from_slice(&(field.len() as u64).to_be_bytes());
        bytes.extend_from_slice(field);
    }
    bytes
}

fn address(wrap: &dyn KeyWrap, at: &SecretRef, public: &[u8]) -> Vec<u8> {
    bound(&[
        SEAL_VERSION,
        wrap.class().as_str().as_bytes(),
        wrap.principal().as_bytes(),
        at.scope().as_str().as_bytes(),
        at.subject().as_bytes(),
        public,
    ])
}

fn cipher(key: &DataKey) -> Result<LessSafeKey, WrapError> {
    UnboundKey::new(&AES_256_GCM, key.expose())
        .map(LessSafeKey::new)
        .map_err(|_| WrapError::Damaged("a data key the cipher refused".into()))
}

pub(crate) fn encrypt(
    key: &DataKey,
    aad: &[u8],
    plain: &[u8],
) -> Result<(Vec<u8>, Vec<u8>), WrapError> {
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

pub(crate) fn decrypt(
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
        .map_err(|_| WrapError::Damaged("the body was sealed for another address".into()))?
        .len();
    text.truncate(length);
    Ok(text)
}

pub(crate) fn seal(
    wrap: &dyn KeyWrap,
    at: &SecretRef,
    body: &SecretBody,
) -> Result<SealedRow, WrapError> {
    let context = WrapContext::of(at);
    admit(wrap, &context)?;
    let key = DataKey::generate()?;
    let (nonce, ciphertext) = encrypt(&key, &address(wrap, at, &body.public), &body.secret)?;
    Ok(SealedRow {
        class: wrap.class(),
        wrapped: wrap.wrap(&context, &key)?,
        nonce,
        ciphertext,
        public: body.public.clone(),
    })
}

pub(crate) fn open(
    wrap: &dyn KeyWrap,
    at: &SecretRef,
    row: &SealedRow,
) -> Result<SecretBody, WrapError> {
    let context = WrapContext::of(at);
    admit(wrap, &context)?;
    if row.class != wrap.class() {
        return Err(WrapError::Damaged(format!(
            "a {} row was sealed with the {} key",
            at.scope(),
            row.class.as_str()
        )));
    }
    let key = wrap.unwrap(&context, &row.wrapped)?;
    let secret = decrypt(
        &key,
        &address(wrap, at, &row.public),
        &row.nonce,
        &row.ciphertext,
    )?;
    Ok(SecretBody {
        secret,
        public: row.public.clone(),
    })
}
