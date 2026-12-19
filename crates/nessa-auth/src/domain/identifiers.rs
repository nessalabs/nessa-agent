//! Opaque identifiers and action names shared by the domain.
pub use nessa_auth_core::identifiers::{
    Action, AudienceId, CredentialId, GroupId, MembershipId, OrganizationId, PrincipalId,
    ResourceId,
};

/// Maximum UTF-8 bytes in any opaque identifier or action.
pub const MAX_IDENTIFIER_BYTES: usize = 256;

const _: () = assert!(MAX_IDENTIFIER_BYTES == nessa_auth_core::identifiers::MAX_IDENTIFIER_BYTES);
