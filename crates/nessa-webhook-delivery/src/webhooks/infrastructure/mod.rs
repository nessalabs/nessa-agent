mod runtime;
pub use runtime::DeliveryDependencies;
pub use runtime::{ConfiguredWebhook, WebhookCredentials, WebhookRuntime};

#[cfg(test)]
#[path = "../../../tests/webhooks/infrastructure/admission.rs"]
mod admission_tests;
