//! The desktop's desk for agents that use the in-app browser.
//!
//! It decides, for each request a gateway sends, whether the request still
//! runs, which tab and document it is for, and what to answer. It holds no
//! window and reads no clock: the host hands it each request with how long it
//! waited, carries out the [`Decision`], and brings back what the page said.

#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_types))]

mod desk;

pub use desk::*;
