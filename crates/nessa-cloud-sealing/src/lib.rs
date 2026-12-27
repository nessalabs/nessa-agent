#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_types))]

mod account;
mod approval;
mod bound;
mod check_code;
mod content;
mod ids;
mod locks;
mod parcel;
mod secrets;
mod statements;
mod text;
mod webhook;

pub use account::{public_half, sign_as_device, signed_by, signing_half, AccountKeys, Halves};
pub use approval::{approval_number, approval_promise, Answering, Asking};
pub use bound::{bound, Field};
pub use check_code::check_code;
pub use content::{open_content, seal_content, CONTENT_OVERHEAD};
pub use ids::{random_id, DEVICE_PREFIX};
pub use locks::{
    can_be_locked_for, lock_account_secret, lock_artifact_key, lock_sign_in, open_account_secret,
    open_artifact_key, open_sign_in, AccountSecretFor, AccountSecretLock, ArtifactKeyLock,
    SignInLock,
};
pub use parcel::{
    lock_parcel_key, open_parcel_key, open_parcel_label, open_parcel_part, parcel_contents,
    parcel_part_digest, parcel_statement, seal_parcel_label, seal_parcel_part, ParcelPlace,
};
pub use secrets::{
    AccountSecret, ApprovalNonce, ArtifactSecret, Entropy, SealingSecret, SigningSecret,
};
pub use statements::{
    account_key_statement, artifact_key_statement, copy_statement, device_kind_text,
    device_statement, introduction_statement, next_account_key_statement, reach_statement,
    request_statement, sign_in_promise, sign_in_statement, CopyStatement, DeviceStatement,
    IntroductionStatement, ReachStatement, RequestStatement, SigningInDevice,
};
pub use text::{digest_bytes, from_text, from_text_32, to_text};
pub use webhook::{lock_webhook, open_webhook, padded_length, WebhookLock};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SealingProblem {
    NoRandomness,
    Malformed,
    CannotOpen,
    UnusableKey,
}

impl std::fmt::Display for SealingProblem {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        out.write_str(match self {
            Self::NoRandomness => "no randomness is available",
            Self::Malformed => "a value is not in the contract's form",
            Self::CannotOpen => "this key does not open it",
            Self::UnusableKey => "the public key is not usable",
        })
    }
}

impl std::error::Error for SealingProblem {}
