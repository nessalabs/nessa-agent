//! What a host asks before each request a session sends.
#![deny(missing_docs)]

/// Asked before each request any sender makes on a session opened under the
/// owner, once it is initialized; a refusal answers that request with
/// JSON-RPC error [`REFUSED_BY_GATE`] and its message, and sends nothing.
#[async_trait::async_trait]
pub trait CallGate: Send + Sync {
    /// `Ok` to send `method` now, or the refusal it is answered with.
    async fn admit(&self, method: &str) -> Result<(), String>;
}

/// The JSON-RPC error code a request refused by a [`CallGate`] is answered with.
pub const REFUSED_BY_GATE: i64 = -32001;

/// Whether `method` reaches what the server holds rather than only what it
/// offers (its listings) or whether it is there (a ping).
pub fn reaches_server(method: &str) -> bool {
    !matches!(
        method,
        "ping" | "tools/list" | "resources/list" | "resources/templates/list" | "prompts/list"
    )
}
