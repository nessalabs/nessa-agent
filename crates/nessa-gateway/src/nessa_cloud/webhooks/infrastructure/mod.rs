pub mod admitter;
pub mod hpke_envelope;
pub mod signatures;
pub mod transport;
pub mod vault_hooks;

pub use admitter::EventBindingTurnAdmitter;
pub use hpke_envelope::{
    build_envelope_aad, compute_key_id, encode_uncompressed_zstd_frame,
    generate_x25519_inbox_keypair, inbox_keypair_from_secret_bytes, open_hpke_raw,
    open_sealed_request_envelope, padme_padded_len, seal_hpke_raw_with_ephemeral,
    seal_request_envelope_for_test, EnvelopeAadInput, HpkeCryptoError, HpkeHooksCrypto,
    SealedRequestEnvelope, ENVELOPE_AAD_PREFIX, ENVELOPE_INFO, MAX_DECOMPRESSED_ENVELOPE_BYTES,
};
pub use signatures::verify_and_extract_delivery;
pub use transport::{
    decode_delivery_frame, sign_control_request, BinaryWsStreamConnector, SignedHooksHttpClient,
};
pub use vault_hooks::VaultCloudWebhooksStore;
