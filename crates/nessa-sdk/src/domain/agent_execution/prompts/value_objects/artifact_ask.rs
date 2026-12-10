#![deny(missing_docs)]

use crate::domain::agent_execution::ExecutionError;

/// The artifact a person's message asks the agent about: which one, the
/// version they were looking at, and the passage or comment thread they
/// asked from.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct ArtifactAsk {
    artifact: Box<str>,
    version: u32,
    quote: Option<Box<str>>,
    comment: Option<Box<str>>,
}
impl ArtifactAsk {
    /// Most UTF-8 bytes of a quoted passage.
    pub const MAX_QUOTE_BYTES: usize = 2048;
    /// Most versions one artifact holds.
    pub const MAX_VERSION: u32 = 200;

    /// Ask about `version` of `artifact`, quoting `quote`, from `comment`.
    ///
    /// # Errors
    ///
    /// [`ExecutionError::InvalidArtifactReference`] for an identity that is
    /// not 32 lowercase hexadecimal digits or a version outside 1 to
    /// [`Self::MAX_VERSION`]; [`ExecutionError::EmptyValue`] for an empty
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
        if !is_identity(artifact) || !(1..=Self::MAX_VERSION).contains(&version) {
            return Err(ExecutionError::InvalidArtifactReference);
        }
        if comment.is_some_and(|comment| !is_identity(comment)) {
            return Err(ExecutionError::InvalidArtifactReference);
        }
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
            artifact: artifact.into(),
            version,
            quote: quote.map(Into::into),
            comment: comment.map(Into::into),
        })
    }
    /// The artifact's identity.
    pub fn artifact(&self) -> &str {
        &self.artifact
    }
    /// The version the person was looking at.
    pub fn version(&self) -> u32 {
        self.version
    }
    /// The passage the person selected, exactly as selected.
    pub fn quote(&self) -> Option<&str> {
        self.quote.as_deref()
    }
    /// The comment thread the person asked from.
    pub fn comment(&self) -> Option<&str> {
        self.comment.as_deref()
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

fn is_identity(value: &str) -> bool {
    value.len() == 32
        && value
            .bytes()
            .all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'))
}
