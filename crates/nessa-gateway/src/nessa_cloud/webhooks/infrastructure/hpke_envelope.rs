use std::io::Read;

use nessa_hpke::HpkeError;
use ring::digest::{digest, SHA256};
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
    let plaintext = nessa_hpke::open(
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
) -> Result<Vec<u8>, HpkeError> {
    let json = serde_json::to_vec(envelope).map_err(|_| HpkeError)?;
    let compressed = encode_uncompressed_zstd_frame(&json);
    let padded_len = padme_padded_len(4 + compressed.len());
    let mut plaintext = vec![0u8; padded_len];
    plaintext[..4].copy_from_slice(&(compressed.len() as u32).to_be_bytes());
    plaintext[4..4 + compressed.len()].copy_from_slice(&compressed);

    let mut ephemeral_seed = Zeroizing::new([0u8; 32]);
    getrandom::fill(ephemeral_seed.as_mut()).map_err(|_| HpkeError)?;
    let aad = build_envelope_aad(
        meta.gateway_key,
        meta.key_id,
        meta.hook_id,
        meta.seq,
        meta.received_at,
    );
    nessa_hpke::seal(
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
