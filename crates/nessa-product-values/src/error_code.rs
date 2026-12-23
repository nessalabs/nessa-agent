use std::fmt::Debug;

use serde_json::Value;

/// A typed reason a method was refused.
pub trait ErrorCode: Debug + 'static {
    /// The code as the wire spells it.
    fn code(&self) -> &'static str;

    /// What the refusal says beside its code, when its schema gives it details.
    fn details(&self) -> Option<Value> {
        None
    }
}
