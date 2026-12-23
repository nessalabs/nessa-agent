//! Cloud Boxes as the gateway that makes them sees them (ADR 1417, #1427).
//! The orchestration lives in `workspaces`; this holds the adapters it is given
//! that reach a conversation or a box's socket.
pub mod infrastructure;
