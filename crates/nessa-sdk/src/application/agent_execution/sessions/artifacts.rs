//! Artifact records in a conversation's stream: a file an agent published
//! under a lease, collected and held by the conversation, as one version of
//! the artifact its name lists.
//!
//! ```text
//! NewArtifact ──identify(records)──▶ ArtifactRecord ──admit(snapshot)──▶ appended to SessionSnapshot::artifacts
//!                                                        │
//!                                                        └─▶ ArtifactRefusal ──▶ ArtifactRecordError (commit)
//!                                                                            └──▶ StorageError::Corrupt (read back)
//! ```
//!
//! Arrows are the one rule both paths ask: a record is committed only while
//! the lease it names is the conversation's latest and still live, or a
//! command running under that lease, and its actor is that lease's issuer
//! or the person of the turn it names — for a command, the person the
//! command runs for — and its id and version follow the records before it
//! (the next version of its name's artifact, or version 1 of a new id); the
//! same rule reads it back. A record a person wrote is refused by this
//! build both ways (`docs/state/services/gateway/artifact-edits.md`). A record past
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
    /// An artifact id is not 32 lowercase hexadecimal digits.
    Id,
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
            Self::Id => write!(
                f,
                "an artifact id must be {} lowercase hexadecimal digits",
                ArtifactId::TEXT_BYTES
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

/// The identity of one artifact in a conversation: minted, 128 bits at
/// random, by the first record of a name, kept by every later version of
/// that name, and never given to another artifact, so a name published
/// again after its artifact was removed is another artifact.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ArtifactId([u8; 16]);
impl ArtifactId {
    /// Characters in its text form: 32 lowercase hexadecimal digits.
    pub const TEXT_BYTES: usize = 32;

    /// The id these random bytes make.
    pub fn from_bytes(bytes: [u8; 16]) -> Self {
        Self(bytes)
    }
    /// Read the text form; [`ArtifactValueError::Id`] for anything but 32
    /// lowercase hexadecimal digits.
    pub fn parse(value: &str) -> Result<Self, ArtifactValueError> {
        if value.len() != Self::TEXT_BYTES
            || !value
                .bytes()
                .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
        {
            return Err(ArtifactValueError::Id);
        }
        let mut bytes = [0; 16];
        for (index, byte) in bytes.iter_mut().enumerate() {
            *byte = u8::from_str_radix(&value[index * 2..index * 2 + 2], 16)
                .map_err(|_| ArtifactValueError::Id)?;
        }
        Ok(Self(bytes))
    }
}
impl fmt::Display for ArtifactId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.iter().try_for_each(|byte| write!(f, "{byte:02x}"))
    }
}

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
    /// theirs. This build admits none ([`ArtifactRecordError::PersonSource`]).
    ///
    /// [`ArtifactRecordError::PersonSource`]: super::ArtifactRecordError::PersonSource
    Person,
}

/// A file to record in a conversation, before the conversation gives it
/// its identity: the next version of the artifact its name is listed
/// under, or a new artifact with `fresh` as its id.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NewArtifact {
    /// Where it came from.
    pub source: ArtifactSource,
    /// The name it is published under, for people only.
    pub name: ArtifactName,
    /// What the file is.
    pub file: PublishedFile,
    /// Who asked for it.
    pub actor: ActionContext,
    /// When it was asked to be recorded, in milliseconds since the Unix
    /// epoch.
    pub recorded_at_ms: u64,
    /// A random id, taken only when its name lists no artifact.
    pub fresh: ArtifactId,
}

/// The identity a recorded file was given.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ArtifactRecorded {
    /// The artifact it is a version of.
    pub id: ArtifactId,
    /// Its version: 1 for the record that minted the id, then one more for
    /// each later record of it.
    pub version: u32,
}

/// One artifact the conversation recorded: a file, read, verified by its
/// digest and kept. Committed to the conversation's stream after the file
/// is held, never before, and kept as history when the hold is later let
/// go.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ArtifactRecord {
    /// The artifact it is a version of.
    pub id: ArtifactId,
    /// Which version of it: versions of one artifact are 1, 2, 3, ... in
    /// the order they were recorded.
    pub version: u32,
    /// Where it came from.
    pub source: ArtifactSource,
    /// The name it was published under, for people only. Every version of
    /// one artifact has the same name.
    pub name: ArtifactName,
    /// What the file is.
    pub file: PublishedFile,
    /// Who asked for it: the lease's issuer, for a file its work published;
    /// or the person of the source's turn, with their own request, for a
    /// file that turn's agent asked to publish under the lease.
    pub actor: ActionContext,
    /// When it was recorded, in milliseconds since the Unix epoch.
    pub recorded_at_ms: u64,
}
impl ArtifactRecord {
    /// The turn its source names, for a file published under a lease while
    /// a turn ran.
    pub fn turn(&self) -> Option<&ExecutionId> {
        match &self.source {
            ArtifactSource::Lease { turn, .. } => turn.as_ref(),
            ArtifactSource::Person => None,
        }
    }

    /// Most artifacts one conversation records. Another is refused rather
    /// than an earlier one dropped.
    pub const MAX_PER_CONVERSATION: usize = 1024;

    /// Most versions of one artifact. Another is refused rather than an
    /// earlier one dropped; the schema's `ArtifactVersion` maximum.
    pub const MAX_VERSIONS: u32 = 200;

    /// Whether `self` and `other` are one record: the same file from the
    /// same source, asked for by the same person (principal and surface),
    /// whatever request each asked with, whatever identity and time each
    /// was given.
    pub fn is_same_record(&self, other: &Self) -> bool {
        self.source == other.source
            && self.file == other.file
            && same_person(&self.actor, &other.actor)
    }

    /// Whether `self` follows `earlier` as the next version of the artifact
    /// its name lists, or, when its name lists none, as version 1 of an id
    /// no earlier record has.
    fn follows(&self, earlier: &[Self]) -> bool {
        if self.version > Self::MAX_VERSIONS {
            return false;
        }
        match newest_of(earlier, &self.name) {
            Some(newest) => {
                self.id == newest.id && newest.version.checked_add(1) == Some(self.version)
            }
            None => self.version == 1 && !earlier.iter().any(|record| record.id == self.id),
        }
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
        let (lease, turn) = match &self.source {
            ArtifactSource::Person => return Err(ArtifactRefusal::PersonSource),
            ArtifactSource::Lease { lease, turn } => (lease, turn),
        };
        let current = snapshot
            .lease
            .as_ref()
            .ok_or(ArtifactRefusal::NotThisLease)?;
        let under_command = match current.state() {
            CurrentLeaseState::Unreadable { .. } => return Err(ArtifactRefusal::LeaseUnreadable),
            CurrentLeaseState::Refused { .. } => return Err(ArtifactRefusal::NotThisLease),
            CurrentLeaseState::Held(held) => {
                if held.phase() != LeasePhase::Live {
                    return Err(ArtifactRefusal::NotThisLease);
                }
                if held.id() == lease {
                    false
                } else if held.commands().contains(lease) {
                    true
                } else {
                    return Err(ArtifactRefusal::NotThisLease);
                }
            }
        };
        let turn = match turn {
            Some(turn) => Some(turn_actor(turn).ok_or(ArtifactRefusal::UnknownTurn)?),
            None => None,
        };
        let asked = if under_command {
            command_actor(current, lease) == Some(&self.actor)
        } else {
            self.asked_by(current.issued_by(), turn.as_ref())
        };
        if !asked {
            return Err(ArtifactRefusal::NotThisLease);
        }
        if self.version > Self::MAX_VERSIONS {
            return Err(ArtifactRefusal::VersionCap);
        }
        if !self.follows(&snapshot.artifacts) {
            return Err(ArtifactRefusal::Identity);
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
        if !self.follows(&snapshot.artifacts) {
            return Err(StorageError::Corrupt(format!(
                "artifact record: {}",
                ArtifactRefusal::Identity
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
            issuer == &self.actor || turn.is_some_and(|turn| same_person(turn, &self.actor))
        })
    }
}

fn same_person(one: &ActionContext, other: &ActionContext) -> bool {
    one.principal_id() == other.principal_id() && one.surface_id() == other.surface_id()
}

fn newest_of<'a>(
    artifacts: &'a [ArtifactRecord],
    name: &ArtifactName,
) -> Option<&'a ArtifactRecord> {
    artifacts.iter().rev().find(|record| &record.name == name)
}

impl NewArtifact {
    /// The record of this file `artifacts` already make its name's newest:
    /// the same file from the same source, asked for by the same person.
    /// Recorded again, it would add nothing, and the first one's request
    /// stands; an older record of the name does not count, so bytes
    /// published again after other bytes of that name are recorded again.
    pub fn recorded_in<'a>(&self, artifacts: &'a [ArtifactRecord]) -> Option<&'a ArtifactRecord> {
        newest_of(artifacts, &self.name).filter(|newest| {
            newest.source == self.source
                && newest.file == self.file
                && same_person(&newest.actor, &self.actor)
        })
    }

    /// The record this file makes after `artifacts`: the next version of
    /// the artifact its name lists, or version 1 of [`Self::fresh`].
    pub fn identify(self, artifacts: &[ArtifactRecord]) -> ArtifactRecord {
        let (id, version) = match newest_of(artifacts, &self.name) {
            Some(newest) => (newest.id, newest.version.saturating_add(1)),
            None => (self.fresh, 1),
        };
        ArtifactRecord {
            id,
            version,
            source: self.source,
            name: self.name,
            file: self.file,
            actor: self.actor,
            recorded_at_ms: self.recorded_at_ms,
        }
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
    /// A person wrote the record, which this build admits from nobody.
    PersonSource,
    /// Its id and version do not follow the records before it.
    Identity,
    /// The artifact already has its most versions.
    VersionCap,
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
            Self::PersonSource => "a person wrote it, which this build does not admit",
            Self::VersionCap => "the artifact has its most versions",
            Self::Identity => {
                "its id and version are not the next version of its name's artifact or a new id at version 1"
            }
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
    let comments_owed = &snapshot.comments_owed;
    if comments_owed.len() > ArtifactRecord::MAX_PER_CONVERSATION
        || comments_owed
            .iter()
            .enumerate()
            .any(|(index, id)| comments_owed[..index].contains(id))
        || snapshot
            .artifacts
            .iter()
            .any(|record| comments_owed.contains(&record.id))
    {
        return Err(StorageError::Corrupt(
            "artifact record: comments owed a removal twice, too many, or for a listed artifact"
                .into(),
        ));
    }
    for (index, record) in snapshot.artifacts.iter().enumerate() {
        if matches!(record.source, ArtifactSource::Person) {
            return Err(StorageError::Corrupt(format!(
                "artifact record: {}",
                ArtifactRefusal::PersonSource
            )));
        }
        if !record.follows(&snapshot.artifacts[..index]) {
            return Err(StorageError::Corrupt(format!(
                "artifact record: {}",
                ArtifactRefusal::Identity
            )));
        }
    }
    let accepted: HashMap<&ExecutionId, &ActionContext> = snapshot
        .invocations
        .iter()
        .map(|invocation| (&invocation.request.execution_id, &invocation.actor))
        .collect();
    let named_turn_unknown = snapshot.artifacts.iter().any(|artifact| {
        artifact
            .turn()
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
        let ArtifactSource::Lease {
            lease: published_under,
            turn,
        } = &artifact.source
        else {
            return false;
        };
        let turn = turn.as_ref().and_then(|turn| accepted.get(turn).copied());
        if published_under == lease {
            return !artifact.asked_by(issuer, turn);
        }
        command_actor(latest, published_under).is_some_and(|actor| actor != &artifact.actor)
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
    artifact: &ArtifactId,
) -> Vec<(usize, ArtifactRecord)> {
    let mut removed = Vec::new();
    let mut kept = Vec::with_capacity(artifacts.len());
    for (index, record) in artifacts.drain(..).enumerate() {
        if &record.id == artifact {
            removed.push((index, record));
        } else {
            kept.push(record);
        }
    }
    *artifacts = kept;
    removed
}

/// Remove every version of `artifact` as [`remove`] does, then owe a
/// release for each removed file that no remaining record and no prompt
/// names. Answers the removed records and how many files it added to
/// [`SessionSnapshot::unreleased`].
pub(super) fn remove_owing(
    snapshot: &mut SessionSnapshot,
    artifact: &ArtifactId,
) -> (Vec<(usize, ArtifactRecord)>, usize) {
    let removed = remove(&mut snapshot.artifacts, artifact);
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
