use nessa_product_values::{ErrorCode, SharedRefusal};
use serde_json::Value;

/// Why a caller may not go on, or what a follow waits for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Refusal {
    pub code: &'static str,
    pub details: Option<Value>,
}

impl Refusal {
    pub fn because(error: &impl ErrorCode) -> Self {
        Self {
            code: error.code(),
            details: error.details(),
        }
    }
}

impl From<SharedRefusal> for Refusal {
    fn from(shared: SharedRefusal) -> Self {
        Self::because(&shared)
    }
}

/// How the gateway ends a follow the caller did not stop.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Ended {
    /// What stopped it may pass. The client opens again by itself.
    Again(Option<Refusal>),
    /// The caller may not go on. The client throws it.
    Refused(Refusal),
}
