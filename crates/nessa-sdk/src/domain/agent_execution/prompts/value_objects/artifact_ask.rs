#![deny(missing_docs)]

use crate::domain::agent_execution::ExecutionError;
use std::fmt;

/// The identity of one artifact in a conversation: minted, 128 bits at
/// random, by the first record of a name, kept by every later version of
/// that name, and never given to another artifact, so a name published
/// again after its artifact was removed is another artifact.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ArtifactId([u8; 16]);
impl ArtifactId {
    /// Characters in its text form: 32 lowercase hexadecimal digits.
    pub const TEXT_BYTES: usize = 32;
    /// Most versions one artifact holds.
    pub const MAX_VERSIONS: u32 = 200;

    /// The id these random bytes make.
    pub fn from_bytes(bytes: [u8; 16]) -> Self {
        Self(bytes)
    }
    /// Read the text form: `None` for anything but 32 lowercase hexadecimal
    /// digits.
    pub fn read(value: &str) -> Option<Self> {
        let raw = value.as_bytes();
        if raw.len() != Self::TEXT_BYTES {
            return None;
        }
        let digit = |byte: u8| match byte {
            b'0'..=b'9' => byte - b'0',
            _ => byte - b'a' + 10,
        };
        let text = value.as_bytes();
        let mut bytes = [0; 16];
<<<<<<< HEAD
        for (index, byte) in bytes.iter_mut().enumerate() {
            *byte = digit(text[index * 2]) << 4 | digit(text[index * 2 + 1]);
=======
        for (byte, [high, low]) in bytes.iter_mut().zip(raw.as_chunks::<2>().0) {
            *byte = (nibble(*high)? << 4) | nibble(*low)?;
>>>>>>> origin/main
        }
        Some(Self(bytes))
    }
}

fn nibble(digit: u8) -> Option<u8> {
    match digit {
        b'0'..=b'9' => Some(digit - b'0'),
        b'a'..=b'f' => Some(digit - b'a' + 10),
        _ => None,
    }
}
impl fmt::Display for ArtifactId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.iter().try_for_each(|byte| write!(f, "{byte:02x}"))
    }
}

/// The artifact a person's message asks the agent about: which one, the
/// version they were looking at, and the passage or comment thread they
/// asked from.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct ArtifactAsk {
    artifact: ArtifactId,
    version: u32,
    quote: Option<Box<str>>,
    comment: Option<ArtifactId>,
}
impl ArtifactAsk {
    /// Most UTF-8 bytes of a quoted passage.
    pub const MAX_QUOTE_BYTES: usize = 2048;

    /// Ask about `version` of `artifact`, quoting `quote`, from `comment`.
    ///
    /// # Errors
    ///
    /// [`ExecutionError::InvalidArtifactReference`] for an identity that is
    /// not 32 lowercase hexadecimal digits or a version outside 1 to
    /// [`ArtifactId::MAX_VERSIONS`]; [`ExecutionError::EmptyValue`] for an empty
    /// quote; [`ExecutionError::ValueTooLong`] past [`Self::MAX_QUOTE_BYTES`].
    ///
    /// # Examples
    ///
    /// ```
    /// use nessa_sdk::domain::agent_execution::prompts::ArtifactAsk;
    ///
    /// let ask = ArtifactAsk::new("0123456789abcdef0123456789abcdef", 2, Some("One."), None)?;
    /// assert_eq!(ask.version(), 2);
    /// assert!(ArtifactAsk::new("not-an-id", 1, None, None).is_err());
    /// # Ok::<(), nessa_sdk::domain::agent_execution::ExecutionError>(())
    /// ```
    pub fn new(
        artifact: &str,
        version: u32,
        quote: Option<&str>,
        comment: Option<&str>,
    ) -> Result<Self, ExecutionError> {
        let invalid = || ExecutionError::InvalidArtifactReference;
        let artifact = ArtifactId::read(artifact).ok_or_else(invalid)?;
        if !(1..=ArtifactId::MAX_VERSIONS).contains(&version) {
            return Err(invalid());
        }
        let comment = comment
            .map(|comment| ArtifactId::read(comment).ok_or_else(invalid))
            .transpose()?;
        if let Some(quote) = quote {
            if quote.is_empty() {
                return Err(ExecutionError::EmptyValue("artifact quote"));
            }
            if quote.len() > Self::MAX_QUOTE_BYTES {
                return Err(ExecutionError::ValueTooLong {
                    field: "artifact quote",
                    max_bytes: Self::MAX_QUOTE_BYTES,
                });
            }
        }
        Ok(Self {
            artifact,
            version,
            quote: quote.map(Into::into),
            comment,
        })
    }
    /// The artifact's identity.
    pub fn artifact(&self) -> ArtifactId {
        self.artifact
    }
    /// The version the person was looking at.
    pub fn version(&self) -> u32 {
        self.version
    }
    /// The passage the person selected, exactly as selected.
    pub fn quote(&self) -> Option<&str> {
        self.quote.as_deref()
    }
    /// The comment thread the person asked from, in the same 128-bit text
    /// form as an artifact's identity.
    pub fn comment(&self) -> Option<String> {
        self.comment.map(|comment| comment.to_string())
    }
}

/// What the conversation lists for an asked artifact when its turn is given
/// to the agent.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ArtifactShown {
    /// The conversation lists it: its name, media type and newest version.
    Listed {
        /// Its published name.
        name: Box<str>,
        /// Its newest version's media type.
        media_type: Box<str>,
        /// Its newest version.
        newest: u32,
    },
    /// The conversation no longer lists it.
    Removed,
}
