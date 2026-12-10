//! Immutable agent identities and the readiness they are reported in.
//! `Readiness` is constructed from the host's answers and owns the rule that
//! turns them into one thing to tell the person.
mod host_answer;
pub use host_answer::HostAnswer;
mod readiness;
pub use readiness::Readiness;
mod sign_in_evidence;
pub use sign_in_evidence::{SignInEvidence, SignInVersion};
mod search_path;
pub use search_path::{SearchPath, SearchPathError};
