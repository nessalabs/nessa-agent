//! Why a setting was not changed.

use super::{
    causes::{Aftermath, EvidenceFault, ProviderFault, StartFault},
    fault::{phase_fault, Failure, Fault},
    Applied,
};
use crate::agent_execution::{
    agents::Stopped,
    providers::{ModelChangeCause, ProviderOperationFailure, ProviderOperationStage},
};
use std::{error::Error, fmt};

/// Why a setting was not changed.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum SettingsError {
    /// The agent is closing or closed.
    Closed,
    /// The agent program is not there to take it.
    NotReady(StartFault),
    /// A message waits or is about to run, or the agent has to be idle for this one.
    Busy,
    /// This agent cannot change it while it runs.
    Unsupported(String),
    /// The agent does not take this value.
    Refused(String),
    /// The agent program failed when it was asked.
    Provider {
        /// How.
        why: ProviderFault,
        /// What failed after that.
        also: Aftermath,
    },
    /// A record of the change was not kept.
    Unrecorded {
        /// The record that is missing.
        missing: EvidenceFault,
        /// `No` when it was not kept before the agent was asked, which stops the change.
        applied: Applied,
    },
    /// Nothing says whether it changed.
    Unresolved(Aftermath),
}

impl SettingsError {
    /// `No` when the old setting still holds. After `Unknown` the agent stops, and
    /// goes on or has to be closed as [`Agent::state`](crate::handles::Agent::state) says.
    pub fn applied(&self) -> Applied {
        match self {
            Self::Closed
            | Self::NotReady(_)
            | Self::Busy
            | Self::Unsupported(_)
            | Self::Refused(_) => Applied::No,
            Self::Unrecorded { applied, .. } => *applied,
            Self::Provider { .. } | Self::Unresolved(_) => Applied::Unknown,
        }
    }
}

impl fmt::Display for SettingsError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Closed => f.write_str("nothing was changed: the agent is closed"),
            Self::NotReady(why) => write!(f, "nothing was changed: {why}"),
            Self::Busy => f.write_str("nothing was changed: the agent is busy"),
            Self::Unsupported(what) => {
                write!(f, "nothing was changed: not supported here: {what}")
            }
            Self::Refused(why) => write!(f, "nothing was changed: {why}"),
            Self::Provider { why, also } => {
                write!(f, "the setting may not have changed: {why}{also}")
            }
            Self::Unrecorded { missing, applied } => match applied {
                Applied::No => write!(f, "nothing was changed: {missing}"),
                Applied::Unknown => write!(f, "the setting may have changed, and {missing}"),
            },
            Self::Unresolved(also) => {
                write!(f, "nothing says whether the setting changed{also}")
            }
        }
    }
}
impl Error for SettingsError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::NotReady(why) => Some(why),
            Self::Provider { why, .. } => Some(why),
            Self::Unrecorded { missing, .. } => Some(missing),
            _ => None,
        }
    }
}

/// Why [`Settings::use_provider`](crate::handles::Settings::use_provider) did not take a
/// provider.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProviderNotUsed {
    /// What went wrong, and whether the model may have changed.
    pub why: SettingsError,
    /// The step that refused it, for a host that keeps that.
    pub cause: ModelChangeCause,
}

impl fmt::Display for ProviderNotUsed {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.why.fmt(f)
    }
}
impl Error for ProviderNotUsed {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        Some(&self.why)
    }
}

/// `stopped` is why the agent takes nothing now.
pub(in crate::handles) fn settings_failure(
    failure: &ProviderOperationFailure,
    stopped: Option<Stopped>,
) -> SettingsError {
    let Failure { first, also, .. } = Failure::new(failure.error());
    let unsent = failure.stage() == ProviderOperationStage::BeforeEffect;
    let applied = if unsent {
        Applied::No
    } else {
        Applied::Unknown
    };
    match first {
        Fault::Audit => SettingsError::Unrecorded {
            missing: EvidenceFault::Audit,
            applied,
        },
        Fault::Store(_) => SettingsError::Unrecorded {
            missing: EvidenceFault::Store,
            applied,
        },
        first if !unsent => match first {
            Fault::Provider(why) => SettingsError::Provider { why, also },
            first => SettingsError::Unresolved(also.after(&first)),
        },
        Fault::Closed => match stopped {
            Some(Stopped::Recovering | Stopped::NeedsClose) => {
                SettingsError::NotReady(StartFault::Interrupted)
            }
            Some(Stopped::ByCaller) | None => SettingsError::Closed,
        },
        Fault::NotReady(phase) => SettingsError::NotReady(phase_fault(phase)),
        Fault::Busy => SettingsError::Busy,
        first => {
            let cannot = matches!(
                failure.model_change_cause(),
                Some(
                    ModelChangeCause::LiveChangeUnsupported
                        | ModelChangeCause::OtherContext
                        | ModelChangeCause::ToolsUnsupported
                )
            );
            let unsupported = matches!(first, Fault::Start(StartFault::Unsupported(_)));
            let said = match first {
                Fault::Start(StartFault::Unsupported(what)) => what,
                first => first.to_string(),
            };
            if cannot || unsupported {
                SettingsError::Unsupported(said)
            } else {
                SettingsError::Refused(said)
            }
        }
    }
}
