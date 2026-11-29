//! Cloud Boxes as the gateway that makes them sees them (ADR 1417, #1427).
//! The orchestration lives in `nessa_conversation::workspaces`; this holds
//! the adapters it is given that need this crate's network clients.
pub mod infrastructure;
