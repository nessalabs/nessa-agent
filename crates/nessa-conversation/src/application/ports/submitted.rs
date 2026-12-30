use crate::application::SubmittedScreen;
use nessa_agent_domain::agent_execution::prompts::ViewPress;
use nessa_session_view::domain::ConversationModelId;
use nessa_types::agents::AgentId;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SubmittedImage {
    pub digest: String,
    pub media_type: String,
    pub size: u64,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SubmittedMessage {
    pub expected_ask_id: Option<String>,
    pub returns_ask: bool,
    pub follow_up_of: Option<String>,
    pub voice_grant_id: Option<String>,
    pub expected_selection: Option<(AgentId, ConversationModelId)>,
    pub uploads: Vec<SubmittedUpload>,
    pub text: String,
    pub images: Vec<SubmittedImage>,
    pub files: Vec<SubmittedFile>,
    pub artifact: Option<SubmittedArtifact>,
    pub press: Option<ViewPress>,
    pub screen: Option<SubmittedScreen>,
    pub person_words: Vec<SubmittedPersonWords>,
    pub sent_from: Option<SentFrom>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SentFrom {
    pub client: String,
    pub spoken: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SubmittedPersonWords {
    pub turn: String,
    pub text: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SubmittedArtifact {
    pub artifact: String,
    pub version: u32,
    pub quote: Option<String>,
    pub comment: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SubmittedFile {
    pub path: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SubmittedUpload {
    pub digest: String,
    pub media_type: String,
    pub size: u64,
    pub name: String,
}
