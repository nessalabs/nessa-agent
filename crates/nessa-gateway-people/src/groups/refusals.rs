use nessa_auth::application::group_admin::GroupAdminError;
use nessa_auth::domain::GroupRefusal;
use nessa_contract_people::methods::{
    GroupsAddMemberError, GroupsCreateError, GroupsDeleteError, GroupsMoveError,
    GroupsRemoveMemberError, GroupsRenameError,
};
use nessa_gateway_frame::{reason, Reason, Refused};
use nessa_product_values::SharedRefusal;

pub(super) trait Unchanged: Sized {
    const CAPACITY: Self;

    fn rule(refusal: GroupRefusal) -> Option<Reason<Self>>;
}

pub(super) fn unread<E>(_: GroupAdminError) -> Refused<E> {
    Refused::Shared(SharedRefusal::Unavailable)
}

pub(super) fn unchanged<E: Unchanged>(error: GroupAdminError) -> Refused<E> {
    match error {
        GroupAdminError::Unavailable => Refused::UnknownShared(SharedRefusal::Unavailable),
        GroupAdminError::RevisionConflict { revision } => {
            Refused::Shared(SharedRefusal::RevisionMoved {
                revision: Some(revision),
            })
        }
        GroupAdminError::Capacity => Refused::Because(E::CAPACITY),
        GroupAdminError::Refused(refusal) => E::rule(refusal).map_or(
            Refused::Shared(SharedRefusal::Unavailable),
            Refused::nothing_done,
        ),
    }
}

macro_rules! changes {
    ($($error:ident { $($rule:ident => $code:ident,)* } never { $($never:ident)* })*) => {
        $(
            impl Unchanged for $error {
                const CAPACITY: Self = Self::GroupLimitReached;

                fn rule(refusal: GroupRefusal) -> Option<Reason<Self>> {
                    match refusal {
                        $(GroupRefusal::$rule => Some(reason!(Self, $code)),)*
                        $(GroupRefusal::$never => None,)*
                    }
                }
            }
        )*
    };
}

changes! {
    GroupsCreateError {
        ParentNotFound => GroupParentNotFound,
        TooDeep => GroupTooDeep,
        MemberNotFound => GroupMemberNotFound,
    } never { NotFound RootFixed Cycle HasChildren OwnsResources Shared AlreadyMember NotMember IdTaken }
    GroupsRenameError {
        NotFound => GroupNotFound,
        MemberNotFound => GroupMemberNotFound,
    } never { ParentNotFound RootFixed Cycle TooDeep HasChildren OwnsResources Shared AlreadyMember NotMember IdTaken }
    GroupsMoveError {
        NotFound => GroupNotFound,
        ParentNotFound => GroupParentNotFound,
        RootFixed => GroupRootFixed,
        Cycle => GroupCycle,
        TooDeep => GroupTooDeep,
        MemberNotFound => GroupMemberNotFound,
    } never { HasChildren OwnsResources Shared AlreadyMember NotMember IdTaken }
    GroupsDeleteError {
        NotFound => GroupNotFound,
        RootFixed => GroupRootFixed,
        HasChildren => GroupHasChildren,
        OwnsResources => GroupOwnsResources,
        Shared => GroupHasShares,
        MemberNotFound => GroupMemberNotFound,
    } never { ParentNotFound Cycle TooDeep AlreadyMember NotMember IdTaken }
    GroupsAddMemberError {
        NotFound => GroupNotFound,
        RootFixed => GroupRootFixed,
        AlreadyMember => GroupMemberExists,
        MemberNotFound => GroupMemberNotFound,
    } never { ParentNotFound Cycle TooDeep HasChildren OwnsResources Shared NotMember IdTaken }
    GroupsRemoveMemberError {
        NotFound => GroupNotFound,
        RootFixed => GroupRootFixed,
        NotMember => GroupNotMember,
        MemberNotFound => GroupMemberNotFound,
    } never { ParentNotFound Cycle TooDeep HasChildren OwnsResources Shared AlreadyMember IdTaken }
}
