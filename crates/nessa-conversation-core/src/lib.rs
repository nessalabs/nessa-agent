//! Pure conversation decisions shared by the service and its proofs.
#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_types))]
#![deny(missing_docs)]

pub mod approval_mode;
#[cfg(kani)]
mod approval_mode_proofs;
pub mod channel_id;
mod conversation_id;
pub mod decision_explain;
#[cfg(kani)]
mod decision_explain_proofs;
pub mod decision_helper;
#[cfg(kani)]
mod decision_helper_proofs;
pub mod decision_voice_lease;
#[cfg(kani)]
mod decision_voice_lease_proofs;
pub mod metadata_shape;
#[cfg(kani)]
mod metadata_shape_proofs;
pub mod project_rules;
#[cfg(kani)]
mod project_rules_proofs;
pub mod project_tools;
pub mod rule_citations;
pub mod selection;
#[cfg(kani)]
mod selection_proofs;
pub mod step_agents;
#[cfg(kani)]
mod step_agents_proofs;

pub use conversation_id::ConversationId;
