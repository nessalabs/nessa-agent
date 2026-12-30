#![deny(missing_docs)]

use super::ArtifactId;
use crate::agent_execution::ExecutionError;
use nessa_types::view_action::{is_view_action_id, MAX_VIEW_ACTION_ID_BYTES};
use std::fmt;

/// The identity of one view in a conversation: 128 bits its gateway made,
/// written the same way as an artifact's.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ViewId(ArtifactId);
impl ViewId {
    /// Characters in its text form: 32 lowercase hexadecimal digits.
    pub const TEXT_BYTES: usize = ArtifactId::TEXT_BYTES;

    /// The id these bytes make.
    pub fn from_bytes(bytes: [u8; 16]) -> Self {
        Self(ArtifactId::from_bytes(bytes))
    }
    /// Read the text form: `None` for anything but 32 lowercase hexadecimal
    /// digits.
    pub fn read(value: &str) -> Option<Self> {
        ArtifactId::read(value).map(Self)
    }
}
impl fmt::Display for ViewId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(f)
    }
}

/// Which version of a view a person had on screen: what its agent last made
/// of it, and how often a press on that has run its course since. Written
/// `revision.opening`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ViewVersion {
    revision: u32,
    opening: u32,
}
impl ViewVersion {
    /// Most characters in its text form.
    pub const MAX_TEXT_BYTES: usize = 21;

    /// The `opening`th time revision `revision` opened again. Revisions
    /// count from 1, and a revision that no press answered yet is at 0.
    ///
    /// # Errors
    ///
    /// [`ExecutionError::InvalidViewReference`] for revision 0.
    pub fn new(revision: u32, opening: u32) -> Result<Self, ExecutionError> {
        if revision == 0 {
            return Err(ExecutionError::InvalidViewReference);
        }
        Ok(Self { revision, opening })
    }
    /// Read the text form: `None` for anything it does not write.
    pub fn read(value: &str) -> Option<Self> {
        let (revision, opening) = value.split_once('.')?;
        let version = Self::new(revision.parse().ok()?, opening.parse().ok()?).ok()?;
        (version.to_string() == value).then_some(version)
    }
    /// What the agent last made of the view, counted from 1.
    pub fn revision(self) -> u32 {
        self.revision
    }
    /// How many presses on that revision have run their course.
    pub fn opening(self) -> u32 {
        self.opening
    }
}
impl fmt::Display for ViewVersion {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}.{}", self.revision, self.opening)
    }
}

/// The button a person pressed on a view, and the version of the view they
/// pressed it on. The message it belongs to is the press: its text is what
/// the button says to the agent. When the view showed other words than its
/// agent wrote, the press carries those words.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct ViewPress {
    view: ViewId,
    version: ViewVersion,
    action: Box<str>,
    words: Option<Box<str>>,
}
impl ViewPress {
    /// Most characters in a button's id.
    pub const MAX_ACTION_BYTES: usize = MAX_VIEW_ACTION_ID_BYTES;
    /// Most UTF-8 bytes of the words a press carries.
    pub const MAX_WORDS_BYTES: usize = 16_000;

    /// A press of `action` on `version` of `view`.
    ///
    /// # Errors
    ///
    /// [`ExecutionError::InvalidViewReference`] unless `action` is an id by
    /// [`Self::is_action`].
    ///
    /// # Examples
    ///
    /// ```
    /// use nessa_agent_domain::agent_execution::prompts::{ViewId, ViewPress, ViewVersion};
    ///
    /// let view = ViewId::read("0123456789abcdef0123456789abcdef").unwrap();
    /// let press = ViewPress::new(view, ViewVersion::new(2, 0)?, "send")?;
    /// assert_eq!(press.version().to_string(), "2.0");
    /// assert!(ViewPress::new(view, press.version(), "Send it").is_err());
    /// # Ok::<(), nessa_agent_domain::agent_execution::ExecutionError>(())
    /// ```
    pub fn new(view: ViewId, version: ViewVersion, action: &str) -> Result<Self, ExecutionError> {
        if !Self::is_action(action) {
            return Err(ExecutionError::InvalidViewReference);
        }
        Ok(Self {
            view,
            version,
            action: action.into(),
            words: None,
        })
    }
    /// This press, carrying the `words` the view showed in place of its
    /// agent's, or none when it showed the agent's own.
    ///
    /// # Errors
    ///
    /// [`ExecutionError::InvalidViewReference`] for words that say nothing or
    /// pass [`Self::MAX_WORDS_BYTES`].
    pub fn showing(self, words: Option<&str>) -> Result<Self, ExecutionError> {
        if words.is_some_and(|words| words.trim().is_empty() || words.len() > Self::MAX_WORDS_BYTES)
        {
            return Err(ExecutionError::InvalidViewReference);
        }
        Ok(Self {
            words: words.map(Into::into),
            ..self
        })
    }
    /// Whether `value` can name a button: 1 to [`Self::MAX_ACTION_BYTES`]
    /// lowercase letters, digits, `_` or `-`.
    pub fn is_action(value: &str) -> bool {
        is_view_action_id(value)
    }
    /// The view.
    pub fn view(&self) -> ViewId {
        self.view
    }
    /// The version the person had on screen.
    pub fn version(&self) -> ViewVersion {
        self.version
    }
    /// The button's id.
    pub fn action(&self) -> &str {
        &self.action
    }
    /// The words the view showed, when they were not its agent's own.
    pub fn words(&self) -> Option<&str> {
        self.words.as_deref()
    }
}
