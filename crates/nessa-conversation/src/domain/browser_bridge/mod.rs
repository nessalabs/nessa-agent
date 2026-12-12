//! The stamp on one browser-bridge grant, and the site it is for.
//!
//! Cedar (`infrastructure::browser_policy::cedar`) decides whether a chat may
//! use the browser and whether a read may skip its review. This module holds
//! the stamp those decisions produce. It does not compare an allowlist, an
//! access mode, or a tool name to reach an answer.
//!
//! ```text
//! Site ───────────────▶ the one host the grant is for
//! BrowserBridgeGrant ─▶ revision, basis, and the record of who stamped it
//!        │ answer()
//!        └─▶ a new stamp, same revision, Explicit basis
//! ```

mod grant;
mod site;

pub use grant::{
    AgentAccess, AnswerRefusal, BrowserBridgeGrant, BrowserBridgeRecord, BrowserTool, ChatAccess,
    GrantBasis, GrantInitiator,
};
pub use site::Site;
