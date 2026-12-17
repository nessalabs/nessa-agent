//! Adapters for the provider's ports and its MCP transport.
//!
//! ```text
//! stdin/stdout ──▶ mcp (JSON-RPC, contract checks) ──▶ application::provider
//! github: GithubIssues over the gateway crate's GitHub client (REST + GraphQL)
//! intent_files: IntentRecords as flushed files in the data directory
//! sign_in_store: SignInStore in the OS credential store, one per data directory
//! contract: the schema built into the binary; issue_details.html: the slot page
//! ```
//! Arrows are calls.
pub mod contract;
pub mod github;
mod graph_queries;
pub mod intent_files;
pub mod mcp;
pub mod sign_in_store;
