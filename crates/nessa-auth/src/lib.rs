#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_types))]
#![forbid(unsafe_code)]

pub mod application;
pub mod domain;
pub mod for_stores;

pub mod adapters;
