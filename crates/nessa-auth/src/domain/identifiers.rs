//! Opaque identifiers and action names shared by the domain.
pub use nessa_auth_core::identifiers::{
    Action, AudienceId, CredentialId, GroupId, MembershipId, OrganizationId, PrincipalId,
    ResourceId,
};

/// Maximum UTF-8 bytes in any opaque identifier or action.
/// Kept as a literal constant here because `protocol/product/v1.json` references
/// `crates/nessa-auth/src/domain/identifiers.rs#MAX_IDENTIFIER_BYTES` via `x-whole`.
pub const MAX_IDENTIFIER_BYTES: usize = 256;

const _: () = assert!(MAX_IDENTIFIER_BYTES == nessa_auth_core::identifiers::MAX_IDENTIFIER_BYTES);
