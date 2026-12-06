#![cfg_attr(not(test), warn(clippy::disallowed_methods, clippy::disallowed_types))]

mod answers;
mod calls;
#[cfg(feature = "fake")]
pub mod fake;
mod users;

pub use calls::DEFAULT_CALL_TIMEOUT;
pub use users::{
    CognitoConfig, CognitoUsers, MAX_LIST_CALLS_PER_SECOND, MAX_POOL_USERS, PAGE_SPACING,
};
