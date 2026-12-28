#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_types))]

pub mod domain;
pub use domain::value_objects::{
    AgentCredential, AgentCredentialError, AgentCredentialKind, CredentialAgent,
    CredentialNamespace, CredentialNamespaceError,
};
