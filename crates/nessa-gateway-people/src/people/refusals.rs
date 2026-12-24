use nessa_auth::application::hosted_people::HostedPeopleError;
use nessa_auth::application::people_admin::PersonAdminError;
use nessa_contract_people::methods::{
    InvitesCreateError, InvitesListError, InvitesRevokeError, PeopleRemoveError, PeopleRenameError,
    PeopleRestoreError, PeopleSetRoleError,
};
use nessa_gateway_frame::{refused, Refused};
use nessa_product_values::SharedRefusal;

pub(super) fn not_renamed(error: PersonAdminError) -> Refused<PeopleRenameError> {
    match error {
        PersonAdminError::NotFound => Refused::Because(PeopleRenameError::PersonNotFound),
        PersonAdminError::Capacity => Refused::Because(PeopleRenameError::PersonLimitReached),
        PersonAdminError::RevisionConflict { revision } => {
            Refused::Shared(SharedRefusal::RevisionMoved {
                revision: Some(revision),
            })
        }
        PersonAdminError::Unavailable => Refused::UnknownShared(SharedRefusal::Unavailable),
    }
}

pub(super) trait FromRoster: Sized {
    const MANAGED_BY_PROVIDER: Self;

    fn refused(error: HostedPeopleError) -> Refused<Self>;
}

macro_rules! from_roster {
    ($($error:ident { $($refusal:ident => $code:ident,)* } never { $($never:ident)* })*) => {$(
        impl FromRoster for $error {
            const MANAGED_BY_PROVIDER: Self = Self::MembershipManagedByProvider;

            fn refused(error: HostedPeopleError) -> Refused<Self> {
                match error {
                    HostedPeopleError::ManagedByProvider => {
                        Refused::Because(Self::MANAGED_BY_PROVIDER)
                    }
                    HostedPeopleError::Invalid => Refused::Shared(SharedRefusal::InvalidRequest),
                    HostedPeopleError::Deposed => Refused::Shared(SharedRefusal::Unavailable),
                    HostedPeopleError::Unavailable $(| HostedPeopleError::$never)* => {
                        Refused::UnknownShared(SharedRefusal::Unavailable)
                    }
                    $(HostedPeopleError::$refusal => refused!(Because Self, $code),)*
                }
            }
        }
    )*};
}

from_roster! {
    InvitesCreateError {
        Conflict => PersonStandingConflict,
        Capacity => PersonLimitReached,
    } never { NotFound LastAdmin }
    InvitesListError {} never { NotFound Conflict LastAdmin Capacity }
    InvitesRevokeError {
        NotFound => InviteNotFound,
        Conflict => PersonStandingConflict,
        Capacity => PersonLimitReached,
    } never { LastAdmin }
    PeopleRemoveError {
        NotFound => PersonNotFound,
        LastAdmin => PersonLastAdmin,
        Conflict => PersonStandingConflict,
        Capacity => PersonLimitReached,
    } never {}
    PeopleRestoreError {
        NotFound => PersonNotFound,
        Conflict => PersonStandingConflict,
        Capacity => PersonLimitReached,
    } never { LastAdmin }
    PeopleSetRoleError {
        NotFound => PersonNotFound,
        LastAdmin => PersonLastAdmin,
        Conflict => PersonStandingConflict,
        Capacity => PersonLimitReached,
    } never {}
}
