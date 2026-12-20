#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_types))]
#![forbid(unsafe_code)]

pub mod error;
pub mod group;
pub mod identifiers;
pub mod membership;
pub mod org_rule;
pub mod owner;
pub mod transition;

#[cfg(kani)]
mod group_proofs;
#[cfg(kani)]
mod org_rule_proofs;
#[cfg(kani)]
mod owner_proofs;
#[cfg(kani)]
mod transition_proofs;

pub use error::DomainError;
pub use group::{
    check_group_members, check_group_structure, group_depth, Group, GroupChange, GroupChangeCore,
    GroupCore, GroupName, GroupRefusal, GroupStatus, GroupTree, GroupTreeCore, MAX_GROUP_DEPTH,
    MAX_GROUP_NAME_CHARS,
};
pub use identifiers::{
    Action, AudienceId, CredentialId, GroupId, MembershipId, OrganizationId, PrincipalId,
    ResourceId, MAX_IDENTIFIER_BYTES,
};
pub use membership::{MembershipRole, MembershipStatus, PrincipalKind};
pub use org_rule::{DirectoryListing, OrganizationRule};
pub use owner::{Owner, OwnerCore, OwnerRef, OwnerRefCore};
pub use transition::{
    CredentialLifecycle, CredentialTransition, CredentialTransitionCore, Initiator, InitiatorCore,
    IssuanceCause, RevocationCause, RevocationCauseCore, Supersession, TransitionCause,
    TransitionCauseCore,
};
