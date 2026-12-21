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
//! build both ways (`docs/state/services/gateway/artifact-edits.md`) when it
//! would be the first version of its name. A record an installed app wrote
//! ([`ArtifactSource::App`]) names the app beside the person in its actor and
//! follows the same identity, version and room rules; which app may write
//! into which conversation, and for whom, is the caller's to decide before
//! it asks. A record past
//! [`ArtifactRecord::MAX_PER_CONVERSATION`] is refused, never made room for;
//! only the owner's unpublish takes records out. An artifact recorded under a lease this build cannot read is
//! kept as written, as that lease's own records are.
use super::{
    CurrentLease, CurrentLeaseState, EnvironmentPath, LeaseRecord, SessionSnapshot, StorageError,
};
use crate::application::agent_execution::permissions::ActionContext;
pub use crate::domain::agent_execution::prompts::ArtifactId;
use crate::domain::agent_execution::{
    executions::ExecutionId,
    leases::{LeaseId, LeasePhase},
};
use crate::domain::common::value_objects::{MediaType, Sha256Digest};
use nessa_types::app_identity::ExtensionAppId;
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
    /// A replacement lists more than [`ArtifactReplacement::MAX_BLOCKS`]
    /// blocks, or not in ascending order.
    Replacement,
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
            Self::Replacement => write!(
                f,
                "a replacement lists at most {} blocks, ascending",
                ArtifactReplacement::MAX_BLOCKS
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

impl ArtifactId {
    /// Read the text form; [`ArtifactValueError::Id`] for anything but 32
    /// lowercase hexadecimal digits.
    pub fn parse(value: &str) -> Result<Self, ArtifactValueError> {
        Self::read(value).ok_or(ArtifactValueError::Id)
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
    /// theirs (`artifact.revise`): never the first version of a name.
    Person,
    /// Written by the installed app `app` for the person in the record's
    /// actor (`artifact.save` on the app's own session). The person is the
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

/// What a write asks of the artifact it records a version of, decided under
/// the session lock from the facts the conversation owns: the newest version
/// of the artifact, the write receipts, and the request's own fields
/// (`docs/state/services/gateway/artifact-edits.md`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ArtifactWrite {
    /// `publish_file` naming no artifact: the first version of a name, or the
    /// next version of a plain output. Over a document or page it is
    /// [`ArtifactRecordError::ReplaceRequired`].
    ///
    /// [`ArtifactRecordError::ReplaceRequired`]: super::ArtifactRecordError::ReplaceRequired
    Publish,
    /// A whole new version of `id` built on version `base`, which must be the
    /// newest: the agent's `publish_file` naming the artifact, or the
    /// person's `artifact.revise`.
    Whole {
        /// The artifact.
        id: ArtifactId,
        /// The version the bytes were built on.
        base: u32,
        /// Who writes it, and so which rules hold.
        by: WholeWriter,
        /// Set when the writer said it replaces content: what it overrides.
        replace: Option<ArtifactReplacement>,
    },
    /// The agent's `edit_artifact`: the bytes are the newest version as read
    /// at version `from` with the edits applied, recorded only while `from`
    /// is still the newest.
    Patch {
        /// The artifact.
        id: ArtifactId,
        /// The version the edits were applied to.
        from: u32,
        /// The comment thread the agent made the edit for, recorded as the
        /// version's cause. Whether the thread is still there is the comment
        /// store's to say, checked by the caller under the session lock.
        comment: Option<ArtifactId>,
    },
}

/// Who writes a whole version.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WholeWriter {
    /// The agent's `publish_file`: over a document or page it must say
    /// replace.
    Agent,
    /// The person's `artifact.revise`: only of a document or page.
    Person,
}

/// A version recorded as an explicit replacement: the blocks of the version
/// it was built on that it overrides, by index, blank-line separated, so the
/// audit names what was taken over.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ArtifactReplacement {
    overridden: Box<[u32]>,
}
impl ArtifactReplacement {
    /// Most block indices one replacement lists.
    pub const MAX_BLOCKS: usize = 4096;
    /// Listed last when more blocks were overridden than a list holds: every
    /// block after the one before it is counted as overridden.
    pub const REST: u32 = u32::MAX;

    /// The replacement of `base` by `new`: every block of `base` that `new`
    /// does not keep at the same index, at most [`Self::MAX_BLOCKS`].
    pub fn between(base: &[u8], new: &[u8]) -> Self {
        let before = blocks(base);
        let after = blocks(new);
        let mut overridden: Vec<u32> = before
            .iter()
            .enumerate()
            .filter(|(index, block)| after.get(*index) != Some(*block))
            .map(|(index, _)| u32::try_from(index).unwrap_or(Self::REST))
            .take(Self::MAX_BLOCKS.saturating_add(1))
            .collect();
        if overridden.len() > Self::MAX_BLOCKS {
            overridden.truncate(Self::MAX_BLOCKS.saturating_sub(1));
            overridden.push(Self::REST);
        }
        Self {
            overridden: overridden.into_boxed_slice(),
        }
    }
    /// Read a stored list; [`ArtifactValueError::Replacement`] past
    /// [`Self::MAX_BLOCKS`] or out of order.
    pub fn from_overridden(overridden: Vec<u32>) -> Result<Self, ArtifactValueError> {
        if overridden.len() > Self::MAX_BLOCKS
            || overridden.windows(2).any(|pair| pair[0] >= pair[1])
        {
            return Err(ArtifactValueError::Replacement);
        }
        Ok(Self {
            overridden: overridden.into_boxed_slice(),
        })
    }
    /// The overridden blocks, by index, ascending.
    pub fn overridden(&self) -> &[u32] {
        &self.overridden
    }
}

fn blocks(text: &[u8]) -> Vec<&[u8]> {
    let mut blocks = Vec::new();
    let mut start = 0;
    let mut index = 0;
    while index < text.len() {
        if text[index..].starts_with(b"\n\n") {
            blocks.push(&text[start..index]);
            while index < text.len() && text[index] == b'\n' {
                index += 1;
            }
            start = index;
        } else {
            index += 1;
        }
    }
    let mut end = text.len();
    while end > start && text[end - 1] == b'\n' {
        end -= 1;
    }
    if start < end {
        blocks.push(&text[start..end]);
    }
    blocks
}

/// Whether a version of this media type is a document (markdown) or a page
/// (HTML), whose writes follow [`ArtifactWrite`]'s rules.
pub fn is_document(media_type: &MediaType) -> bool {
    matches!(media_type.as_str(), "text/markdown" | "text/html")
}

/// The answer a write got, kept by the conversation after its artifact is
/// removed, so the same request again is answered with it before anything
/// else is decided. Keyed by who asked and the request they asked with.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ArtifactReceipt {
    /// The principal who asked.
    pub principal: Box<str>,
    /// The request they asked with.
    pub request: Box<str>,
    /// What it recorded.
    pub recorded: ArtifactRecorded,
}
impl ArtifactReceipt {
    /// Most receipts a conversation keeps; the oldest goes first.
    pub const MAX_PER_CONVERSATION: usize = 4096;

    fn answers(&self, actor: &ActionContext, request: &str) -> bool {
        &*self.principal == actor.principal_id() && &*self.request == request
    }
}

pub(super) fn keep_receipt(
    receipts: &mut Vec<ArtifactReceipt>,
    record: &ArtifactRecord,
) -> Option<ArtifactReceipt> {
    let request = record.request.as_deref()?;
    if receipts
        .iter()
        .any(|receipt| receipt.answers(&record.actor, request))
    {
        return None;
    }
    receipts.push(ArtifactReceipt {
        principal: record.actor.principal_id().into(),
        request: request.into(),
        recorded: record.recorded(),
    });
    (receipts.len() > ArtifactReceipt::MAX_PER_CONVERSATION).then(|| receipts.remove(0))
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
    /// What the write asks of the artifact.
    pub write: ArtifactWrite,
    /// The request the actor asked with, when the write is one a retry may
    /// send again: the conversation keeps its answer as a receipt.
    pub request: Option<Box<str>>,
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
    /// Set when it was recorded as an explicit replacement of the version
    /// before it: the audit of what it overrode.
    pub replaced: Option<ArtifactReplacement>,
    /// The request its actor asked with, when its write keeps a receipt.
    pub request: Option<Box<str>>,
    /// The comment thread an agent's edit was made for, in the same 128-bit
    /// text form as an artifact's identity: the cause the thread's "Edited"
    /// rows are read from.
    pub comment: Option<ArtifactId>,
}
impl ArtifactRecord {
    /// The turn its source names, for a file published under a lease while
    /// a turn ran.
    pub fn turn(&self) -> Option<&ExecutionId> {
        match &self.source {
            ArtifactSource::Lease { turn, .. } => turn.as_ref(),
            ArtifactSource::Person | ArtifactSource::App { .. } => None,
        }
    }

    /// Most artifacts one conversation records. Another is refused rather
    /// than an earlier one dropped.
    pub const MAX_PER_CONVERSATION: usize = 1024;

    /// Most versions of one artifact. Another is refused rather than an
    /// earlier one dropped; the schema's `ArtifactVersion` maximum.
    pub const MAX_VERSIONS: u32 = ArtifactId::MAX_VERSIONS;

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
            ArtifactSource::Person => return self.admit_person(snapshot),
            ArtifactSource::App { .. } => return self.admit_written(snapshot),
            ArtifactSource::Lease { lease, turn } => (lease, turn),
        };
        let current = snapshot
            .lease
            .as_ref()
            .ok_or(ArtifactRefusal::NotThisLease)?;
        let under_command = live_under(current, lease)?;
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

    fn admit_person(&self, snapshot: &SessionSnapshot) -> Result<(), ArtifactRefusal> {
        if self.version < 2 {
            return Err(ArtifactRefusal::PersonSource);
        }
        self.admit_written(snapshot)
    }

    fn admit_written(&self, snapshot: &SessionSnapshot) -> Result<(), ArtifactRefusal> {
        if self.version > Self::MAX_VERSIONS {
            return Err(ArtifactRefusal::VersionCap);
        }
        if !self.follows(&snapshot.artifacts) {
            return Err(ArtifactRefusal::Identity);
        }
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

    /// What the conversation decides for this write after `snapshot`: the
    /// receipt of the same request, first of all; then the write's own
    /// rules against the newest version of the artifact it names
    /// ([`ArtifactWrite`]); then the record it makes, the next version of
    /// that artifact or version 1 of [`Self::fresh`].
    pub(super) fn decide(self, snapshot: &SessionSnapshot) -> Decision {
        if let Some(receipt) = self.request.as_deref().and_then(|request| {
            snapshot
                .receipts
                .iter()
                .find(|receipt| receipt.answers(&self.actor, request))
        }) {
            return Decision::Answered(receipt.recorded);
        }
        let artifacts = &snapshot.artifacts;
        let listed = |id: &ArtifactId| artifacts.iter().rev().find(|record| &record.id == id);
        let (newest, replaced, already, comment) = match &self.write {
            ArtifactWrite::Publish => {
                let newest = newest_of(artifacts, &self.name);
                let already = self.recorded_in(artifacts);
                if already.is_none()
                    && newest.is_some_and(|newest| is_document(newest.file.media_type()))
                {
                    return Decision::Refused(WriteRefusal::ReplaceRequired);
                }
                (newest, None, already, None)
            }
            ArtifactWrite::Whole {
                id,
                base,
                by,
                replace,
            } => {
                let Some(newest) = listed(id) else {
                    return Decision::Refused(WriteRefusal::NotFound);
                };
                let document = is_document(newest.file.media_type());
                if *by == WholeWriter::Person && !document {
                    return Decision::Refused(WriteRefusal::NotADocument);
                }
                if *base != newest.version {
                    return Decision::Refused(WriteRefusal::Stale);
                }
                if *by == WholeWriter::Agent && document && replace.is_none() {
                    return Decision::Refused(WriteRefusal::ReplaceRequired);
                }
                if newest.file == self.file {
                    return Decision::Answered(newest.recorded());
                }
                let replaced = if document { replace.clone() } else { None };
                (Some(newest), replaced, None, None)
            }
            ArtifactWrite::Patch { id, from, comment } => {
                let Some(newest) = listed(id) else {
                    return Decision::Refused(WriteRefusal::NotFound);
                };
                if !is_document(newest.file.media_type()) {
                    return Decision::Refused(WriteRefusal::NotADocument);
                }
                if *from != newest.version {
                    return Decision::Refused(WriteRefusal::Moved);
                }
                if newest.file == self.file {
                    return Decision::Answered(newest.recorded());
                }
                (Some(newest), None, None, *comment)
            }
        };
        if newest.is_some_and(|newest| newest.version >= ArtifactRecord::MAX_VERSIONS)
            && already.is_none()
        {
            return Decision::Refused(WriteRefusal::VersionCap);
        }
        if !held_room(artifacts, &self.file) {
            return Decision::Refused(WriteRefusal::Quota);
        }
        let already = already.map(ArtifactRecord::recorded);
        let (id, version, name) = match newest {
            Some(newest) => (
                newest.id,
                newest.version.saturating_add(1),
                newest.name.clone(),
            ),
            None => (self.fresh, 1, self.name),
        };
        Decision::Record {
            record: Box::new(ArtifactRecord {
                id,
                version,
                source: self.source,
                name,
                file: self.file,
                actor: self.actor,
                recorded_at_ms: self.recorded_at_ms,
                replaced,
                request: self.request,
                comment,
            }),
            already,
        }
    }
}

/// Most bytes the distinct files of one conversation's artifacts may hold
/// together: another file past it is refused `quota`.
pub const MAX_HELD_BYTES: u64 = 512 * 1024 * 1024;

fn held_room(artifacts: &[ArtifactRecord], file: &PublishedFile) -> bool {
    let mut seen: Vec<&PublishedFile> = Vec::new();
    let mut held = 0_u64;
    for record in artifacts {
        if !seen.contains(&&record.file) {
            seen.push(&record.file);
            held = held.saturating_add(record.file.size());
        }
    }
    seen.contains(&file) || held.saturating_add(file.size()) <= MAX_HELD_BYTES
}

/// What [`NewArtifact::decide`] found.
pub(super) enum Decision {
    /// The same request was answered before, or the write adds nothing to
    /// the newest version.
    Answered(ArtifactRecorded),
    /// Refused by the write's own rules; nothing is retained.
    Refused(WriteRefusal),
    /// The record to admit, and the same file already its name's newest by
    /// the same person, if it is.
    Record {
        record: Box<ArtifactRecord>,
        already: Option<ArtifactRecorded>,
    },
}

/// Why a write's own rules refused it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum WriteRefusal {
    NotFound,
    Stale,
    ReplaceRequired,
    NotADocument,
    Moved,
    VersionCap,
    Quota,
}

impl ArtifactRecord {
    /// The identity it was given.
    pub fn recorded(&self) -> ArtifactRecorded {
        ArtifactRecorded {
            id: self.id,
            version: self.version,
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

/// Whether `lease` is `current`'s live lease (`false`) or a command running
/// under it (`true`); refused otherwise.
pub(super) fn live_under(current: &CurrentLease, lease: &LeaseId) -> Result<bool, ArtifactRefusal> {
    match current.state() {
        CurrentLeaseState::Unreadable { .. } => Err(ArtifactRefusal::LeaseUnreadable),
        CurrentLeaseState::Refused { .. } => Err(ArtifactRefusal::NotThisLease),
        CurrentLeaseState::Held(held) if held.phase() != LeasePhase::Live => {
            Err(ArtifactRefusal::NotThisLease)
        }
        CurrentLeaseState::Held(held) if held.id() == lease => Ok(false),
        CurrentLeaseState::Held(held) if held.commands().contains(lease) => Ok(true),
        CurrentLeaseState::Held(_) => Err(ArtifactRefusal::NotThisLease),
    }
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
    /// A person's record would be the first version of its name.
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
            Self::PersonSource => "a person's version cannot be the first of its name",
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
    if snapshot.receipts.len() > ArtifactReceipt::MAX_PER_CONVERSATION
        || snapshot
            .receipts
            .iter()
            .enumerate()
            .any(|(index, receipt)| {
                snapshot.receipts[..index].iter().any(|earlier| {
                    earlier.principal == receipt.principal && earlier.request == receipt.request
                })
            })
    {
        return Err(StorageError::Corrupt(
            "artifact record: a receipt kept twice or too many kept".into(),
        ));
    }
    for (index, record) in snapshot.artifacts.iter().enumerate() {
        if matches!(record.source, ArtifactSource::Person) && record.version < 2 {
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
