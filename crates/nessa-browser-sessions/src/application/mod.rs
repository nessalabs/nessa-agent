//! Session storage port, current-origin admission, and sign-in orchestration.
//!
//! Entrypoints -> application use cases/ports -> domain session state
//!
//! The arrows show transport code delegating coordination while authoritative
//! origin and lifetime invariants remain in the domain.
mod login_codes;
mod session;
pub use login_codes::{ClaimLoginCode, LoginCodeRefusal, LoginCodes, LOGIN_CODE_CAPACITY};
pub use session::{
    invalidation_reason, BrowserSessionVerifier, ReadBrowserSession, SessionStore, SignIn,
    TrustedOrigins,
};
