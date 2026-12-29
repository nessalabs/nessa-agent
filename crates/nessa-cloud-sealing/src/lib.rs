#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_types))]

mod bound;
mod device_keys;
mod ids;
mod locks;
mod secrets;
mod statements;
mod text;
mod webhook;

pub use bound::{bound, Field};
pub use device_keys::{public_half, sign_as_device, signed_by, signing_half};
pub use ids::{random_id, DEVICE_PREFIX};
pub use locks::{lock_sign_in, open_sign_in, SignInLock};
pub use secrets::{Entropy, SealingSecret, SigningSecret};
pub use statements::{
    device_kind_text, introduction_statement, reach_statement, request_statement, sign_in_promise,
    sign_in_statement, IntroductionStatement, ReachStatement, RequestStatement, SigningInDevice,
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
