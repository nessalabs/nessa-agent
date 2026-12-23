use nessa_product_values::{ErrorCode, SharedRefusal};
use serde_json::Value;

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

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Ended {
    Again(Option<Refusal>),
    Refused(Refusal),
}
