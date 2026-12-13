use super::AgentDescriptor;

/// A coding agent's name: a slug, compared, hashed and ordered by its text.
///
/// Whether an agent with this name is listed and runnable now is the
/// [`super::AgentRegistry`] of the current catalog snapshot's answer, never
/// this type's.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct AgentId {
    length: u8,
    bytes: [u8; AgentId::MAX_BYTES],
}

impl AgentId {
    /// The longest name an agent may have, in bytes.
    pub const MAX_BYTES: usize = 32;

    pub(super) const fn of(descriptor: &AgentDescriptor) -> Self {
        match Self::slug(descriptor.name) {
            Some(id) => id,
            None => panic!("a compiled agent's name is not a slug"),
        }
    }

    const fn slug(text: &str) -> Option<Self> {
        let source = text.as_bytes();
        if source.len() < 2 || source.len() > Self::MAX_BYTES || !source[0].is_ascii_lowercase() {
            return None;
        }
        let mut bytes = [0u8; Self::MAX_BYTES];
        let mut at = 0;
        while at < source.len() {
            let byte = source[at];
            if !(byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-') {
                return None;
            }
            bytes[at] = byte;
            at += 1;
        }
        Some(Self {
            length: source.len() as u8,
            bytes,
        })
    }

    /// The name `text` spells, when it is a slug: `[a-z][a-z0-9-]{1,31}`.
    pub fn parse(text: &str) -> Option<Self> {
        Self::slug(text)
    }

    /// The one name this agent is known by outside the server.
    pub fn name(&self) -> &str {
        std::str::from_utf8(&self.bytes[..usize::from(self.length)]).expect("a slug is ASCII")
    }
}

impl PartialOrd for AgentId {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for AgentId {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        self.name().cmp(other.name())
    }
}

impl std::fmt::Debug for AgentId {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(self.name())
    }
}

impl std::fmt::Display for AgentId {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(self.name())
    }
}

#[cfg(test)]
#[path = "../../tests/agents/agent_id.rs"]
mod tests;
