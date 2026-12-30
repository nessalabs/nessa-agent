#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_types))]
pub mod catalogue_metadata;
pub mod catalogue_payload;
pub mod domain;
pub mod fence_capture;
mod handoffs;
pub mod nudge;
pub mod plan;
pub mod read_scope;
pub mod view;
