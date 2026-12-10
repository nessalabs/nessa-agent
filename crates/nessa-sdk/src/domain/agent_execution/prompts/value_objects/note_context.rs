#![deny(missing_docs)]

use crate::domain::agent_execution::ExecutionError;

/// Under which authority a note was left: the conversation's owner, or
/// someone holding a share grant on it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NoteAuthor {
    /// The conversation's owner left it.
    Owner,
    /// Someone the conversation is shared with left it: a paired party under
    /// its grant, or a person a share reaches.
    Grant,
    /// An agent in another turn left it.
    Agent,
}

/// One note someone left in the conversation, as the model is given it with
/// the turn that takes it: who left it, from which surface, and what it says.
///
/// It travels with a user message, ahead of what the message says, and is
/// not part of what the person said: the conversation's records keep the
/// note, and the turn's saved message never holds it. Nothing here is
/// authenticated; the session builds it from a note it saved, which the host
/// admitted.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NoteContext {
    author: NoteAuthor,
    surface: Box<str>,
    text: Box<str>,
    about: Option<(Box<str>, Box<str>)>,
}
impl NoteContext {
    /// Most UTF-8 bytes of a note's text, the bound a note is left under.
    pub const MAX_TEXT_BYTES: usize = 8192;
    /// Most UTF-8 bytes of the surface it was left from, the bound a verified
    /// surface identity has.
    pub const MAX_SURFACE_BYTES: usize = 256;
    /// Most UTF-8 bytes of the kind a note is about, the bound a host mark's
    /// kind has.
    pub const MAX_ABOUT_KIND_BYTES: usize = 32;
    /// Most UTF-8 bytes of the key a note is about, the bound a host mark's
    /// key has.
    pub const MAX_ABOUT_KEY_BYTES: usize = 128;

    /// The note `text` left by `author` from `surface`.
    ///
    /// # Errors
    ///
    /// [`ExecutionError::EmptyValue`] for a blank surface or text;
    /// [`ExecutionError::ValueTooLong`] for a surface past
    /// [`Self::MAX_SURFACE_BYTES`] or a text past [`Self::MAX_TEXT_BYTES`].
    ///
    /// # Examples
    ///
    /// ```
    /// use nessa_sdk::domain::agent_execution::prompts::{NoteAuthor, NoteContext};
    ///
    /// let note = NoteContext::new(NoteAuthor::Grant, "phone", "Use the May figures")?;
    /// assert_eq!(note.author(), NoteAuthor::Grant);
    /// assert_eq!(note.surface(), "phone");
    /// assert_eq!(note.text(), "Use the May figures");
    /// assert!(NoteContext::new(NoteAuthor::Owner, "desktop", " ").is_err());
    /// # Ok::<(), nessa_sdk::domain::agent_execution::ExecutionError>(())
    /// ```
    pub fn new(author: NoteAuthor, surface: &str, text: &str) -> Result<Self, ExecutionError> {
        Ok(Self {
            author,
            surface: bounded(surface, "note surface", Self::MAX_SURFACE_BYTES)?,
            text: bounded(text, "note text", Self::MAX_TEXT_BYTES)?,
            about: None,
        })
    }
    /// The same note, naming what the host left it about: the `kind` and
    /// `key` of its host mark, such as an issue comment. The words stay the
    /// author's own; what they are about travels beside them.
    ///
    /// # Errors
    ///
    /// [`ExecutionError::EmptyValue`] for a blank kind or key;
    /// [`ExecutionError::ValueTooLong`] past [`Self::MAX_ABOUT_KIND_BYTES`]
    /// or [`Self::MAX_ABOUT_KEY_BYTES`].
    pub fn about(self, kind: &str, key: &str) -> Result<Self, ExecutionError> {
        Ok(Self {
            about: Some((
                bounded(kind, "note about kind", Self::MAX_ABOUT_KIND_BYTES)?,
                bounded(key, "note about key", Self::MAX_ABOUT_KEY_BYTES)?,
            )),
            ..self
        })
    }
    /// What the host left it about, as `(kind, key)`; `None` for a note a
    /// person or agent left directly.
    pub fn subject(&self) -> Option<(&str, &str)> {
        self.about
            .as_ref()
            .map(|(kind, key)| (kind.as_ref(), key.as_ref()))
    }
    /// Under which authority it was left.
    pub fn author(&self) -> NoteAuthor {
        self.author
    }
    /// The surface it was left from.
    pub fn surface(&self) -> &str {
        &self.surface
    }
    /// What it says, exactly as left.
    pub fn text(&self) -> &str {
        &self.text
    }
}

fn bounded(value: &str, field: &'static str, max_bytes: usize) -> Result<Box<str>, ExecutionError> {
    if value.trim().is_empty() {
        return Err(ExecutionError::EmptyValue(field));
    }
    if value.len() > max_bytes {
        return Err(ExecutionError::ValueTooLong { field, max_bytes });
    }
    Ok(value.into())
}
