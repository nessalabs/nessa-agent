//! What an artifact and its versions are made of, and which agent may write
//! one: a write under a lease happens only while that lease is the
//! conversation's latest and still live, or a command running under it, and
//! its actor is that lease's issuer, the person of the turn it names, or the
//! person the command runs for. The versions themselves are kept outside the
//! conversation.
use super::{
    CurrentLease, CurrentLeaseState, EnvironmentPath, LeaseRecord, SessionSnapshot, StorageFuture,
};
use crate::application::agent_execution::permissions::ActionContext;
pub use crate::domain::agent_execution::prompts::ArtifactId;
use crate::domain::agent_execution::{
    executions::ExecutionId,
    leases::{LeaseId, LeasePhase},
    prompts::{ArtifactAsk, ArtifactShown},
};
use crate::domain::common::value_objects::{MediaType, Sha256Digest};
use nessa_types::app_identity::ExtensionAppId;
use std::{error::Error, fmt};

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
    pub(super) fn admit(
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
#[path = "../../../../tests/application/agent_execution/sessions/artifacts.rs"]
mod tests;
