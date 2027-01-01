#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_types))]

mod answering;
mod area;
mod attachments;
mod changes;
mod companions;
#[cfg(feature = "contract-tests")]
pub mod contract_tests;
mod conversation_service;
mod decisions;
mod door;
mod failed;
mod following;
mod no_conversations;
mod permission_rules;
mod project_rules;
mod project_tools;
mod projects;
mod reading;
mod refusals;
mod reply_styles;
mod room;
mod running;
mod sending;
mod set_aside;
#[cfg(feature = "contract-tests")]
pub mod stand_ins;
mod standings;
mod step_agents;
mod upkeep;
pub mod voice;
mod webhook_places;

pub use answering::{AnsweringArea, Asked, Questions, Range, Reviews, Shown};
pub use area::SessionsArea;
pub use attachments::{AttachmentsArea, Piece, ServiceUploads, Uploads};
pub use changes::{ChangesArea, ChangesRefused, ChatChanges};
pub use companions::{
    ChatCompanions, CompanionFailed, CompanionsArea, MAX_AT_BYTES, MAX_STATUS_CHARS,
    MAX_TITLE_CHARS,
};
pub use conversation_service::{
    CatalogRules, ServiceAnswers, ServiceChanges, ServiceCompanions, ServiceDecisions,
    ServiceHistory, ServiceProjectRules, ServiceProjects, ServiceReplyStyles, ServiceRunning,
    ServiceSending, ServiceStepAgents, ServiceToolChoices, ServiceUpkeep, SourcesOfIssues,
};
pub use decisions::{
    ChatDecisions, DecisionHelper, DecisionHistory, DecisionsArea, Explanation, LogPage,
};
pub use door::{ChatDoor, Commanded, Opened, Shut};
pub use failed::Failed;
pub use following::{
    ChatEvents, ChatView, ConversationList, FollowDoor, FollowListScope, FollowedView, LiveRoute,
    OneTurn, PairedGrantEntry, SessionFollows, SharedCatalogueRows, Viewer, LIST_GATHERS,
    MOST_EVENT_READERS,
};
pub use no_conversations::NoConversations;
pub use permission_rules::{KeptRules, PermissionRulesArea, RulesFailed};
pub use project_rules::{ProjectRulesArea, RulesAsked, RulesOfProjects};
pub use project_tools::{ProjectToolsArea, ToolChoices, ToolsFailed};
pub use projects::{
    FitIcon, FolderCopies, IssueOrigins, KeptProjects, MadeProjects, NotDone, ProjectsArea, Turn,
};
pub use reading::{Between, ChatHistory, ChatViews, Pages, ReadingArea, Unread};
pub use refusals::{Beside, NotRun};
pub use reply_styles::{ReplyStyleArea, ReplyStyleChoices, StylesFailed};
pub use running::{HowItRuns, RunningArea, WaitingTurns};
pub use sending::{
    Fork, LeftNote, NewChats, Notes, Progress, ReplyTimes, SavedStartDoor, SendingArea, SentTurn,
    Turns,
};
pub use set_aside::{CameAt, NothingSetAside, SetAside};
pub use standings::Standings;
pub use step_agents::{StepAgentArea, StepAgentChoices, StepsFailed};
pub use upkeep::{ChatUpkeep, UpkeepArea};
pub use voice::{CallDoor, DecisionsUnread, VoiceArea, WaitingDecisions};
pub use webhook_places::{Followed, NotPlaced, WebhookPlaces, WebhookPlacesArea};
