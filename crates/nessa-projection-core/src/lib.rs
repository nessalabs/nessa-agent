//! Pure pagination, cursor/window bounds, and change-guide/listing invariants:
//! no IO, no runtime, no dependencies.
#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_types))]
#![deny(missing_docs)]

pub mod chat_state;
pub mod cursor;
pub mod guide;
pub mod listing;
pub mod pagination;
pub mod path;
pub mod posts;
pub mod slice;
pub mod text;
pub mod window;

#[cfg(kani)]
mod changes_proofs;
#[cfg(kani)]
mod chat_state_proofs;
#[cfg(kani)]
mod cursor_proofs;
#[cfg(kani)]
mod pagination_proofs;
#[cfg(kani)]
mod posts_proofs;
#[cfg(kani)]
mod slice_proofs;
#[cfg(kani)]
mod window_proofs;
