//! Auth token issuance, product calls, and diagnostics through an injected gateway.
//!
//! ```text
//! call::invoke ──▶ surface::prepare ──▶ Gateway::call
//! mcp serve ────────┘
//! ```
//! Arrows are calls. `prepare` checks the method against the manifest catalog
//! and its schema. It does not decide permission: `Gateway::call` reaches the
//! gateway, and Cedar there is the only authorization.
mod call;
mod commands;
mod lent_tool;
mod skills;
mod surface;
mod web_link;
pub use call::{invoke, refusal_body, CallFailure};
pub use commands::{
    issue_token, BrowserToken, Gateway, GatewayCallError, GatewayIdentity, TokenRequest,
};
pub use lent_tool::{
    lent_tool, LentToolCommand, LentToolsPort, Printed, LENT_TOOL_HELP, OUTSIDE_A_CHAT,
};
pub use skills::skills;
pub(crate) use surface::compile;
pub use surface::{prepare, tools, Prepared};
pub use web_link::web_link;
mod error;
pub use error::CliError;
