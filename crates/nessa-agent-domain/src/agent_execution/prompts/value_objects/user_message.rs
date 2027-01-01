#![deny(missing_docs)]

use super::{
    AnsweredAsk, AppModelContext, ArtifactAsk, ArtifactShown, CarriedHistory, MessageSender,
    NoteContext, PersonWords, ProjectRuleContext, PromptText, TurnOffer, UploadedFileReference,
    ViewPress,
};
use crate::{
    agent_execution::ExecutionError,
    common::value_objects::{ImageMediaType, Sha256Digest},
};

/// One image a user message refers to: what the bytes hash to, how they are
/// encoded, and how many there are. It never holds the bytes, so a message
/// stays small enough to compare, queue, and persist whole.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ImageReference {
    digest: Sha256Digest,
    media_type: ImageMediaType,
    size: u64,
}
impl ImageReference {
    /// Largest single image, in bytes.
    pub const MAX_BYTES: u64 = 5 * 1024 * 1024;

    /// Refer to `size` bytes of `media_type` hashing to `digest`. An empty image
    /// is [`ExecutionError::EmptyValue`]; one over [`Self::MAX_BYTES`] is
    /// [`ExecutionError::ValueTooLong`]. Nothing is read: whoever resolves the
    /// reference verifies that the bytes agree with it.
    pub fn new(
        digest: Sha256Digest,
        media_type: ImageMediaType,
        size: u64,
    ) -> Result<Self, ExecutionError> {
        if size == 0 {
            return Err(ExecutionError::EmptyValue("image"));
        }
        if size > Self::MAX_BYTES {
            return Err(ExecutionError::ValueTooLong {
                field: "image",
                max_bytes: Self::MAX_BYTES as usize,
            });
        }
        Ok(Self {
            digest,
            media_type,
            size,
        })
    }
    /// Digest of the image bytes.
    pub fn digest(&self) -> Sha256Digest {
        self.digest
    }
    /// Encoding of the image bytes.
    pub fn media_type(&self) -> ImageMediaType {
        self.media_type
    }
    /// Length of the image in bytes.
    pub fn size(&self) -> u64 {
        self.size
    }
}

/// One file a user message points the agent at by name, never by content.
///
/// Nessa runs the agent on the machine the message was written on, so a file
/// that is not an image does not travel: the message carries where it is and
/// the agent opens it itself, if it decides to. Nothing here is read — the path
/// is not resolved, followed, or checked for existence, because whether the
/// file is there is only true or false at the moment the agent opens it, which
/// is later than this and after a person has approved that read.
///
/// The invariants are about what a path *means*, and they are the value's own because the alternative is an adapter quietly mangling a path
/// into one that names a different file:
///
/// - It is absolute. A relative path means nothing without the directory it is
///   relative to, and the agent's is not the panel's.
/// - It holds no control character. No path needs one, and a path with one
///   cannot be shown to whoever approves the read, written into an audit
///   record, or read back out of a log as the same path.
/// - It ends in a file name, so there is something to call it. A path ending in
///   `/` names a directory.
/// - Every component below the root is a name: not empty, and not `.` or `..`.
///   None of those survives being written as a URI — an empty component is
///   dropped and a dot component is resolved away — so the link would name a
///   path that is not the one given. A path beginning `//` is also
///   implementation-defined in POSIX, so that difference can be a different
///   file. No picker produces any of them.
///
/// Nothing here is a rule about markdown, and that is deliberate. This value
/// used to refuse `[` and `]` anywhere in a path, because the ACP adapter
/// writes the file into the prompt as `[@name](uri)` and a bracket could close
/// the label. Twice that reasoning turned out to cover only the characters
/// whoever wrote it had thought of — first the `)` that ends a destination,
/// then the `\` that escapes whatever follows it. The rule is gone rather than
/// extended a third time: the adapter now percent-encodes the URI down to an
/// allowlist and backslash-escapes every ASCII punctuation character in the
/// label, so no path can become syntax there whatever the grammar turns out to
/// say — and `[draft] notes.pdf` is an ordinary name again. Representation
/// belongs to whoever is doing the representing.
///
/// Whitespace is not trimmed: a file may legitimately be named with it, and
/// trimming would produce a path that names something else. A path that is not
/// UTF-8 cannot be described here at all, and whoever obtained it says so
/// rather than passing on a lossy rendering.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct LinkedFile {
    path: Box<str>,
}
impl LinkedFile {
    /// Longest path, in bytes. `PATH_MAX` on the systems this runs on, so a
    /// longer value names nothing that could be opened anyway.
    pub const MAX_PATH_BYTES: usize = 4096;

    /// Point at the file at `path`.
    ///
    /// # Errors
    ///
    /// - [`ExecutionError::EmptyValue`] for an empty path.
    /// - [`ExecutionError::ValueTooLong`] over [`Self::MAX_PATH_BYTES`].
    /// - [`ExecutionError::RelativeFilePath`] when it does not start at the
    ///   root.
    /// - [`ExecutionError::ControlCharacterInFilePath`] for a control
    ///   character anywhere in it.
    /// - [`ExecutionError::FilePathWithoutName`] when it ends in a separator.
    /// - [`ExecutionError::RepeatedSeparatorInFilePath`] for a doubled
    ///   separator anywhere in it.
    /// - [`ExecutionError::UnresolvedFilePathComponent`] for a `.` or `..`
    ///   component anywhere in it.
    ///
    /// # Examples
    ///
    /// ```
    /// use nessa_agent_domain::agent_execution::prompts::LinkedFile;
    ///
    /// let file = LinkedFile::new("/Users/ada/notes/report.pdf".into())?;
    /// assert_eq!(file.name(), "report.pdf");
    /// assert!(LinkedFile::new("notes/report.pdf".into()).is_err());
    /// # Ok::<(), nessa_agent_domain::agent_execution::ExecutionError>(())
    /// ```
    pub fn new(path: String) -> Result<Self, ExecutionError> {
        if path.is_empty() {
            return Err(ExecutionError::EmptyValue("linked file path"));
        }
        if path.len() > Self::MAX_PATH_BYTES {
            return Err(ExecutionError::ValueTooLong {
                field: "linked file path",
                max_bytes: Self::MAX_PATH_BYTES,
            });
        }
        if !path.starts_with('/') {
            return Err(ExecutionError::RelativeFilePath);
        }
        if path.chars().any(char::is_control) {
            return Err(ExecutionError::ControlCharacterInFilePath);
        }
        if path.ends_with('/') {
            return Err(ExecutionError::FilePathWithoutName);
        }
        for component in path[1..].split('/') {
            if component.is_empty() {
                return Err(ExecutionError::RepeatedSeparatorInFilePath);
            }
            if component == "." || component == ".." {
                return Err(ExecutionError::UnresolvedFilePathComponent);
            }
        }
        Ok(Self { path: path.into() })
    }
    /// The whole path, exactly as it was given.
    pub fn path(&self) -> &str {
        &self.path
    }
    /// What to call the file: the text after the last separator in its path.
    /// This is a label, not an identity — two linked files can share a name and
    /// be different files.
    ///
    /// Total, and written so that it is. [`Self::new`] refuses a path that ends
    /// in a separator and refuses an empty component, so a name is always
    /// there; but `rsplit('/').next()` hands back an `Option` whose `None` the
    /// compiler has no way to know is impossible, and the arm written for it
    /// was an arm no input could reach, no test could cover and no reader could
    /// check. Walking to the last component has no such arm — `split` yields at
    /// least one piece for every string there is, and both sides of the loop
    /// are taken on every call.
    pub fn name(&self) -> &str {
        let mut name = "";
        for component in self.path.split('/') {
            name = component;
        }
        name
    }
}

/// One accepted user input: optional text, image references, named local paths,
/// and original uploaded-file references. Each attachment kind keeps its order.
/// Sender attribution and app context are separate from what the user said.
/// A message needs at least one text or attachment part.
///
/// Images become bounded inline bytes. Named paths travel without their bytes.
/// Uploaded files keep their original identity in storage and are resolved into
/// confirmed environment paths only in the ephemeral provider delivery copy.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UserMessage {
    text: Option<PromptText>,
    images: Box<[ImageReference]>,
    files: Box<[LinkedFile]>,
    uploads: Box<[UploadedFileReference]>,
    sender: MessageSender,
    app_model_context: Box<[AppModelContext]>,
    project_rules: Box<[ProjectRuleContext]>,
    notes: Box<[NoteContext]>,
    history: Option<Box<CarriedHistory>>,
    artifact: Option<Box<ArtifactAsk>>,
    artifact_shown: Option<Box<ArtifactShown>>,
    offer: Option<Box<TurnOffer>>,
    press: Option<Box<ViewPress>>,
    answered: Option<Box<AnsweredAsk>>,
    person_words: Box<[PersonWords]>,
}
impl UserMessage {
    /// Most images in one message.
    pub const MAX_IMAGES: usize = 10;
    /// Most image bytes in one message, across all of its images.
    ///
    /// Encoded as base64 for a provider they grow by a third, to about
    /// 13.4 MiB, which leaves room for some text inside the 16 MiB that is the
    /// largest frame an adapter carries. It does not leave room for all the
    /// text a message may hold: the most images together with a few mebibytes
    /// of text is a valid message that no single frame fits. That is a rule of
    /// the adapter and its configured frame, not of a message, so the adapter
    /// refuses such a message by type when it is submitted, before it is
    /// accepted, rather than this constructor refusing it.
    pub const MAX_IMAGE_BYTES: u64 = 10 * 1024 * 1024;

    /// Most files one message may point at.
    ///
    /// The same figure as [`Self::MAX_IMAGES`], for the same reason: it is how
    /// many attachments a person plausibly means in one turn, not a size. No
    /// byte budget stands beside it, because the paths are all that travel —
    /// ten of them at [`LinkedFile::MAX_PATH_BYTES`] is under 40 KiB, far
    /// inside any frame an adapter carries.
    pub const MAX_FILES: usize = 10;

    /// Most apps' contexts one message carries: with [`AppModelContext::MAX_BYTES`]
    /// each, at most 32 KiB of context goes with one turn.
    pub const MAX_APP_MODEL_CONTEXTS: usize = 4;

    /// Most notes one message carries: with [`NoteContext::MAX_TEXT_BYTES`]
    /// each, at most 64 KiB of note text goes with one turn.
    pub const MAX_NOTES: usize = 8;

    /// Most confirmed rules one message carries per turn: a project's own and
    /// the person's own for all projects.
    pub const MAX_PROJECT_RULES: usize = 128;

    /// Most messages of the person's one agent message passes on, together at
    /// most [`Self::MAX_PERSON_WORDS_BYTES`].
    pub const MAX_PERSON_WORDS: usize = 4;
    /// Most UTF-8 bytes of the person's words one agent message passes on, all
    /// of them together: one of their messages at its longest.
    pub const MAX_PERSON_WORDS_BYTES: usize = PersonWords::MAX_TEXT_BYTES;

    /// Combine optional text with images, local paths and uploaded references,
    /// each in attachment order, carrying no app's context. All collections
    /// empty is [`ExecutionError::EmptyValue`]; more than
    /// [`Self::MAX_IMAGES`] or [`Self::MAX_FILES`] is
    /// [`ExecutionError::TooManyValues`]; more than [`Self::MAX_IMAGE_BYTES`]
    /// in total is [`ExecutionError::ValueTooLong`]. The same image or file may
    /// appear twice; each appearance counts toward its budget.
    pub fn new(
        text: Option<PromptText>,
        images: Vec<ImageReference>,
        files: Vec<LinkedFile>,
        uploads: Vec<UploadedFileReference>,
    ) -> Result<Self, ExecutionError> {
        if text.is_none() && images.is_empty() && files.is_empty() && uploads.is_empty() {
            return Err(ExecutionError::EmptyValue("user message"));
        }
        if files.len().saturating_add(uploads.len()) > Self::MAX_FILES {
            return Err(ExecutionError::TooManyValues {
                field: "user message files",
                max: Self::MAX_FILES,
            });
        }
        if images.len() > Self::MAX_IMAGES {
            return Err(ExecutionError::TooManyValues {
                field: "user message images",
                max: Self::MAX_IMAGES,
            });
        }
        if images.iter().map(ImageReference::size).sum::<u64>() > Self::MAX_IMAGE_BYTES {
            return Err(ExecutionError::ValueTooLong {
                field: "user message images",
                max_bytes: Self::MAX_IMAGE_BYTES as usize,
            });
        }
        if uploads.iter().map(UploadedFileReference::size).sum::<u64>()
            > UploadedFileReference::MAX_BYTES
        {
            return Err(ExecutionError::ValueTooLong {
                field: "user message uploads",
                max_bytes: UploadedFileReference::MAX_BYTES as usize,
            });
        }
        Ok(Self {
            text,
            images: images.into_boxed_slice(),
            files: files.into_boxed_slice(),
            uploads: uploads.into_boxed_slice(),
            sender: MessageSender::Person,
            app_model_context: Box::default(),
            project_rules: Box::default(),
            notes: Box::default(),
            history: None,
            artifact: None,
            artifact_shown: None,
            offer: None,
            press: None,
            answered: None,
            person_words: Box::default(),
        })
    }
    /// A message of text alone, the person's, which cannot fail: the text is
    /// already nonblank.
    pub fn text_only(text: PromptText) -> Self {
        Self {
            text: Some(text),
            images: Box::default(),
            files: Box::default(),
            uploads: Box::default(),
            sender: MessageSender::Person,
            app_model_context: Box::default(),
            project_rules: Box::default(),
            notes: Box::default(),
            history: None,
            artifact: None,
            artifact_shown: None,
            offer: None,
            press: None,
            answered: None,
            person_words: Box::default(),
        }
    }
    /// This message, written by `sender`. A message is the person's until
    /// it is said otherwise.
    ///
    /// Who wrote it is part of the message's equality, so the same words from
    /// another sender are another message. Resubmitted under the execution ID
    /// of a saved message, it is refused and nothing of it is saved or sent:
    /// the agent's `invoke` refuses any ID a saved invocation holds
    /// (`AgentError::InvalidInput`), and its queued and steered entries return
    /// `AgentError::SubmissionConflict`. The saved message keeps its sender
    /// (`a_retry_that_changes_who_wrote_a_saved_message_is_refused_at_every_entry`).
    ///
    /// # Examples
    ///
    /// ```
    /// use nessa_agent_domain::agent_execution::executions::ExecutionId;
    /// use nessa_agent_domain::agent_execution::prompts::{
    ///     McpAppSource, MessageSender, PromptText, UserMessage,
    /// };
    /// use nessa_agent_domain::agent_execution::tools::{McpTool, ToolCallId};
    ///
    /// let message = UserMessage::text_only(PromptText::new("Plot May")?);
    /// assert_eq!(message.sender(), &MessageSender::Person);
    /// let app = McpAppSource::new(
    ///     ExecutionId::new("turn-1")?,
    ///     ToolCallId::new("call-1")?,
    ///     McpTool::new("charts", "plot")?,
    /// )?;
    /// let message = message.sent_by(MessageSender::App(app.clone()));
    /// assert_eq!(message.sender(), &MessageSender::App(app));
    /// # Ok::<(), nessa_agent_domain::agent_execution::ExecutionError>(())
    /// ```
    #[must_use]
    pub fn sent_by(self, sender: MessageSender) -> Self {
        Self { sender, ..self }
    }
    /// This message, carrying `contexts` — what apps gave the model to
    /// know — in the order given, in place of any it carried.
    ///
    /// # Errors
    ///
    /// [`ExecutionError::TooManyValues`] past [`Self::MAX_APP_MODEL_CONTEXTS`].
    pub fn with_app_model_context(
        self,
        contexts: Vec<AppModelContext>,
    ) -> Result<Self, ExecutionError> {
        if contexts.len() > Self::MAX_APP_MODEL_CONTEXTS {
            return Err(ExecutionError::TooManyValues {
                field: "user message app contexts",
                max: Self::MAX_APP_MODEL_CONTEXTS,
            });
        }
        Ok(Self {
            app_model_context: contexts.into_boxed_slice(),
            ..self
        })
    }
    /// This message, carrying confirmed project `rules` injected ahead of what the user said.
    ///
    /// # Errors
    ///
    /// [`ExecutionError::TooManyValues`] past [`Self::MAX_PROJECT_RULES`].
    pub fn with_project_rules(
        self,
        rules: Vec<ProjectRuleContext>,
    ) -> Result<Self, ExecutionError> {
        if rules.len() > Self::MAX_PROJECT_RULES {
            return Err(ExecutionError::TooManyValues {
                field: "user message project rules",
                max: Self::MAX_PROJECT_RULES,
            });
        }
        Ok(Self {
            project_rules: rules.into_boxed_slice(),
            ..self
        })
    }
    /// This message, carrying `notes` — notes left in the conversation that
    /// this turn takes — in the order given, in place of any it carried.
    ///
    /// A session adds them when it dispatches a turn, from the notes its
    /// saved record of the turn names; a message a caller submits carrying
    /// any is refused, so a caller cannot speak as someone who left a note.
    ///
    /// # Errors
    ///
    /// [`ExecutionError::TooManyValues`] past [`Self::MAX_NOTES`].
    pub fn with_notes(self, notes: Vec<NoteContext>) -> Result<Self, ExecutionError> {
        if notes.len() > Self::MAX_NOTES {
            return Err(ExecutionError::TooManyValues {
                field: "user message notes",
                max: Self::MAX_NOTES,
            });
        }
        Ok(Self {
            notes: notes.into_boxed_slice(),
            ..self
        })
    }
    /// This message, carrying `history` — the earlier turns of the
    /// conversation the native session it runs in has not seen — in place of
    /// any it carried.
    ///
    /// A session adds it when it dispatches the first turn after a fork or an
    /// agent switch, from the conversation's own records, as it adds notes; a
    /// message a caller submits carrying history is refused, so a caller
    /// cannot put words in the conversation's past.
    #[must_use]
    pub fn with_history(self, history: CarriedHistory) -> Self {
        Self {
            history: Some(Box::new(history)),
            ..self
        }
    }
    /// This message, asking about `ask`, or about no artifact. It is part of
    /// what the person sent, kept with the turn, and never copied into its
    /// text.
    #[must_use]
    pub fn asking(self, ask: Option<ArtifactAsk>) -> Self {
        Self {
            artifact: ask.map(Box::new),
            ..self
        }
    }
    /// This message, carrying what the conversation lists for the artifact
    /// it asks about, read when the turn is given to the agent.
    #[must_use]
    pub fn with_artifact_shown(self, shown: ArtifactShown) -> Self {
        Self {
            artifact_shown: Some(Box::new(shown)),
            ..self
        }
    }
    /// This message, carrying what the host lets the agent use in this turn,
    /// asked when the turn is given to the agent.
    #[must_use]
    pub fn with_offer(self, offer: Option<TurnOffer>) -> Self {
        Self {
            offer: offer.map(Box::new),
            ..self
        }
    }
    /// This message, passing on `words` the person wrote, in the order given,
    /// in place of any it carried. Only an agent's message may be saved with
    /// any: the session refuses another sender's.
    ///
    /// # Errors
    ///
    /// [`ExecutionError::TooManyValues`] past [`Self::MAX_PERSON_WORDS`];
    /// [`ExecutionError::ValueTooLong`] past [`Self::MAX_PERSON_WORDS_BYTES`].
    pub fn passing_on(self, words: Vec<PersonWords>) -> Result<Self, ExecutionError> {
        if words.len() > Self::MAX_PERSON_WORDS {
            return Err(ExecutionError::TooManyValues {
                field: "person's words",
                max: Self::MAX_PERSON_WORDS,
            });
        }
        if words.iter().map(|words| words.text().len()).sum::<usize>()
            > Self::MAX_PERSON_WORDS_BYTES
        {
            return Err(ExecutionError::ValueTooLong {
                field: "person's words",
                max_bytes: Self::MAX_PERSON_WORDS_BYTES,
            });
        }
        Ok(Self {
            person_words: words.into_boxed_slice(),
            ..self
        })
    }
    /// What the person wrote that this message passes on; empty for every
    /// message but an agent's that attached some.
    pub fn person_words(&self) -> &[PersonWords] {
        &self.person_words
    }
    /// This message, sent by `press`, or by no button of a view. Its text is
    /// what the button says to the agent.
    #[must_use]
    pub fn pressing(self, press: Option<ViewPress>) -> Self {
        Self {
            press: press.map(Box::new),
            ..self
        }
    }
    /// The press that sent this message, when a view's button did.
    pub fn press(&self) -> Option<&ViewPress> {
        self.press.as_deref()
    }
    /// This message, answering `answered`, or no question of an agent. Its text
    /// is the answer.
    #[must_use]
    pub fn answering(self, answered: Option<AnsweredAsk>) -> Self {
        Self {
            answered: answered.map(Box::new),
            ..self
        }
    }
    /// The question this message answered, when it answered one.
    pub fn answered(&self) -> Option<&AnsweredAsk> {
        self.answered.as_deref()
    }
    /// Every string of this message a view of its chat shows: its text, the
    /// words its press carries, the question it answered with its options, the
    /// person's words it passes on with their turns, the passage it quotes,
    /// its file paths, and its uploads' names and media types.
    pub fn written_texts(&self) -> impl Iterator<Item = &str> {
        let words = self.person_words.iter();
        let uploads = self.uploads.iter();
        let answered = self
            .answered()
            .into_iter()
            .flat_map(|answered| std::iter::once(answered.question()).chain(answered.options()));
        std::iter::once(self.text_str())
            .chain(self.press().and_then(ViewPress::words))
            .chain(answered)
            .chain(words.flat_map(|words| [words.turn().as_str(), words.text()]))
            .chain(self.artifact().and_then(ArtifactAsk::quote))
            .chain(self.files.iter().map(LinkedFile::path))
            .chain(uploads.flat_map(|upload| [upload.name(), upload.media_type().as_str()]))
    }
    /// The artifact this message asks about, when it asks about one.
    pub fn artifact(&self) -> Option<&ArtifactAsk> {
        self.artifact.as_deref()
    }
    /// What the conversation listed for that artifact when the turn was
    /// given; `None` until then.
    pub fn artifact_shown(&self) -> Option<&ArtifactShown> {
        self.artifact_shown.as_deref()
    }
    /// What the host lets the agent use in this turn only; `None` until the
    /// turn is given, and for a turn with nothing of its own.
    pub fn offer(&self) -> Option<&TurnOffer> {
        self.offer.as_deref()
    }
    /// The text, when the user wrote any.
    pub fn text(&self) -> Option<&PromptText> {
        self.text.as_ref()
    }
    /// The exact text, or the empty string for a message of images alone.
    pub fn text_str(&self) -> &str {
        self.text.as_ref().map_or("", PromptText::as_str)
    }
    /// Images in attachment order; empty for a message of text alone.
    pub fn images(&self) -> &[ImageReference] {
        &self.images
    }
    /// Files this message points at, in attachment order; empty when it points
    /// at none. Nothing here has been opened.
    pub fn files(&self) -> &[LinkedFile] {
        &self.files
    }
    /// Stored uploads, in attachment order. A placement path is a delivery fact,
    /// not part of the durable input identity.
    pub fn uploads(&self) -> &[UploadedFileReference] {
        &self.uploads
    }
    /// Ephemeral provider input, leaving the authoritative saved message intact.
    #[doc(hidden)]
    pub fn delivered_uploads(self, uploaded: Vec<LinkedFile>) -> Self {
        let files = self
            .files
            .iter()
            .cloned()
            .chain(uploaded)
            .collect::<Vec<_>>();
        Self {
            files: files.into_boxed_slice(),
            uploads: Box::default(),
            ..self
        }
    }
    /// Who wrote it: the person, or an app on their behalf.
    pub fn sender(&self) -> &MessageSender {
        &self.sender
    }
    /// What apps gave the model to know, sent ahead of the message and not
    /// part of what it says; empty when none did.
    pub fn app_model_context(&self) -> &[AppModelContext] {
        &self.app_model_context
    }
    /// Confirmed project rules injected for this turn, sent ahead of the message
    /// and never part of the visible user message text.
    pub fn project_rules(&self) -> &[ProjectRuleContext] {
        &self.project_rules
    }
    /// Notes left in the conversation that this turn takes, sent ahead of
    /// the message and not part of what it says; empty when it takes none.
    pub fn notes(&self) -> &[NoteContext] {
        &self.notes
    }
    /// The earlier turns this turn is given, sent ahead of the message and
    /// not part of what it says; `None` for every turn but the first after a
    /// fork or an agent switch.
    pub fn history(&self) -> Option<&CarriedHistory> {
        self.history.as_deref()
    }
}

#[cfg(test)]
#[path = "../../../../tests/domain/agent_execution/uploaded_delivery.rs"]
mod uploaded_delivery_tests;
