//! The MCP protocol revisions Nessa speaks, as a server and as a client, and
//! the one rule for which revision an `initialize` is answered with.
//!
//! ```text
//! initialize { protocolVersion: asked }
//!   asked ∈ PROTOCOL_VERSIONS ──▶ asked
//!   anything else             ──▶ NEWEST_INITIALIZE_VERSION
//! ```
//!
//! The MCP lifecycle says a server that supports the revision asked answers
//! with it, and otherwise answers with the newest it supports; the client
//! disconnects if it cannot use that. A client that opens with `initialize`
//! speaks a revision from before `2026-07-28`, which drops that handshake, so
//! the fallback is the newest revision that still has it. Answering such a
//! client `2026-07-28` is a revision it cannot accept by construction.
//!
//! Every Nessa MCP server answers through [`answered_protocol_version`], and
//! the pinned agents' recorded handshakes (`scripts/agents/mcp-clients.json`)
//! are checked against it.

/// The revisions Nessa speaks, newest first.
pub const PROTOCOL_VERSIONS: [&str; 5] = [
    "2026-07-28",
    "2025-11-25",
    "2025-06-18",
    "2025-03-26",
    "2024-11-05",
];

/// The newest revision that opens with `initialize`: what a client asking a
/// revision Nessa does not speak is answered with.
pub const NEWEST_INITIALIZE_VERSION: &str = "2025-11-25";

/// The revision an `initialize` asking `asked` is answered with.
pub fn answered_protocol_version(asked: Option<&str>) -> &'static str {
    PROTOCOL_VERSIONS
        .into_iter()
        .find(|version| Some(*version) == asked)
        .unwrap_or(NEWEST_INITIALIZE_VERSION)
}
