//! One error type per operation, and the causes they share.
//!
//! Each says what to do next by its variant, and [`Applied`] by what is safe:
//! after `Applied::No` nothing happened and nothing will, so the call can be
//! made again.

mod causes;
mod fault;
mod operations;
mod recovery;
mod settings;
mod waiting;

pub use causes::{
    Aftermath, EvidenceFault, InputRefusal, Leftover, ProviderFault, StartFault, UsageLimit,
};
pub use nessa_agent_core::fate::Applied;
pub use operations::{CloseError, ReviewError, SendError, StartError, TurnError, TurnFault};

pub use recovery::RecoveryError;
pub use settings::{ProviderNotUsed, SettingsError};
pub use waiting::{QueueError, StopError};

pub(super) use operations::{
    aftermath, close_failure, ended_by, question_failure, review_failure, send_failure,
    start_failure, steer_failure, withdrawal_failure, Lost, Refused,
};
pub(super) use recovery::{recovery_failure, settle_failure};
pub(super) use settings::settings_failure;
pub(super) use waiting::{queue_failure, stop_failure};

#[cfg(test)]
#[path = "../../../tests/handles/errors.rs"]
mod tests;
