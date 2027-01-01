//! Immutable prompt text, source attribution, contributions, and composed instructions.
//!
//! ```text
//! PromptSource + text --> PromptContribution --> SystemPrompt
//! ```
//!
//! Arrows mean consuming contributions into one text backing with source ranges.
//! PromptContributionView borrows each attributed range without copying text.
//!
//! ```text
//! PromptText + ImageReference(Sha256Digest, ImageMediaType, size)
//!             + LinkedFile(absolute path)                --> UserMessage
//! ```
//!
//! A user message refers to its images by digest and never holds their bytes,
//! and to its files by path, which it never opens. The two are separate because
//! an image's bytes travel with the message and a file's stay where they are.
//!
//! ```text
//! McpAppSource --> MessageSender::App --> UserMessage (who wrote it)
//!     `--------> AppModelContext ------------> UserMessage (what goes with it)
//! ```
//!
//! An MCP App can speak in the person's turn: write the message, on their
//! behalf, or give the model context that goes ahead of a message and is not
//! part of what it says. Arrows mean "is held by".
//!
//! ```text
//! NoteAuthor + surface + text --> NoteContext --> UserMessage (what goes with it)
//! ```
//!
//! A note someone left in the conversation goes with the turn that takes it,
//! ahead of the message and not part of what it says.
//!
//! ```text
//! ArtifactAsk(id, version, quote?, comment?) --> UserMessage (what it asks about)
//! ArtifactShown (listed or removed, at delivery) --> UserMessage (what goes with it)
//! ```
//!
//! A person's message can ask about one artifact of the conversation; what
//! the conversation lists for it is read each time the turn is given.
//!
//! ```text
//! ViewPress(view, version, action) --> UserMessage (the button that sent it)
//! ```
//!
//! A press on a view an agent showed is the message it sends: its text is what
//! the button says, and the press names the version the person had on screen.
//!
//! ```text
//! AnsweredAsk(ask, question, options, pick?) --> UserMessage (what it answered)
//! ```
//!
//! A message can be the answer to a question an agent asked. The question is
//! kept with it as it stood, so the chat still says what was asked.
//!
//! ```text
//! TurnOffer (asked of the host, at delivery) --> UserMessage (what goes with it)
//! ```
//!
//! What an agent may use in one turn only is read each time the turn is
//! given, and is not kept with the message.
//!
//! ```text
//! PersonWords(turn, text)* --> UserMessage (what an agent passes on)
//! ```
//!
//! An agent's message can carry messages the person wrote in the agent's own
//! conversation, copied by the host.
//!
//! ```text
//! CarriedTurn(said, reply, agent origin)* --> CarriedHistory --> UserMessage (what goes with it)
//! ```
//!
//! The earlier turns a native session has not seen, after a fork or an agent
//! switch, go with the first turn that runs in it, ahead of the message.
mod answered_ask;
pub use answered_ask::AnsweredAsk;

mod prompt;
pub use prompt::{
    PromptContribution, PromptContributionView, PromptSource, PromptSourceKind, PromptText,
    SystemPrompt,
};

mod app_message;
pub use app_message::{AppModelContext, McpAppSource, MessageSender};

mod carried_history;
pub use carried_history::{CarriedHistory, CarriedTurn};

mod person_words;
pub use person_words::PersonWords;

mod view_press;
pub use view_press::{ViewId, ViewPress, ViewVersion};
mod artifact_ask;
pub use artifact_ask::{ArtifactAsk, ArtifactId, ArtifactShown};

mod note_context;
pub use note_context::{NoteAuthor, NoteContext};

mod project_rule_context;
pub use project_rule_context::ProjectRuleContext;

mod turn_offer;
pub use turn_offer::TurnOffer;

mod user_message;
pub use user_message::{ImageReference, LinkedFile, UserMessage};

mod uploaded_file;
pub use uploaded_file::UploadedFileReference;
