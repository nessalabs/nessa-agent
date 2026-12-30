#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_types))]

pub mod bounds;
pub mod content;
pub mod follow;
pub mod pace;
mod publish;

#[cfg(kani)]
#[path = "publish_proofs.rs"]
mod publish_proofs;

pub use publish::{
    begin, decide, is_first, moved, Ask, Begin, Decided, PageNow, Request, Slot, Switch, Verdict,
};
