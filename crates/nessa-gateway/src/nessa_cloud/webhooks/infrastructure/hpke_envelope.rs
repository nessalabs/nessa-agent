use std::io::Read;

use ring::{
    aead::{Aad, LessSafeKey, Nonce, UnboundKey, CHACHA20_POLY1305},
    digest::{digest, SHA256},
    hkdf::{self, KeyType, HKDF_SHA256},
};
use serde::{Deserialize, Serialize};
use x25519_dalek::{PublicKey, StaticSecret};
use zeroize::Zeroizing;

use crate::nessa_cloud::domain::{GatewayPublicKey, IssuerPublicKey};
use crate::nessa_cloud::webhooks::application::{
    DecryptedWebhookRequest, EntropyUnavailable, EnvelopeOpenError, ExtractedWebhookTurn,
    HooksKeyMaterial, SealedInboxDelivery, SignatureProblem,
};
use crate::nessa_cloud::webhooks::domain::{
    HookId, HookProvider, HookSigningSecret, InboxKeyPair, InboxKeyRing,
};

use super::signatures::verify_and_extract_delivery;

pub const ENVELOPE_AAD_PREFIX: &[u8] = b"nessa-hooks-v1";
pub const ENVELOPE_INFO: &[u8] = b"nessa-hooks-hpke-v1";
pub const MAX_DECOMPRESSED_ENVELOPE_BYTES: usize = 2 * 1024 * 1024 + 36 * 1024;

const KEM_SUITE_ID: &[u8] = b"KEM\x00\x20";
const HPKE_SUITE_ID: &[u8] = b"HPKE\x00\x20\x00\x01\x00\x03";
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HpkeCryptoError;

#[derive(Clone, Copy, Debug)]
pub struct EnvelopeAadInput<'a> {
    pub gateway_key: &'a [u8; 32],
    pub key_id: &'a [u8; 8],
    pub hook_id: &'a str,
    pub seq: u64,
    pub received_at: u64,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
pub struct SealedRequestEnvelope {
    pub method: String,
    pub path: String,
    pub headers: Vec<(String, Vec<u8>)>,
    pub body: Vec<u8>,
}

pub fn compute_key_id(inbox_pk: &[u8; 32]) -> [u8; 8] {
    let hash = digest(&SHA256, inbox_pk);
    let mut out = [0u8; 8];
    out.copy_from_slice(&hash.as_ref()[..8]);
    out
}

pub fn build_envelope_aad(
    gateway_key: &[u8; 32],
    key_id: &[u8; 8],
    hook_id: &str,
    seq: u64,
    received_at: u64,
) -> Vec<u8> {
    let hook_bytes = hook_id.as_bytes();
    let hook_len = u16::try_from(hook_bytes.len()).expect("hook_id length fits in u16");
    let mut aad =
        Vec::with_capacity(ENVELOPE_AAD_PREFIX.len() + 32 + 8 + 2 + hook_bytes.len() + 8 + 8);
    aad.extend_from_slice(ENVELOPE_AAD_PREFIX);
    aad.extend_from_slice(gateway_key);
    aad.extend_from_slice(key_id);
    aad.extend_from_slice(&hook_len.to_be_bytes());
    aad.extend_from_slice(hook_bytes);
    aad.extend_from_slice(&seq.to_be_bytes());
    aad.extend_from_slice(&received_at.to_be_bytes());
    aad
}

const HPKE_VERSION: &[u8] = b"HPKE-v1";

pub fn generate_x25519_inbox_keypair(now_seconds: u64) -> Result<InboxKeyPair, EntropyUnavailable> {
    let mut seed = Zeroizing::new([0u8; 32]);
    getrandom::fill(seed.as_mut()).map_err(|_| EntropyUnavailable)?;
    Ok(inbox_keypair_from_secret_bytes(*seed, now_seconds))
}

pub fn inbox_keypair_from_secret_bytes(secret_bytes: [u8; 32], now_seconds: u64) -> InboxKeyPair {
    let secret = StaticSecret::from(secret_bytes);
    let public = PublicKey::from(&secret);
    let pk_bytes = public.to_bytes();
    let key_id = compute_key_id(&pk_bytes);
    InboxKeyPair::new(secret.to_bytes(), pk_bytes, key_id, now_seconds)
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

pub fn open_hpke_raw(
    encapped_pk_bytes: &[u8; 32],
    recipient_sk_bytes: &[u8; 32],
    info: &[u8],
    aad: &[u8],
    ciphertext_and_tag: &[u8],
) -> Result<Zeroizing<Vec<u8>>, HpkeCryptoError> {
    if ciphertext_and_tag.len() < 16 {
        return Err(HpkeCryptoError);
    }
    let recipient_sk = StaticSecret::from(*recipient_sk_bytes);
    let recipient_pk = PublicKey::from(&recipient_sk);
    let encapped_pk = PublicKey::from(*encapped_pk_bytes);
    let dh = Zeroizing::new(recipient_sk.diffie_hellman(&encapped_pk).to_bytes());
    if dh.iter().all(|&b| b == 0) {
        return Err(HpkeCryptoError);
    }
    let mut kem_context = [0u8; 64];
    kem_context[..32].copy_from_slice(encapped_pk_bytes);
    kem_context[32..].copy_from_slice(recipient_pk.as_bytes());
    let shared_secret =
        dhkem_extract_and_expand(&dh, &kem_context).map_err(|()| HpkeCryptoError)?;
    let (aead_key, base_nonce) =
        hpke_base_key_and_nonce(&shared_secret, info).map_err(|()| HpkeCryptoError)?;
    let mut buffer = Zeroizing::new(ciphertext_and_tag.to_vec());
    let opened_len = aead_key
        .open_in_place(
            Nonce::assume_unique_for_key(base_nonce),
            Aad::from(aad),
            &mut buffer,
        )
        .map_err(|_| HpkeCryptoError)?
        .len();
    buffer.truncate(opened_len);
    Ok(buffer)
}

pub fn seal_hpke_raw_with_ephemeral(
    ephemeral_sk_bytes: &[u8; 32],
    recipient_pk_bytes: &[u8; 32],
    info: &[u8],
    aad: &[u8],
    plaintext: &[u8],
) -> Result<Vec<u8>, HpkeCryptoError> {
    let ephemeral_sk = StaticSecret::from(*ephemeral_sk_bytes);
    let encapped_pk = PublicKey::from(&ephemeral_sk);
    let recipient_pk = PublicKey::from(*recipient_pk_bytes);
    let dh = Zeroizing::new(ephemeral_sk.diffie_hellman(&recipient_pk).to_bytes());
    if dh.iter().all(|&b| b == 0) {
        return Err(HpkeCryptoError);
    }
    let mut kem_context = [0u8; 64];
    kem_context[..32].copy_from_slice(encapped_pk.as_bytes());
    kem_context[32..].copy_from_slice(recipient_pk_bytes);
    let shared_secret =
        dhkem_extract_and_expand(&dh, &kem_context).map_err(|()| HpkeCryptoError)?;
    let (aead_key, base_nonce) =
        hpke_base_key_and_nonce(&shared_secret, info).map_err(|()| HpkeCryptoError)?;
    let mut ciphertext = plaintext.to_vec();
    aead_key
        .seal_in_place_append_tag(
            Nonce::assume_unique_for_key(base_nonce),
            Aad::from(aad),
            &mut ciphertext,
        )
        .map_err(|_| HpkeCryptoError)?;
    let mut out = Vec::with_capacity(32 + ciphertext.len());
    out.extend_from_slice(encapped_pk.as_bytes());
    out.extend_from_slice(&ciphertext);
    Ok(out)
}

pub fn padme_padded_len(len: usize) -> usize {
    if len <= 64 {
        return 64;
    }
    let e = (usize::BITS - 1 - len.leading_zeros()) as usize;
    let s = (usize::BITS - 1 - e.leading_zeros()) as usize + 1;
    let last_bits = e.saturating_sub(s);
    if last_bits == 0 {
        return len;
    }
    let bit_mask = (1usize << last_bits) - 1;
    (len + bit_mask) & !bit_mask
}

pub fn open_sealed_request_envelope(
    sealed: &[u8],
    inbox_sk_bytes: &[u8; 32],
    meta: EnvelopeAadInput<'_>,
    max_decompressed_bytes: usize,
) -> Result<SealedRequestEnvelope, EnvelopeOpenError> {
    if sealed.len() < 32 + 16 {
        return Err(EnvelopeOpenError::DecryptionFailed);
    }
    let mut encapped = [0u8; 32];
    encapped.copy_from_slice(&sealed[..32]);
    let aad = build_envelope_aad(
        meta.gateway_key,
        meta.key_id,
        meta.hook_id,
        meta.seq,
        meta.received_at,
    );
    let plaintext = open_hpke_raw(
        &encapped,
        inbox_sk_bytes,
        ENVELOPE_INFO,
        &aad,
        &sealed[32..],
    )
    .map_err(|_| EnvelopeOpenError::DecryptionFailed)?;

    if plaintext.len() < 4 {
        return Err(EnvelopeOpenError::InvalidEnvelope);
    }
    let compressed_len =
        u32::from_be_bytes([plaintext[0], plaintext[1], plaintext[2], plaintext[3]]) as usize;
    if compressed_len == 0 || 4usize.saturating_add(compressed_len) > plaintext.len() {
        return Err(EnvelopeOpenError::InvalidEnvelope);
    }
    let compressed = &plaintext[4..4 + compressed_len];
    let decompressed = bounded_zstd_decompress(compressed, max_decompressed_bytes)
        .map_err(|()| EnvelopeOpenError::InvalidEnvelope)?;
    serde_json::from_slice(&decompressed).map_err(|_| EnvelopeOpenError::InvalidEnvelope)
}

fn bounded_zstd_decompress(compressed: &[u8], max_bytes: usize) -> Result<Vec<u8>, ()> {
    let mut decoder = ruzstd::decoding::StreamingDecoder::new(compressed).map_err(|_| ())?;
    let mut out = Vec::new();
    let mut chunk = [0u8; 8192];
    loop {
        let n = decoder.read(&mut chunk).map_err(|_| ())?;
        if n == 0 {
            break;
        }
        if out.len().saturating_add(n) > max_bytes {
            return Err(());
        }
        out.extend_from_slice(&chunk[..n]);
    }
    Ok(out)
}

pub fn encode_uncompressed_zstd_frame(raw: &[u8]) -> Vec<u8> {
    let mut frame = Vec::with_capacity(16 + raw.len() + (raw.len() / 128_000 + 1) * 3);
    frame.extend_from_slice(&[0x28, 0xB5, 0x2F, 0xFD]);
    let len_u64 = raw.len() as u64;
    frame.push(0xE0);
    frame.extend_from_slice(&len_u64.to_le_bytes());
    if raw.is_empty() {
        frame.extend_from_slice(&[0x01, 0x00, 0x00]);
        return frame;
    }
    let max_block = 128 * 1024;
    let mut offset = 0usize;
    while offset < raw.len() {
        let remaining = raw.len() - offset;
        let block_len = remaining.min(max_block);
        let last = u32::from(offset + block_len == raw.len());
        let header = last | ((block_len as u32) << 3);
        frame.push((header & 0xFF) as u8);
        frame.push(((header >> 8) & 0xFF) as u8);
        frame.push(((header >> 16) & 0xFF) as u8);
        frame.extend_from_slice(&raw[offset..offset + block_len]);
        offset += block_len;
    }
    frame
}

pub fn seal_request_envelope_for_test(
    envelope: &SealedRequestEnvelope,
    inbox_pk_bytes: &[u8; 32],
    meta: EnvelopeAadInput<'_>,
) -> Result<Vec<u8>, HpkeCryptoError> {
    let json = serde_json::to_vec(envelope).map_err(|_| HpkeCryptoError)?;
    let compressed = encode_uncompressed_zstd_frame(&json);
    let padded_len = padme_padded_len(4 + compressed.len());
    let mut plaintext = vec![0u8; padded_len];
    plaintext[..4].copy_from_slice(&(compressed.len() as u32).to_be_bytes());
    plaintext[4..4 + compressed.len()].copy_from_slice(&compressed);

    let mut ephemeral_seed = Zeroizing::new([0u8; 32]);
    getrandom::fill(ephemeral_seed.as_mut()).map_err(|_| HpkeCryptoError)?;
    let aad = build_envelope_aad(
        meta.gateway_key,
        meta.key_id,
        meta.hook_id,
        meta.seq,
        meta.received_at,
    );
    seal_hpke_raw_with_ephemeral(
        &ephemeral_seed,
        inbox_pk_bytes,
        ENVELOPE_INFO,
        &aad,
        &plaintext,
    )
}

#[derive(Clone, Copy, Debug, Default)]
pub struct HpkeHooksCrypto {
    issuer_public_key: Option<IssuerPublicKey>,
}

impl HpkeHooksCrypto {
    pub fn new(issuer_public_key: IssuerPublicKey) -> Self {
        Self {
            issuer_public_key: Some(issuer_public_key),
        }
    }

    pub fn without_cloud_issuer() -> Self {
        Self {
            issuer_public_key: None,
        }
    }
}

impl HooksKeyMaterial for HpkeHooksCrypto {
    fn generate_inbox_keypair(&self, now_seconds: u64) -> Result<InboxKeyPair, EntropyUnavailable> {
        generate_x25519_inbox_keypair(now_seconds)
    }

    fn generate_signing_secret(&self) -> Result<HookSigningSecret, EntropyUnavailable> {
        let mut secret = Zeroizing::new([0u8; 32]);
        getrandom::fill(secret.as_mut()).map_err(|_| EntropyUnavailable)?;
        Ok(HookSigningSecret::from_bytes(*secret))
    }

    fn open_envelope(
        &self,
        keys: &InboxKeyRing,
        gateway_key: GatewayPublicKey,
        delivery: &SealedInboxDelivery,
    ) -> Result<DecryptedWebhookRequest, EnvelopeOpenError> {
        let Some(matched_key) = keys.find_by_key_id(&delivery.key_id) else {
            return Err(EnvelopeOpenError::UnknownKey);
        };
        let opened = open_sealed_request_envelope(
            &delivery.ciphertext,
            matched_key.secret_key(),
            EnvelopeAadInput {
                gateway_key: gateway_key.as_bytes(),
                key_id: &delivery.key_id,
                hook_id: &delivery.hook_id,
                seq: delivery.seq,
                received_at: delivery.received_at_seconds,
            },
            MAX_DECOMPRESSED_ENVELOPE_BYTES,
        )?;
        Ok(DecryptedWebhookRequest {
            method: opened.method,
            path: opened.path,
            headers: opened.headers,
            body: opened.body,
        })
    }

    fn verify_and_extract(
        &self,
        provider: HookProvider,
        secret: &HookSigningSecret,
        hook_id: &HookId,
        seq: u64,
        received_at_seconds: u64,
        request: &DecryptedWebhookRequest,
    ) -> Result<ExtractedWebhookTurn, SignatureProblem> {
        verify_and_extract_delivery(
            provider,
            secret,
            self.issuer_public_key,
            hook_id,
            seq,
            received_at_seconds,
            request,
        )
    }
}
