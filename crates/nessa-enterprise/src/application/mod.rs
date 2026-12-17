//! What an enterprise authority does with its ports: ask the policy about a
//! change at the revision it read, hand the change and that answer to the
//! store, and mint the ids a change needs.
//!
//! ```text
//!   caller ──▶ Authority ──▶ EnterprisePolicyEvaluator (Cedar, at revision r)
//!                  │
//!                  └──────▶ EnterpriseStore.apply(r, change, answer) ──▶ decide
//! ```
//!
//! The arrows are calls. A store refuses an answer given at any revision
//! other than the one it holds, so a policy answer is never used past the
//! record it looked at.

mod authority;
mod ports;

pub use authority::{Authority, BindAnswer, MAX_ATTEMPTS};
pub use ports::{
    EnterpriseFeed, EnterpriseIdSource, EnterprisePolicyEvaluator, EnterpriseStore, StoreAnswer,
    StoreFacts, ViewAnswer,
};
