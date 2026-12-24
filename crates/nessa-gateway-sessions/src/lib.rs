#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_types))]

mod area;
mod attachments;
mod changes;
#[cfg(feature = "contract-tests")]
pub mod contract_tests;
mod conversation_service;
mod decisions;
mod door;
mod failed;
mod no_conversations;
mod permission_rules;
mod project_rules;
mod projects;
mod reply_styles;
mod room;
mod running;
#[cfg(feature = "contract-tests")]
pub mod stand_ins;
mod upkeep;
pub mod voice;

pub use area::SessionsArea;
pub use attachments::{AttachmentsArea, Piece, ServiceUploads, UploadDoor, Uploads};
pub use changes::{ChangesArea, ChangesRefused, ChatChanges};
pub use conversation_service::{
    CatalogRules, ServiceChanges, ServiceDecisions, ServiceProjectRules, ServiceProjects,
    ServiceReplyStyles, ServiceRunning, ServiceUpkeep, SourcesOfIssues,
};
pub use decisions::{
    ChatDecisions, DecisionHelper, DecisionHistory, DecisionsArea, Explanation, LogPage,
};
pub use door::{ChatDoor, Opened, Shut};
pub use failed::Failed;
pub use no_conversations::NoConversations;
pub use permission_rules::{KeptRules, PermissionRulesArea, RulesFailed};
pub use project_rules::{ProjectRulesArea, RulesAsked, RulesOfProjects};
pub use projects::{
    FitIcon, FolderCopies, IssueOrigins, KeptProjects, MadeProjects, NotDone, ProjectsArea, Turn,
};
pub use reply_styles::{ReplyStyleArea, ReplyStyleChoices, StylesFailed};
pub use running::{Beside, HowItRuns, NotRun, RunningArea, WaitingTurns};
pub use upkeep::{ChatUpkeep, UpkeepArea};
pub use voice::{CallDoor, DecisionsUnread, VoiceArea, WaitingDecisions};
