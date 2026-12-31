//! Names and bounds that more than one Nessa crate must agree on.
//!
//! A value lives here when the SDK and the wire protocol both name it, so
//! neither has to depend on the other to agree. Each one is still owned by
//! the rule that uses it: the SDK checks a published file against
//! [`MAX_PUBLISHED_FILE_BYTES`], the protocol tells an environment the same
//! number, and both read it from here.
//!
//! Admission rule: no IO, no runtime, no dependencies. Shared values may
//! enforce their shape at construction; policy stays in its owning crate.
#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_types))]
#![deny(missing_docs)]

#[cfg(test)]
extern crate self as nessa_types;

/// Validated app identity shared by package and gateway contracts.
pub mod app_identity;

/// The rights an app may hold, as the product manifest declares them.
pub mod app_rights;

/// Which characters a shown name refuses because a person cannot see them.
pub mod hidden_text;

/// The permissions a person's own work asks for, as the names table lists them.
pub mod permissions;

/// Validated canonical `http://` and `https://` origin shared by gateway and adapter crates.
pub mod http_origin;

/// What Nessa knows about each coding agent, as plain data.
pub mod agents;

/// Which owner and name can be a repository on GitHub.
pub mod github_repository;

/// How a button on a small view in a chat is named.
pub mod view_action;

/// Bounds on what one lease's environment publishes and fetches.
pub mod leases {
    /// Most bytes one published file may have: the most one attachment may
    /// hold, since the conversation keeps the file as one.
    pub const MAX_PUBLISHED_FILE_BYTES: u64 = 64 * 1024 * 1024;
    /// Longest artifact name, in bytes: a file name's bound.
    pub const MAX_ARTIFACT_NAME_BYTES: usize = 255;
    /// Longest path on an environment, in bytes: the most an environment
    /// reads or answers.
    pub const MAX_ENVIRONMENT_PATH_BYTES: usize = 1024;
    /// Most fetches one lease has asked and not yet ended.
    pub const MAX_ASKED_FETCHES: usize = 4;

    /// What the environment must enforce around the agent's commands. A
    /// profile is declared by whoever can set it up and refused where it
    /// cannot be, never silently weakened ("Sandboxes, honestly").
    #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
    pub enum SandboxProfile {
        /// Whatever the harness does by default, configured by nothing Nessa
        /// sets. It encloses only what the harness itself encloses.
        HarnessDefault,
        /// Nothing encloses the work: it runs as the environment's account.
        /// What a command lease's environment holds, since a command has no
        /// harness to sandbox it.
        None,
    }
}

/// Names a host's MCP stand-ins and the gateway both read.
pub mod mcp {
    /// The environment variable a stand-in carries its session token in.
    pub const SESSION_VARIABLE: &str = "NESSA_MCP_SESSION";
    /// Where an agent's shell finds the gateway to use the tools its chat is
    /// lent, and the chat's pass there. Nessa's own shell server keeps these
    /// for its commands and nothing else it is given that is secret.
    pub const LENT_TOOLS_SOCKET_VARIABLE: &str = "NESSA_TOOL_SOCKET";
    /// See [`LENT_TOOLS_SOCKET_VARIABLE`].
    pub const LENT_TOOLS_PASS_VARIABLE: &str = "NESSA_TOOL_PASS";
}
