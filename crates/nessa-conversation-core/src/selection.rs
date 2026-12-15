//! Decide how to settle a selection from the evidence of its native effect.

/// Why a native change failed or could not start.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[cfg_attr(kani, derive(kani::Arbitrary))]
pub enum Cause {
    /// The binding lacks a live control.
    LiveChangeUnsupported,
    /// The provider declined before sending.
    ProviderDeclined,
    /// The reply did not establish the requested configuration.
    ProviderAnswer,
    /// Required evidence could not be delivered.
    Audit,
    /// Queued work still needs the prior model.
    UnstartedWork,
    /// Incompatible provider factories.
    InvalidConfiguration,
    /// The target would run in another execution context.
    OtherContext,
    /// The target lacks required tools.
    ToolsUnsupported,
    /// The acknowledged change could not be saved.
    Persistence,
    /// The operation stopped without a conclusive observation.
    Interrupted,
}

/// Evidence for this request, independent of its diagnostic cause.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[cfg_attr(kani, derive(kani::Arbitrary))]
pub enum Evidence {
    /// Local rejection before sending.
    RefusedBeforeEffect,
    /// The native effect remains unknown.
    Unverified,
    /// A fresh attachment confirmed the prior configuration.
    PriorVerified,
    /// History holds the requested configuration.
    RequestedCommitted,
}

/// Observations made under the conversation's submission lock.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[cfg_attr(kani, derive(kani::Arbitrary))]
pub struct Facts {
    /// Native failure, ignored for a confirmed application.
    pub cause: Cause,
    /// What is known of the native effect.
    pub evidence: Evidence,
    /// No pending, active or owed turn.
    pub idle: bool,
    /// Committed history is available to carry.
    pub history: bool,
}

/// Why the conversation stays on its current selection.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Reason {
    /// A handoff would interrupt a turn.
    TurnRunning,
    /// No committed session to hand off.
    NoHistory,
    /// The native cause rules out a handoff.
    Cause(Cause),
}

/// The service action justified by the observations.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Step {
    /// Commit the confirmed selection.
    Applied,
    /// Carry history into a new session.
    Handoff,
    /// Keep the prior selection.
    NotApplied(Reason),
    /// Establish the native outcome before proceeding.
    Recover,
}

/// Choose the next action without inferring native effects from diagnostics.
#[must_use]
pub fn next_step(facts: Facts) -> Step {
    use Cause::{
        Interrupted, LiveChangeUnsupported, Persistence, ProviderAnswer, ProviderDeclined,
    };
    use Evidence::{PriorVerified, RefusedBeforeEffect, RequestedCommitted, Unverified};
    match (facts.evidence, facts.cause) {
        (RequestedCommitted, _) => Step::Applied,
        (Unverified, _) | (RefusedBeforeEffect, ProviderAnswer | Persistence | Interrupted) => {
            Step::Recover
        }
        (RefusedBeforeEffect, LiveChangeUnsupported | ProviderDeclined)
        | (PriorVerified, ProviderAnswer) => {
            if !facts.idle {
                Step::NotApplied(Reason::TurnRunning)
            } else if !facts.history {
                Step::NotApplied(Reason::NoHistory)
            } else {
                Step::Handoff
            }
        }
        (_, cause) => Step::NotApplied(Reason::Cause(cause)),
    }
}
