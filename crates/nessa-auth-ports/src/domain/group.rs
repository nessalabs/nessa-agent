pub use nessa_auth_core::group::{
    Group, GroupChange, GroupName, GroupRefusal, GroupStatus, GroupTree, MAX_GROUP_DEPTH,
};

pub const MAX_GROUP_NAME_CHARS: usize = 80;

const _: () = assert!(MAX_GROUP_NAME_CHARS == nessa_auth_core::group::MAX_GROUP_NAME_CHARS);
