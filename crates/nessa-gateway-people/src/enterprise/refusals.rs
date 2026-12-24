use nessa_contract_people::methods::{
    EnterpriseCreateInviteError, EnterpriseGetError, EnterpriseGetInviteError, EnterpriseJoinError,
    EnterpriseLeaveError, EnterpriseListInvitesError, EnterpriseListPeopleError,
    EnterpriseListTeamsError, EnterprisePrepareChangeError, EnterpriseRemoveOrganizationError,
    EnterpriseRemovePersonError, EnterpriseRenamePersonError, EnterpriseRenewLinkError,
    EnterpriseRestorePersonError, EnterpriseRevokeInviteError, EnterpriseSearchPeopleError,
    EnterpriseSetAdminsError, EnterpriseSetIdentityError, EnterpriseSetPolicyError,
    EnterpriseSuspendPersonError,
};
use nessa_contract_people::shapes::EnterpriseRefusedDetails;
use nessa_enterprise::domain::Refusal;

pub(super) trait OfEnterprise: Sized {
    const NOT_CONFIGURED: Self;
    const UNAVAILABLE: Self;
}

pub(super) trait RefusedByEnterprise: OfEnterprise {
    fn because(refusal: Refusal) -> Self;
}

pub(super) trait OfAdmin: RefusedByEnterprise {
    const SIGN_IN_REQUIRED: Self;
}

macro_rules! of_enterprise {
    ($($error:ident)*) => {$(
        impl OfEnterprise for $error {
            const NOT_CONFIGURED: Self = Self::EnterpriseNotConfigured;
            const UNAVAILABLE: Self = Self::EnterpriseUnavailable;
        }
    )*};
}

macro_rules! refused_by_enterprise {
    ($($error:ident)*) => {
        of_enterprise! { $($error)* }
        $(impl RefusedByEnterprise for $error {
            fn because(refusal: Refusal) -> Self {
                Self::EnterpriseRefused(EnterpriseRefusedDetails {
                    refusal: refusal.as_str().to_owned(),
                })
            }
        })*
    };
}

macro_rules! of_admin {
    ($($error:ident)*) => {
        refused_by_enterprise! { $($error)* }
        $(impl OfAdmin for $error {
            const SIGN_IN_REQUIRED: Self = Self::EnterpriseSignInRequired;
        })*
    };
}

of_enterprise! {
    EnterpriseGetError
    EnterpriseGetInviteError
    EnterpriseRenewLinkError
    EnterpriseListInvitesError
    EnterprisePrepareChangeError
    EnterpriseSearchPeopleError
    EnterpriseListTeamsError
}

refused_by_enterprise! {
    EnterpriseLeaveError
    EnterpriseJoinError
    EnterpriseListPeopleError
}

of_admin! {
    EnterpriseCreateInviteError
    EnterpriseRevokeInviteError
    EnterpriseRemoveOrganizationError
    EnterpriseSetPolicyError
    EnterpriseSetIdentityError
    EnterpriseSetAdminsError
    EnterpriseRenamePersonError
    EnterpriseSuspendPersonError
    EnterpriseRemovePersonError
    EnterpriseRestorePersonError
}
