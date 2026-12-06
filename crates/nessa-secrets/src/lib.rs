#![cfg_attr(not(test), warn(clippy::disallowed_methods, clippy::disallowed_types))]

pub mod application;
pub mod domain;
pub mod infrastructure;

pub use domain::{
    ScopeClass, SecretApplied, SecretBody, SecretRef, SecretRefError, SecretRevision, SecretScope,
    Stored, StoredPublic,
};
