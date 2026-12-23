use nessa_auth::application::hosted_people::HostedPeopleError;
use nessa_auth::application::people_admin::PersonAdminError;
use nessa_gateway_frame::Refused;
use nessa_product_values::SharedRefusal;
use nessa_protocol::product::methods::{
    PersonInviteError, PersonInvitesError, PersonRemoveError, PersonRenameError,
    PersonRestoreError, PersonSetRoleError, PersonWithdrawInviteError,
};

pub(super) fn not_renamed(error: PersonAdminError) -> Refused<PersonRenameError> {
    match error {
        PersonAdminError::NotFound => Refused::Because(PersonRenameError::PersonNotFound),
        PersonAdminError::Capacity => Refused::Because(PersonRenameError::PersonCapacity),
        PersonAdminError::RevisionConflict { revision } => {
            Refused::Shared(SharedRefusal::RevisionMoved { revision })
        }
        PersonAdminError::Unavailable => {
            Refused::Unknown(PersonRenameError::PersonStoreUnavailable)
        }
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
                    HostedPeopleError::Deposed => Refused::Because(Self::PersonStoreUnavailable),
                    HostedPeopleError::Unavailable $(| HostedPeopleError::$never)* => {
                        Refused::Unknown(Self::PersonStoreUnavailable)
                    }
                    $(HostedPeopleError::$refusal => Refused::Because(Self::$code),)*
                }
            }
        }
    )*};
}

from_roster! {
    PersonInviteError {
        Conflict => PersonStandingConflict,
        Capacity => PersonCapacity,
    } never { NotFound LastAdmin }
    PersonInvitesError {} never { NotFound Conflict LastAdmin Capacity }
    PersonWithdrawInviteError {
        NotFound => InviteNotFound,
        Conflict => PersonStandingConflict,
        Capacity => PersonCapacity,
    } never { LastAdmin }
    PersonRemoveError {
        NotFound => PersonNotFound,
        LastAdmin => PersonLastAdmin,
        Conflict => PersonStandingConflict,
        Capacity => PersonCapacity,
    } never {}
    PersonRestoreError {
        NotFound => PersonNotFound,
        Conflict => PersonStandingConflict,
        Capacity => PersonCapacity,
    } never { LastAdmin }
    PersonSetRoleError {
        NotFound => PersonNotFound,
        LastAdmin => PersonLastAdmin,
        Conflict => PersonStandingConflict,
        Capacity => PersonCapacity,
    } never {}
}
