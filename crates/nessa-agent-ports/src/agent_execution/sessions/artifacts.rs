//! What an artifact and its versions are made of, and which agent may write
//! one: a write under a lease happens only while that lease is the
//! conversation's latest and still live, or a command running under it, and
//! its actor is that lease's issuer, the person of the turn it names, or the
//! person the command runs for. The versions themselves are kept outside the
//! conversation.
use super::{CurrentLease, CurrentLeaseState, LeaseRecord, SessionSnapshot, StorageFuture};
use crate::agent_execution::permissions::ActionContext;
pub use nessa_agent_domain::agent_execution::{
    artifacts::{ArtifactName, ArtifactReplacement, ArtifactValueError, PublishedFile},
    prompts::ArtifactId,
};
use nessa_agent_domain::agent_execution::{
    executions::ExecutionId,
    leases::{LeaseId, LeasePhase},
    prompts::{ArtifactAsk, ArtifactShown, TurnOffer},
};
use nessa_agent_domain::common::value_objects::MediaType;
use nessa_types::app_identity::ExtensionAppId;
use std::{error::Error, fmt};

/// Where a record came from, and so which rule admits it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ArtifactSource {
    /// Published under `lease`: the conversation's latest agent lease when
    /// it was recorded, or a command running under it, and live then, with
    /// the turn that was running, if one was.
    Lease {
        /// The lease it was published under.
        lease: LeaseId,
        /// The turn that was running when it was recorded. It names a turn
        /// the conversation accepted.
        turn: Option<ExecutionId>,
    },
    /// Written by the person in the record's actor, from a surface of
    /// theirs (`artifacts.addVersion`): never the first version of a name.
    Person,
    /// Written by the installed app `app` for the person in the record's
    /// actor (`artifacts.create` on the app's own session). The person is the
    /// one who acted, as for [`Self::Person`]; the app is named beside them
    /// and is never a person of its own. It may be the first version of a
    /// name. This type does not check that the app was allowed to write
    /// for that person into this conversation: the caller decides that
    /// before it records.
    App {
        /// The app that wrote it.
        app: ExtensionAppId,
    },
}

impl ArtifactSource {
    /// The installed app that wrote a record from this source, if an app
    /// did.
    pub fn app(&self) -> Option<&ExtensionAppId> {
        match self {
            Self::App { app } => Some(app),
            Self::Lease { .. } | Self::Person => None,
        }
    }
}

/// Whether a version of this media type is a document (markdown) or a page
/// (HTML), which a person can revise and an agent edits rather than replaces.
pub fn is_document(media_type: &MediaType) -> bool {
    matches!(media_type.as_str(), "text/markdown" | "text/html")
}

/// Who `command` runs for, while its `CommandIssued` is still in `current`.
fn command_actor<'a>(current: &'a CurrentLease, command: &LeaseId) -> Option<&'a ActionContext> {
    current.records().iter().find_map(|record| match record {
        LeaseRecord::CommandIssued { lease, actor, .. } if lease == command => Some(actor),
        _ => None,
    })
}

/// What an artifact is now, answered by whoever keeps artifacts, when a turn
/// asking about one is given to the agent.
pub trait ShownArtifacts: Send + Sync {
    /// Its name, newest media type and newest version, or that it is gone.
    fn shown<'a>(&'a self, ask: &'a ArtifactAsk) -> StorageFuture<'a, ArtifactShown>;
}

/// What the host lets the agent use in one turn and not in every turn,
/// answered when the turn is given to the agent.
pub trait TurnOffers: Send + Sync {
    /// What `turn` may use beyond what every turn may, if anything.
    fn offer(&self, turn: &ExecutionId) -> Option<TurnOffer>;
}

/// A write an agent makes under a lease.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LeaseWrite {
    /// The lease it is made under.
    pub lease: LeaseId,
    /// The turn that is running, if one is.
    pub turn: Option<ExecutionId>,
    /// Who asks for it.
    pub actor: ActionContext,
}

/// Why the conversation did not let a [`LeaseWrite`] happen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LeaseWriteRefusal {
    /// The conversation is not loaded.
    NotLoaded,
    /// The lease is not the conversation's latest live agent lease or a
    /// command running under it, or the actor is not someone who asked under
    /// that lease.
    NotThisLease,
    /// It names a turn the conversation did not accept.
    UnknownTurn,
}
impl fmt::Display for LeaseWriteRefusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::NotLoaded => "the conversation is not loaded",
            Self::NotThisLease => "the lease is not the conversation's live lease",
            Self::UnknownTurn => "it names a turn the conversation did not accept",
        })
    }
}
impl Error for LeaseWriteRefusal {}

impl LeaseWrite {
    #[doc(hidden)]
    pub fn admit(
        &self,
        snapshot: &SessionSnapshot,
        turn_actor: impl Fn(&ExecutionId) -> Option<ActionContext>,
    ) -> Result<(), LeaseWriteRefusal> {
        let current = snapshot
            .lease
            .as_ref()
            .ok_or(LeaseWriteRefusal::NotThisLease)?;
        let under_command = live_under(current, &self.lease)?;
        let turn = match &self.turn {
            Some(turn) => Some(turn_actor(turn).ok_or(LeaseWriteRefusal::UnknownTurn)?),
            None => None,
        };
        let asked = if under_command {
            command_actor(current, &self.lease) == Some(&self.actor)
        } else {
            current.issued_by().is_some_and(|issuer| {
                issuer == &self.actor || turn.is_some_and(|turn| same_person(&turn, &self.actor))
            })
        };
        if asked {
            Ok(())
        } else {
            Err(LeaseWriteRefusal::NotThisLease)
        }
    }
}

fn same_person(one: &ActionContext, other: &ActionContext) -> bool {
    one.principal_id() == other.principal_id() && one.surface_id() == other.surface_id()
}

/// Whether `lease` is `current`'s live lease (`false`) or a command running
/// under it (`true`); refused otherwise.
fn live_under(current: &CurrentLease, lease: &LeaseId) -> Result<bool, LeaseWriteRefusal> {
    match current.state() {
        CurrentLeaseState::Unreadable { .. } => Err(LeaseWriteRefusal::NotThisLease),
        CurrentLeaseState::Refused { .. } => Err(LeaseWriteRefusal::NotThisLease),
        CurrentLeaseState::Held(held) if held.phase() != LeasePhase::Live => {
            Err(LeaseWriteRefusal::NotThisLease)
        }
        CurrentLeaseState::Held(held) if held.id() == lease => Ok(false),
        CurrentLeaseState::Held(held) if held.commands().contains(lease) => Ok(true),
        CurrentLeaseState::Held(_) => Err(LeaseWriteRefusal::NotThisLease),
    }
}

#[cfg(test)]
#[path = "../../../tests/application/agent_execution/sessions/artifacts.rs"]
mod tests;
