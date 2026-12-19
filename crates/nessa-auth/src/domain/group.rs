//! An organization's groups: a tree under one root group, at most
pub use nessa_auth_core::group::{
    Group, GroupChange, GroupName, GroupRefusal, GroupStatus, GroupTree, MAX_GROUP_DEPTH,
};

/// The most characters in a group's name.
pub const MAX_GROUP_NAME_CHARS: usize = 80;

const _: () = assert!(MAX_GROUP_NAME_CHARS == nessa_auth_core::group::MAX_GROUP_NAME_CHARS);

#[cfg(test)]
use super::{GroupId, MembershipId, OrganizationId};

#[cfg(test)]
#[path = "group_tests.rs"]
mod tests;
