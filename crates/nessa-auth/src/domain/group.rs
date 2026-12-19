//! An organization's groups: a tree under one root group, at most
//! [`MAX_GROUP_DEPTH`] deep.
pub use nessa_auth_core::group::{
    Group, GroupChange, GroupName, GroupRefusal, GroupStatus, GroupTree, MAX_GROUP_DEPTH,
};

/// The most characters in a group's name.
/// Kept as a literal constant here because `protocol/product/v1.json` references
/// `crates/nessa-auth/src/domain/group.rs#MAX_GROUP_NAME_CHARS` via `x-whole`.
pub const MAX_GROUP_NAME_CHARS: usize = 80;

const _: () = assert!(MAX_GROUP_NAME_CHARS == nessa_auth_core::group::MAX_GROUP_NAME_CHARS);

#[cfg(test)]
use super::{GroupId, MembershipId, OrganizationId};

#[cfg(test)]
#[path = "group_tests.rs"]
mod tests;
