#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_types))]

mod area;
#[cfg(feature = "contract-tests")]
pub mod contract_tests;
mod conversation_service;
mod door;
mod no_conversations;
mod permission_rules;
mod reply_styles;
#[cfg(feature = "contract-tests")]
pub mod stand_ins;
mod upkeep;
pub mod voice;

pub use area::SessionsArea;
pub use conversation_service::{CatalogRules, ServiceDecisions, ServiceReplyStyles, ServiceUpkeep};
pub use door::{ChatDoor, Opened, Shut};
pub use no_conversations::NoConversations;
pub use permission_rules::{KeptRules, PermissionRulesArea, RulesFailed};
pub use reply_styles::{ReplyStyleArea, ReplyStyleChoices, StylesFailed};
pub use upkeep::{ChatUpkeep, Failed, UpkeepArea};
pub use voice::{CallDoor, DecisionsUnread, VoiceArea, WaitingDecisions};
