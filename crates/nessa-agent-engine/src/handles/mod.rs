//! What a program holds of an agent: the agent, its turns and its reviews.
//!
//! ```text
//! caller ──▶ Agent ──send──▶ Turn ──next, result──▶ TurnEvent, TurnError
//!              │                     └─stop
//!              ├──queue────▶ Queue ──▶ list, reorder, remove
//!              ├──reviews──▶ Reviews ──▶ allow, deny, answer
//!              └──close───▶ CloseReport
//! ```
//! The handles add no state machine: each call is one call of
//! [`agent_execution::agents::Agent`](crate::agent_execution::agents::Agent),
//! which decides everything. What they add is a name for each step, an error
//! type for each operation, and events that belong to one turn.
#![deny(missing_docs)]

mod agent;
mod closing;
mod errors;
mod queue;
mod reviews;
mod turn;

pub use crate::agent_execution::agents::Close;
pub use agent::{Agent, AgentParts};
pub use closing::CloseReport;
pub use errors::{
    Aftermath, Applied, CloseError, EvidenceFault, InputRefusal, Leftover, ProviderFault,
    QueueError, ReviewError, SendError, StartError, StartFault, StopError, TurnError, TurnFault,
    UsageLimit,
};
pub use queue::Queue;
pub use reviews::{Permission, Question, Review, ReviewId, Reviews};
pub use turn::{NewTurn, Turn, TurnEvent};
