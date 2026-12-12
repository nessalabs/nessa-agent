//! Remembered permission rules, and the notices a waiting review raises.
//!
//! A rule is one tool, and one site when it names one, in one workspace.
//! Cedar decides whether it answers a review and whether the caller may
//! change the rules (`cedar/`). The file is `permission-rules.sqlite3`, not
//! the conversation catalogue. This build is version 3; a different version
//! is refused. A row that is not a rule refuses the file. A browser rule
//! Cedar's grant policy forbids stays listed so it can be removed, and
//! settle omits it. A rule change and its audit row commit in that file
//! together.
//!
//! ```text
//! PermissionRules ─┐
//! ReviewNotices    ├─▶ PermissionMemory ─▶ permission-rules.sqlite3
//! PermissionRuleCatalog ─┘         │
//!                                  └─▶ CedarPermissionRuleEvaluator
//! ```

mod cedar;
mod memory;
mod store;

pub use memory::{PermissionMemory, PublishedReview, RulesOpenError};
