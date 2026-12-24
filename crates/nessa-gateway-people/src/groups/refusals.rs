use nessa_auth::application::group_admin::GroupAdminError;
use nessa_auth::domain::GroupRefusal;
use nessa_contract_people::methods::{
    GroupsAddMemberError, GroupsCreateError, GroupsDeleteError, GroupsListError,
    GroupsListMembersError, GroupsMoveError, GroupsRemoveMemberError, GroupsRenameError,
};
use nessa_gateway_frame::Refused;
use nessa_product_values::SharedRefusal;

pub(super) trait Unread: Sized {
    const STORE_UNAVAILABLE: Self;
}

pub(super) trait Unchanged: Unread {
    const CAPACITY: Self;

    fn rule(refusal: GroupRefusal) -> Option<Self>;
}

pub(super) fn unread<E: Unread>(_: GroupAdminError) -> Refused<E> {
    Refused::Because(E::STORE_UNAVAILABLE)
}

pub(super) fn unchanged<E: Unchanged>(error: GroupAdminError) -> Refused<E> {
    match error {
        GroupAdminError::Unavailable => Refused::Unknown(E::STORE_UNAVAILABLE),
        GroupAdminError::RevisionConflict { revision } => {
            Refused::Shared(SharedRefusal::RevisionMoved { revision })
        }
        GroupAdminError::Capacity => Refused::Because(E::CAPACITY),
        GroupAdminError::Refused(refusal) => {
            Refused::Because(E::rule(refusal).unwrap_or(E::STORE_UNAVAILABLE))
        }
    }
}

macro_rules! reads {
    ($($error:ident)*) => {$(
        impl Unread for $error {
            const STORE_UNAVAILABLE: Self = Self::GroupStoreUnavailable;
        }
    )*};
}

macro_rules! changes {
    ($($error:ident { $($rule:ident => $code:ident,)* } never { $($never:ident)* })*) => {
        reads! { $($error)* }
        $(
            impl Unchanged for $error {
                const CAPACITY: Self = Self::GroupCapacity;

                fn rule(refusal: GroupRefusal) -> Option<Self> {
                    match refusal {
                        $(GroupRefusal::$rule => Some(Self::$code),)*
                        $(GroupRefusal::$never => None,)*
                    }
                }
            }
        )*
    };
}

reads! { GroupsListError GroupsListMembersError }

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
