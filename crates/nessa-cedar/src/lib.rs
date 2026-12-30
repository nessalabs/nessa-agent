#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_types))]

mod cedar;

pub use cedar::{entity_uid, CedarBundle, CedarError, CedarOutcome};
