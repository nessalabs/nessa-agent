#![doc = include_str!("../README.md")]
use ring::{
    aead::{Aad, LessSafeKey, Nonce, UnboundKey, CHACHA20_POLY1305},
    hkdf::{self, KeyType, HKDF_SHA256},
};
use x25519_dalek::{PublicKey, StaticSecret};
use zeroize::Zeroizing;

/// Bytes a sealed value is longer than what was sealed.
pub const OVERHEAD: usize = 32 + 16;

const KEM_SUITE_ID: &[u8] = b"KEM\x00\x20";
const HPKE_SUITE_ID: &[u8] = b"HPKE\x00\x20\x00\x01\x00\x03";
const HPKE_VERSION: &[u8] = b"HPKE-v1";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HpkeError;

/// The public half of a private key.
pub fn public_key(secret: &[u8; 32]) -> [u8; 32] {
    PublicKey::from(&StaticSecret::from(*secret)).to_bytes()
}

#[derive(Clone, Copy)]
struct HkdfLen(usize);

impl KeyType for HkdfLen {
    fn len(&self) -> usize {
        self.0
    }
}

fn labeled_extract(suite_id: &[u8], salt: &[u8], label: &[u8], ikm: &[u8]) -> hkdf::Prk {
    let hkdf_salt = hkdf::Salt::new(HKDF_SHA256, salt);
    let mut labeled_ikm = Zeroizing::new(Vec::with_capacity(
        HPKE_VERSION.len() + suite_id.len() + label.len() + ikm.len(),
    ));
    labeled_ikm.extend_from_slice(HPKE_VERSION);
    labeled_ikm.extend_from_slice(suite_id);
    labeled_ikm.extend_from_slice(label);
    labeled_ikm.extend_from_slice(ikm);
    hkdf_salt.extract(&labeled_ikm)
}

fn labeled_expand(
    suite_id: &[u8],
    prk: &hkdf::Prk,
    label: &[u8],
    info: &[u8],
    out_len: usize,
) -> Result<Zeroizing<Vec<u8>>, ()> {
    let len_u16 = u16::try_from(out_len).map_err(|_| ())?;
    let mut labeled_info =
        Vec::with_capacity(2 + HPKE_VERSION.len() + suite_id.len() + label.len() + info.len());
    labeled_info.extend_from_slice(&len_u16.to_be_bytes());
    labeled_info.extend_from_slice(HPKE_VERSION);
    labeled_info.extend_from_slice(suite_id);
    labeled_info.extend_from_slice(label);
    labeled_info.extend_from_slice(info);
    let info_slices = [labeled_info.as_slice()];
    let okm = prk.expand(&info_slices, HkdfLen(out_len)).map_err(|_| ())?;
    let mut out = Zeroizing::new(vec![0u8; out_len]);
    okm.fill(&mut out).map_err(|_| ())?;
    Ok(out)
}

fn dhkem_extract_and_expand(
    dh: &[u8; 32],
    kem_context: &[u8; 64],
) -> Result<Zeroizing<Vec<u8>>, ()> {
    let eae_prk = labeled_extract(KEM_SUITE_ID, b"", b"eae_prk", dh);
    labeled_expand(KEM_SUITE_ID, &eae_prk, b"shared_secret", kem_context, 32)
}

fn hpke_base_key_and_nonce(
    shared_secret: &[u8],
    info: &[u8],
) -> Result<(LessSafeKey, [u8; 12]), ()> {
    let psk_id_prk_bytes =
        hkdf_extract_raw(b"", &build_labeled_ikm(HPKE_SUITE_ID, b"psk_id_hash", b""));
    let info_hash_bytes =
        hkdf_extract_raw(b"", &build_labeled_ikm(HPKE_SUITE_ID, b"info_hash", info));

    let mut ks_context = [0u8; 65];
    ks_context[0] = 0x00;
    ks_context[1..33].copy_from_slice(&psk_id_prk_bytes);
    ks_context[33..65].copy_from_slice(&info_hash_bytes);

    let secret_prk = labeled_extract(HPKE_SUITE_ID, shared_secret, b"secret", b"");
    let key_bytes = labeled_expand(HPKE_SUITE_ID, &secret_prk, b"key", &ks_context, 32)?;
    let nonce_vec = labeled_expand(HPKE_SUITE_ID, &secret_prk, b"base_nonce", &ks_context, 12)?;

    let unbound = UnboundKey::new(&CHACHA20_POLY1305, &key_bytes).map_err(|_| ())?;
    let mut base_nonce = [0u8; 12];
    base_nonce.copy_from_slice(&nonce_vec);
    Ok((LessSafeKey::new(unbound), base_nonce))
}

fn build_labeled_ikm(suite_id: &[u8], label: &[u8], ikm: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(HPKE_VERSION.len() + suite_id.len() + label.len() + ikm.len());
    out.extend_from_slice(HPKE_VERSION);
    out.extend_from_slice(suite_id);
    out.extend_from_slice(label);
    out.extend_from_slice(ikm);
    out
}

fn hkdf_extract_raw(salt: &[u8], ikm: &[u8]) -> [u8; 32] {
    let key_bytes = if salt.is_empty() {
        &[0u8; 32][..]
    } else {
        salt
    };
    let hmac_key = ring::hmac::Key::new(ring::hmac::HMAC_SHA256, key_bytes);
    let tag = ring::hmac::sign(&hmac_key, ikm);
    let mut out = [0u8; 32];
    out.copy_from_slice(tag.as_ref());
    out
}

pub fn open(
    encapped_pk_bytes: &[u8; 32],
    recipient_sk_bytes: &[u8; 32],
    info: &[u8],
    aad: &[u8],
    ciphertext_and_tag: &[u8],
) -> Result<Zeroizing<Vec<u8>>, HpkeError> {
    if ciphertext_and_tag.len() < 16 {
        return Err(HpkeError);
    }
    let recipient_sk = StaticSecret::from(*recipient_sk_bytes);
    let recipient_pk = PublicKey::from(&recipient_sk);
    let encapped_pk = PublicKey::from(*encapped_pk_bytes);
    let dh = Zeroizing::new(recipient_sk.diffie_hellman(&encapped_pk).to_bytes());
    if dh.iter().all(|&b| b == 0) {
        return Err(HpkeError);
    }
    let mut kem_context = [0u8; 64];
    kem_context[..32].copy_from_slice(encapped_pk_bytes);
    kem_context[32..].copy_from_slice(recipient_pk.as_bytes());
    let shared_secret = dhkem_extract_and_expand(&dh, &kem_context).map_err(|()| HpkeError)?;
    let (aead_key, base_nonce) =
        hpke_base_key_and_nonce(&shared_secret, info).map_err(|()| HpkeError)?;
    let mut buffer = Zeroizing::new(ciphertext_and_tag.to_vec());
    let opened_len = aead_key
        .open_in_place(
            Nonce::assume_unique_for_key(base_nonce),
            Aad::from(aad),
            &mut buffer,
        )
        .map_err(|_| HpkeError)?
        .len();
    buffer.truncate(opened_len);
    Ok(buffer)
}

pub fn seal(
    ephemeral_sk_bytes: &[u8; 32],
    recipient_pk_bytes: &[u8; 32],
    info: &[u8],
    aad: &[u8],
    plaintext: &[u8],
) -> Result<Vec<u8>, HpkeError> {
    let ephemeral_sk = StaticSecret::from(*ephemeral_sk_bytes);
    let encapped_pk = PublicKey::from(&ephemeral_sk);
    let recipient_pk = PublicKey::from(*recipient_pk_bytes);
    let dh = Zeroizing::new(ephemeral_sk.diffie_hellman(&recipient_pk).to_bytes());
    if dh.iter().all(|&b| b == 0) {
        return Err(HpkeError);
    }
    let mut kem_context = [0u8; 64];
    kem_context[..32].copy_from_slice(encapped_pk.as_bytes());
    kem_context[32..].copy_from_slice(recipient_pk_bytes);
    let shared_secret = dhkem_extract_and_expand(&dh, &kem_context).map_err(|()| HpkeError)?;
    let (aead_key, base_nonce) =
        hpke_base_key_and_nonce(&shared_secret, info).map_err(|()| HpkeError)?;
    let mut ciphertext = plaintext.to_vec();
    aead_key
        .seal_in_place_append_tag(
            Nonce::assume_unique_for_key(base_nonce),
            Aad::from(aad),
            &mut ciphertext,
        )
        .map_err(|_| HpkeError)?;
    let mut out = Vec::with_capacity(32 + ciphertext.len());
    out.extend_from_slice(encapped_pk.as_bytes());
    out.extend_from_slice(&ciphertext);
    Ok(out)
}
