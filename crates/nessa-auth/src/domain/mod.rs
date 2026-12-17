//! Identity, membership, and credential rules, independent of storage and transport.
//!
//! Start with the identifiers, then build models from validated values. Constructors
//! enforce structural invariants; they do not verify a secret or grant authority.
//! Only application session assembly constructs an [`AuthContext`].
//!
//! ```text
//! Principal ── Membership ── Organization
//!     │                         │
//! Credential ── Grant ── Resource
//!     │
//! Audience (the intended deployment)
//! ```
//!
//! - `identifiers`: opaque, bounded IDs and action names. No provider ID format.
//! - `models`: ownership, membership, lifetime, and revocation invariants.
//! - `auth_context`: stable identity selectors after application verification.
//! - `group`: an organization's group tree, its whole-tree rules and closure.
//! - `org_rule`: the organization's own rule for being listed and for sharing in and out.
//! - `transition`: evidence of one lifecycle change (before, after, cause, initiator).
//! - `error`: validation failures without raw credential secrets.
//!
//! This module imports neither serde nor application DTOs. Time values are Unix
//! seconds supplied by callers; domain objects never read a clock themselves.
mod auth_context;
mod email;
mod error;
mod group;
mod identifiers;
mod models;
mod namespace;
pub mod org_statement;
mod org_rule;
mod owner;
/// One-use native device enrollment rules and replayed causal evidence.
pub mod pairing;
mod person_name;
mod transition;

pub use auth_context::AuthContext;
pub use email::{NormalizedEmail, MAX_EMAIL_BYTES};
pub use error::DomainError;
pub use group::{
    Group, GroupChange, GroupName, GroupRefusal, GroupStatus, GroupTree, MAX_GROUP_DEPTH,
    MAX_GROUP_NAME_CHARS,
};
pub use identifiers::{
    Action, AudienceId, CredentialId, GroupId, MembershipId, OrganizationId, PrincipalId,
    ResourceId, MAX_IDENTIFIER_BYTES,
};
pub(crate) use models::{AppCall, AppCallUsage};
pub use models::{
    Credential, Grant, Membership, MembershipRole, MembershipStatus, Organization, Principal,
    PrincipalKind, Resource,
};
pub use namespace::AppNamespace;
pub use org_rule::{DirectoryListing, OrganizationRule};
pub use owner::{Owner, OwnerRef};
pub use person_name::{PersonName, MAX_PERSON_NAME_CHARS};
pub use transition::{
    CredentialLifecycle, CredentialTransition, Initiator, IssuanceCause, RevocationCause,
    Supersession, TransitionCause,
};
