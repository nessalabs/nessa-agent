use nessa_enterprise::domain::Refusal;
use nessa_protocol::product::generated::EnterpriseRefusedDetails;
use nessa_protocol::product::methods::{
    DirectorySearchError, DirectoryTeamsError, EnterpriseAdminsSetError,
    EnterpriseInspectInviteError, EnterpriseInviteError, EnterpriseInvitesError,
    EnterpriseJoinError, EnterpriseLeaveError, EnterprisePeopleError, EnterprisePersonRemoveError,
    EnterprisePersonRenameError, EnterprisePersonRestoreError, EnterprisePersonSuspendError,
    EnterprisePrepareAdminError, EnterpriseRemoveOrgError, EnterpriseRepinError,
    EnterpriseSetIdentityError, EnterpriseSetPolicyError, EnterpriseStatusError,
    EnterpriseWithdrawInviteError,
};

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
    EnterpriseStatusError
    EnterpriseInspectInviteError
    EnterpriseRepinError
    EnterpriseInvitesError
    EnterprisePrepareAdminError
    DirectorySearchError
    DirectoryTeamsError
}

refused_by_enterprise! {
    EnterpriseLeaveError
    EnterpriseJoinError
    EnterprisePeopleError
}

of_admin! {
    EnterpriseInviteError
    EnterpriseWithdrawInviteError
    EnterpriseRemoveOrgError
    EnterpriseSetPolicyError
    EnterpriseSetIdentityError
    EnterpriseAdminsSetError
    EnterprisePersonRenameError
    EnterprisePersonSuspendError
    EnterprisePersonRemoveError
    EnterprisePersonRestoreError
}
