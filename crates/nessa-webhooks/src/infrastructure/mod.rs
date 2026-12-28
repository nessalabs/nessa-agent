mod https;
mod message;
mod outbox;
mod signature;
pub use outbox::{DeliveryAttempt, ResetCommand, ResetReceipt, ResetSnapshot, SqlOutbox};

pub use https::{HttpsWebhook, SystemResolver, MAX_IN_FLIGHT};
pub use message::record_message;
pub use signature::signature;

#[cfg(test)]
#[path = "../../tests/infrastructure/message.rs"]
mod message_tests;

#[cfg(any(test, feature = "test-support"))]
pub use https::isolated_post;

#[cfg(any(test, feature = "test-support"))]
#[path = "../../tests/infrastructure/fixtures/tls.rs"]
pub mod tls_fixture;
