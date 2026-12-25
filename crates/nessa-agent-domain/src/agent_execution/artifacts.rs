//! The values an artifact's record and a fetch are made of, each with the
//! bounds it holds.
#![deny(missing_docs)]

use super::prompts::ArtifactId;
use crate::common::value_objects::{MediaType, Sha256Digest};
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

/// A path in an environment's file system, as text: a fetch's destination
/// as the agent asked for it, absolute or relative to the workspace, or
/// where the environment placed the file. Nonempty and at most
/// [`Self::MAX_BYTES`]; nothing else about it is read here, since only the
/// environment can say what it names.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct EnvironmentPath(Box<str>);
impl EnvironmentPath {
    /// Longest path, in bytes: the most an environment reads or answers.
    pub const MAX_BYTES: usize = nessa_types::leases::MAX_ENVIRONMENT_PATH_BYTES;

    /// Accept `value` when it is 1 to [`Self::MAX_BYTES`] bytes; otherwise
    /// [`ArtifactValueError::Path`].
    pub fn new(value: impl Into<String>) -> Result<Self, ArtifactValueError> {
        let value = value.into();
        if value.is_empty() || value.len() > Self::MAX_BYTES {
            return Err(ArtifactValueError::Path);
        }
        Ok(Self(value.into_boxed_str()))
    }
    /// The path as given.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl ArtifactId {
    /// Read the text form; [`ArtifactValueError::Id`] for anything but 32
    /// lowercase hexadecimal digits.
    pub fn parse(value: &str) -> Result<Self, ArtifactValueError> {
        Self::read(value).ok_or(ArtifactValueError::Id)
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
