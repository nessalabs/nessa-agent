//! Artifact records in a conversation's stream: a file an agent published
//! under a lease, collected and held by the conversation.
//!
//! ```text
//! ArtifactRecord ──admit(snapshot)──▶ appended to SessionSnapshot::artifacts
//!                       │
//!                       └─▶ ArtifactRefusal ──▶ ArtifactRecordError (commit)
//!                                           └──▶ StorageError::Corrupt (read back)
//! ```
//!
//! Arrows are the one rule both paths ask: a record is committed only while
//! the lease it names is the conversation's latest and still live, or a
//! command running under that lease, and its actor is that lease's issuer
//! or the person of the turn it names — for a command, the person the
//! command runs for — and the same rule reads it back. A record past
//! [`ArtifactRecord::MAX_PER_CONVERSATION`] is refused, never made room for;
//! only the owner's unpublish takes records out. An artifact recorded under a lease this build cannot read is
//! kept as written, as that lease's own records are.
use super::{
    CurrentLease, CurrentLeaseState, EnvironmentPath, LeaseRecord, SessionSnapshot, StorageError,
};
use crate::application::agent_execution::permissions::ActionContext;
use crate::domain::agent_execution::{
    executions::ExecutionId,
    leases::{LeaseId, LeasePhase},
};
use crate::domain::common::value_objects::{MediaType, Sha256Digest};
use std::{collections::HashMap, error::Error, fmt};

/// A value of an artifact record is outside what one may hold.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ArtifactValueError {
    /// The name is empty, longer than [`ArtifactName::MAX_BYTES`], or holds a
    /// `/` or a control character.
    Name,
    /// The size is zero or larger than [`PublishedFile::MAX_BYTES`].
    Size,
    /// A path is empty or longer than [`EnvironmentPath::MAX_BYTES`].
    Path,
}
impl fmt::Display for ArtifactValueError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Name => write!(
                f,
                "an artifact name must be 1 to {} bytes with no `/` or control character",
                ArtifactName::MAX_BYTES
            ),
            Self::Size => write!(
                f,
                "an artifact must be 1 to {} bytes long",
                PublishedFile::MAX_BYTES
            ),
            Self::Path => write!(
                f,
                "a path in an environment must be 1 to {} bytes long",
                EnvironmentPath::MAX_BYTES
            ),
        }
    }
}
impl Error for ArtifactValueError {}

/// The file name an artifact was published under, for people to read only:
/// it names no place, so it holds no `/`, and it is shown on one line, so it
/// holds no control character (NUL among them). At most
/// [`Self::MAX_BYTES`] of UTF-8.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct ArtifactName(Box<str>);
impl ArtifactName {
    /// Longest name, in bytes: a file name's bound.
    pub const MAX_BYTES: usize = nessa_types::leases::MAX_ARTIFACT_NAME_BYTES;

    /// Accept `value` when it is a nonempty name of at most
    /// [`Self::MAX_BYTES`] with no `/` and no control character; otherwise
    /// [`ArtifactValueError::Name`].
    pub fn new(value: impl Into<String>) -> Result<Self, ArtifactValueError> {
        let value = value.into();
        if value.is_empty()
            || value.len() > Self::MAX_BYTES
            || value.chars().any(|c| c == '/' || c.is_control())
        {
            return Err(ArtifactValueError::Name);
        }
        Ok(Self(value.into_boxed_str()))
    }
    /// The name as given.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// What a published file is: the digest of its bytes, what it was declared
/// as, and its length. It names the bytes; it does not hold them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PublishedFile {
    digest: Sha256Digest,
    media_type: MediaType,
    size: u64,
}
impl PublishedFile {
    /// Most bytes one published file may have: the most one attachment may
    /// hold, since the conversation keeps the file as one.
    pub const MAX_BYTES: u64 = nessa_types::leases::MAX_PUBLISHED_FILE_BYTES;

    /// Accept a file of 1 to [`Self::MAX_BYTES`] bytes; otherwise
    /// [`ArtifactValueError::Size`]. An empty file is nothing to publish.
    pub fn new(
        digest: Sha256Digest,
        media_type: MediaType,
        size: u64,
    ) -> Result<Self, ArtifactValueError> {
        if size == 0 || size > Self::MAX_BYTES {
            return Err(ArtifactValueError::Size);
        }
        Ok(Self {
            digest,
            media_type,
            size,
        })
    }
    /// The SHA-256 of its bytes.
    pub fn digest(&self) -> &Sha256Digest {
        &self.digest
    }
    /// What it was declared as.
    pub fn media_type(&self) -> &MediaType {
        &self.media_type
    }
    /// Its length in bytes.
    pub fn size(&self) -> u64 {
        self.size
    }
}

/// One artifact the conversation recorded: a file published under `lease`,
/// read, verified by its digest and kept. Committed to the conversation's
/// stream after the file is held, never before, and kept as history when the
/// hold is later let go.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ArtifactRecord {
    /// The lease it was published under: the conversation's latest agent
    /// lease when it was recorded, or a command running under that lease,
    /// and live then.
    pub lease: LeaseId,
    /// The turn that was running when it was recorded, if one was. It names
    /// a turn the conversation accepted.
    pub turn: Option<ExecutionId>,
    /// The name it was published under, for people only.
    pub name: ArtifactName,
    /// What the file is.
    pub file: PublishedFile,
    /// Who asked for it: the lease's issuer, for a file its work published;
    /// or the person of [`Self::turn`], with their own request, for a file
    /// that turn's agent asked to publish under the lease.
    pub actor: ActionContext,
}
impl ArtifactRecord {
    /// Most artifacts one conversation records. Another is refused rather
    /// than an earlier one dropped.
    pub const MAX_PER_CONVERSATION: usize = 1024;

    /// Whether `self` and `other` are one record: the same file under the
    /// same lease, asked for by the same person (principal and surface) in
    /// the same turn, whatever request each asked with. Recorded again, such
    /// a record adds nothing and the first one's request stands; the same
    /// file asked for by another person, or in another turn, is a record of
    /// its own.
    pub fn is_same_record(&self, other: &Self) -> bool {
        self.lease == other.lease
            && self.file == other.file
            && self.turn == other.turn
            && self.actor.principal_id() == other.actor.principal_id()
            && self.actor.surface_id() == other.actor.surface_id()
    }

    /// Whether `artifacts` already record `self`: the newest record of its
    /// name is the same record ([`Self::is_same_record`]). An older one does
    /// not count, so bytes published again after other bytes of that name
    /// are recorded again and become the newest.
    pub fn is_recorded_in(&self, artifacts: &[Self]) -> bool {
        artifacts
            .iter()
            .rev()
            .find(|recorded| recorded.name == self.name)
            .is_some_and(|newest| newest.is_same_record(self))
    }

    /// Whether `self` may follow what `snapshot` already records,
    /// `turn_actor` naming who a turn the conversation accepted was for, and
    /// `None` for a turn it did not accept. One rule for committing a record
    /// and reading it back.
    ///
    /// It holds the actor to the person of the turn the record names, not
    /// to that turn having run under the record's lease: a turn does not
    /// record its lease. That the turn is the one running under this Live
    /// lease is the caller's to decide, as the gateway's
    /// `artifacts_publish` does.
    pub(super) fn admit(
        &self,
        snapshot: &SessionSnapshot,
        turn_actor: impl Fn(&ExecutionId) -> Option<ActionContext>,
    ) -> Result<(), ArtifactRefusal> {
        let current = snapshot
            .lease
            .as_ref()
            .ok_or(ArtifactRefusal::NotThisLease)?;
        let under_command = match current.state() {
            CurrentLeaseState::Unreadable { .. } => return Err(ArtifactRefusal::LeaseUnreadable),
            CurrentLeaseState::Refused { .. } => return Err(ArtifactRefusal::NotThisLease),
            CurrentLeaseState::Held(lease) => {
                if lease.phase() != LeasePhase::Live {
                    return Err(ArtifactRefusal::NotThisLease);
                }
                if lease.id() == &self.lease {
                    false
                } else if lease.commands().contains(&self.lease) {
                    true
                } else {
                    return Err(ArtifactRefusal::NotThisLease);
                }
            }
        };
        let turn = match &self.turn {
            Some(turn) => Some(turn_actor(turn).ok_or(ArtifactRefusal::UnknownTurn)?),
            None => None,
        };
        // A command's file names the person that command runs for. An agent
        // lease's file names its issuer, or the person of the turn it names.
        let asked = if under_command {
            command_actor(current, &self.lease) == Some(&self.actor)
        } else {
            self.asked_by(current.issued_by(), turn.as_ref())
        };
        if !asked {
            return Err(ArtifactRefusal::NotThisLease);
        }
        // Last, so a refusal for room is one the record would otherwise
        // pass: what lets a file already recorded be answered as recorded.
        if snapshot.artifacts.len() >= Self::MAX_PER_CONVERSATION {
            return Err(ArtifactRefusal::Full);
        }
        Ok(())
    }

    /// As [`Self::admit`], for a record read back: a refusal is corrupt
    /// evidence, except under a lease this build cannot read, whose records
    /// cannot be checked and are kept as written.
    pub(super) fn admit_saved(
        &self,
        snapshot: &SessionSnapshot,
        turn_actor: impl Fn(&ExecutionId) -> Option<ActionContext>,
    ) -> Result<(), StorageError> {
        // The bound holds under every lease, one this build cannot read too.
        if snapshot.artifacts.len() >= Self::MAX_PER_CONVERSATION {
            return Err(StorageError::Corrupt(format!(
                "artifact record: {}",
                ArtifactRefusal::Full
            )));
        }
        match self.admit(snapshot, turn_actor) {
            Ok(()) | Err(ArtifactRefusal::LeaseUnreadable) => Ok(()),
            Err(refusal) => Err(StorageError::Corrupt(format!("artifact record: {refusal}"))),
        }
    }

    /// Whether the record's actor may have asked for it under a lease
    /// issued by `issuer`, `None` when it was never issued: that issuer, or
    /// the person `turn` was for (the record's own turn), asking with a
    /// request of their own.
    fn asked_by(&self, issuer: Option<&ActionContext>, turn: Option<&ActionContext>) -> bool {
        issuer.is_some_and(|issuer| {
            issuer == &self.actor
                || turn.is_some_and(|turn| {
                    turn.principal_id() == self.actor.principal_id()
                        && turn.surface_id() == self.actor.surface_id()
                })
        })
    }
}

/// Who `command` runs for, while its `CommandIssued` is still in `current`.
fn command_actor<'a>(current: &'a CurrentLease, command: &LeaseId) -> Option<&'a ActionContext> {
    current.records().iter().find_map(|record| match record {
        LeaseRecord::CommandIssued { lease, actor, .. } if lease == command => Some(actor),
        _ => None,
    })
}

/// Why [`ArtifactRecord::admit`] refused a record.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum ArtifactRefusal {
    /// The conversation already records its most artifacts.
    Full,
    /// The record's lease is not the conversation's latest live agent lease
    /// or a command running under it, or its actor is not someone who asked
    /// under that lease.
    NotThisLease,
    /// The conversation's latest lease is of a kind this build cannot read.
    LeaseUnreadable,
    /// The record names a turn the conversation did not accept.
    UnknownTurn,
}
impl fmt::Display for ArtifactRefusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Full => "the conversation records its most artifacts",
            Self::NotThisLease => {
                "it names a lease that is not the latest live one or a command running under it, or nobody who asked under it"
            }
            Self::LeaseUnreadable => "the latest lease cannot be read",
            Self::UnknownTurn => "it names a turn the conversation did not accept",
        })
    }
}

/// What a conversation publishes now: the newest record of each name, in
/// the order those newest records were made.
pub fn published_files(artifacts: &[ArtifactRecord]) -> Vec<&ArtifactRecord> {
    let mut seen = std::collections::HashSet::new();
    let mut newest: Vec<&ArtifactRecord> = artifacts
        .iter()
        .rev()
        .filter(|record| seen.insert(record.name.as_str()))
        .collect();
    newest.reverse();
    newest
}

/// Whether every artifact `snapshot` saves stays within the conversation's
/// bound, names a turn it accepted, and, when it names the snapshot's latest
/// lease or a command that lease still records, was published under it as
/// [`ArtifactRecord::admit`] allows. A command still recorded
/// (`CommandIssued` kept until the command ends) must name that command's
/// actor. A saved snapshot keeps only the latest lease, so an artifact under
/// an earlier one, or under a command that has ended, is kept as written; a
/// record log replays each beside its lease and checks it in full.
pub(super) fn validate_saved(snapshot: &SessionSnapshot) -> Result<(), StorageError> {
    if snapshot.artifacts.len() > ArtifactRecord::MAX_PER_CONVERSATION {
        return Err(StorageError::Corrupt(
            "artifact record: more than one conversation records".into(),
        ));
    }
    let owed = &snapshot.unreleased;
    if owed.len() > ArtifactRecord::MAX_PER_CONVERSATION
        || owed
            .iter()
            .enumerate()
            .any(|(index, file)| owed[..index].contains(file))
    {
        return Err(StorageError::Corrupt(
            "artifact record: a removed file owes its release twice or too many do".into(),
        ));
    }
    let accepted: HashMap<&ExecutionId, &ActionContext> = snapshot
        .invocations
        .iter()
        .map(|invocation| (&invocation.request.execution_id, &invocation.actor))
        .collect();
    let named_turn_unknown = snapshot.artifacts.iter().any(|artifact| {
        artifact
            .turn
            .as_ref()
            .is_some_and(|turn| !accepted.contains_key(turn))
    });
    if named_turn_unknown {
        return Err(StorageError::Corrupt(format!(
            "artifact record: {}",
            ArtifactRefusal::UnknownTurn
        )));
    }
    let Some(latest) = snapshot.lease.as_ref() else {
        return Ok(());
    };
    // Who the latest lease was issued to, or `None` when it was refused and
    // so published nothing. One this build cannot read is not checked.
    let (lease, issuer) = match latest.state() {
        CurrentLeaseState::Unreadable { .. } => return Ok(()),
        CurrentLeaseState::Held(lease) => (lease.id(), latest.issued_by()),
        CurrentLeaseState::Refused { .. } => match latest.records().first() {
            Some(LeaseRecord::Refused { lease, .. }) => (lease, None),
            _ => return Ok(()),
        },
    };
    let unproven = snapshot.artifacts.iter().any(|artifact| {
        let turn = artifact
            .turn
            .as_ref()
            .and_then(|turn| accepted.get(turn).copied());
        if &artifact.lease == lease {
            return !artifact.asked_by(issuer, turn);
        }
        // A command still in the saved lease: its actor has to be the one
        // the command was issued for. Once the command ends, that record is
        // gone and the file is historical.
        command_actor(latest, &artifact.lease).is_some_and(|actor| actor != &artifact.actor)
    });
    if unproven {
        return Err(StorageError::Corrupt(format!(
            "artifact record: {}",
            ArtifactRefusal::NotThisLease
        )));
    }
    Ok(())
}

#[cfg(test)]
#[path = "../../../../tests/application/agent_execution/sessions/artifacts.rs"]
mod tests;

pub(super) fn remove(
    artifacts: &mut Vec<ArtifactRecord>,
    file: &PublishedFile,
) -> Vec<(usize, ArtifactRecord)> {
    let names: Vec<ArtifactName> = artifacts
        .iter()
        .filter(|record| &record.file == file)
        .map(|record| record.name.clone())
        .collect();
    let mut removed = Vec::new();
    let mut kept = Vec::with_capacity(artifacts.len());
    for (index, record) in artifacts.drain(..).enumerate() {
        if &record.file == file || names.contains(&record.name) {
            removed.push((index, record));
        } else {
            kept.push(record);
        }
    }
    *artifacts = kept;
    removed
}

/// Remove `file` as [`remove`] does, then owe a release for each removed file
/// that no remaining record and no prompt names. Answers the removed records
/// and how many files it added to [`SessionSnapshot::unreleased`].
pub(super) fn remove_owing(
    snapshot: &mut SessionSnapshot,
    file: &PublishedFile,
) -> (Vec<(usize, ArtifactRecord)>, usize) {
    let removed = remove(&mut snapshot.artifacts, file);
    let before = snapshot.unreleased.len();
    for (_, record) in &removed {
        let candidate = &record.file;
        if !snapshot.unreleased.contains(candidate)
            && !snapshot
                .artifacts
                .iter()
                .any(|kept| &kept.file == candidate)
            && !snapshot.prompt_names(candidate)
        {
            snapshot.unreleased.push(candidate.clone());
        }
    }
    (removed, snapshot.unreleased.len() - before)
}

/// Whether a release is owed for `file`: no record and no prompt holds it.
pub(super) fn owned(snapshot: &SessionSnapshot, file: &PublishedFile) -> bool {
    snapshot.prompt_names(file) || snapshot.artifacts.iter().any(|record| &record.file == file)
}
