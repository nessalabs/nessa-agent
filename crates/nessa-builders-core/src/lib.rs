#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_types))]

mod draft;
mod history;
mod take;

pub use draft::{built_over, decide_release, ReleaseDecision};
pub use history::{has_release, Known};
pub use take::{decide_take, merging, Here, TakeAsk, TakeDecision};

#[cfg(kani)]
mod draft_proofs;
#[cfg(kani)]
mod history_proofs;
#[cfg(kani)]
mod take_proofs;
