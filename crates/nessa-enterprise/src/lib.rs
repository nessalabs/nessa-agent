#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_types))]
//! The enterprise above organizations (nessa-agent#1884). The domain holds
//! the facts and the pure rules; the application owns the ports an authority
//! store and its policy implement; the infrastructure holds the in-memory
//! authority, the Cedar policy for enterprise changes, and the wire codec of
//! `protocol/enterprise/v1.json`.

pub mod application;
pub mod domain;
pub mod infrastructure;
