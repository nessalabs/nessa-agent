//! What a program holds of an agent: the agent, its turns and its reviews.
//!
//! ```text
//! caller ──▶ Agent ──send, steer, turn──▶ Turn ──next, result──▶ TurnEvent, TurnError
//!              │                                  └─stop
//!              ├──queue────▶ Queue ──▶ list, reorder, remove
//!              ├──recovery─▶ Recovery ─▶ list, resume, decline, settle
//!              ├──reviews──▶ Reviews ──▶ allow, deny, answer
//!              ├──settings─▶ Settings ─▶ model, approval mode, effort
//!              ├──state────▶ State, and about ──▶ About
//!              └──close───▶ CloseReport
//! ```
//! The handles add no state machine: each call is one call of
//! the `Agent` in [`agent_execution::agents`](crate::agent_execution::agents),
//! which decides everything. What they add is a name for each step, an error
//! type for each operation, and events that belong to one turn.
#![deny(missing_docs)]

mod about;
mod actor;
mod agent;
mod closing;
mod dropping;
mod errors;
mod queue;
mod recovery;
mod reviews;
mod settings;
mod state;
mod turn;

pub use crate::agent_execution::agents::{Close, Phase, Stage, StoppedTurn as Stopped};
pub use about::About;
pub use actor::{Actor, InvalidActor};
pub use agent::{Agent, AgentParts, Models, Steered};
pub use closing::CloseReport;
pub use errors::{
    Aftermath, Applied, CloseError, EvidenceFault, InputRefusal, Leftover, ProviderFault,
    ProviderNotUsed, QueueError, RecoveryError, ReviewError, SendError, SettingsError, StartError,
    StartFault, StopError, TurnError, TurnFault, UsageLimit,
};
pub use queue::Queue;
pub use recovery::{Owed, Recovery, Resume};
pub use reviews::{Permission, Question, Review, ReviewId, Reviews};
pub use settings::{Holds, Settings};
pub use state::{State, Unfinished};
pub use turn::{HostTurn, NewTurn, Turn, TurnEvent};
