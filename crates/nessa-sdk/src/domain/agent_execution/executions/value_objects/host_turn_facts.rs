//! Facts the host fixes about a turn when it admits it, kept opaque to the SDK.

/// What the host decided about a turn at admission, as bytes only the host
/// reads: for a team chat, who pays it and on whose behalf it runs.
///
/// The SDK saves it on the turn's [`InvocationRecord`](crate::application::agent_execution::sessions::InvocationRecord)
/// with the turn, compares it on a retry like the turn's initiation, and
/// copies it unchanged to a successor turn
/// ([`Agent::resume_turn_at`](crate::application::agent_execution::agents::Agent::resume_turn_at)).
/// It never decodes, rewrites or drops it.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct HostTurnFacts(Box<[u8]>);

impl HostTurnFacts {
    /// The largest encoding a turn record keeps, in bytes.
    pub const MAX_BYTES: usize = 4096;

    /// Wraps the host's encoding. `None` when `bytes` is empty or longer than
    /// [`Self::MAX_BYTES`].
    pub fn new(bytes: Vec<u8>) -> Option<Self> {
        (!bytes.is_empty() && bytes.len() <= Self::MAX_BYTES).then(|| Self(bytes.into()))
    }

    /// The host's encoding, exactly as it was given.
    pub fn as_bytes(&self) -> &[u8] {
        &self.0
    }
}
