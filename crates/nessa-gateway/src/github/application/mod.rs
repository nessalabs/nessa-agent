//! The sign-in's owner and the ports it is given.
mod budget;
mod connections;
mod ports;

pub use budget::GithubRead;
pub use connections::{GithubConnections, GithubError, GithubReadError};
pub use ports::{
    ApiFailure, AuditUnavailable, DeviceAuthorization, DeviceCode, EndCause, GithubAccess,
    GithubAnswerMeta, GithubApi, GithubAudit, GithubAuditEvent, GithubAuditRecord, GithubBody,
    GithubCaller, GithubReadFailure, GithubResponse, GithubSecret, GithubTokenStore, PollAnswer,
    StoreUnavailable,
};
