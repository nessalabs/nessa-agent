use nessa_contract_people::methods::{
    EnterpriseCreateInviteError, EnterpriseJoinError, EnterpriseLeaveError,
    EnterpriseListPeopleError, EnterpriseRemoveOrganizationError, EnterpriseRemovePersonError,
    EnterpriseRenamePersonError, EnterpriseRestorePersonError, EnterpriseRevokeInviteError,
    EnterpriseSetAdminsError, EnterpriseSetIdentityError, EnterpriseSetPolicyError,
    EnterpriseSuspendPersonError,
};
use nessa_contract_people::shapes::EnterpriseRefusedDetails;
use nessa_enterprise::domain::Refusal;

pub(super) trait RefusedByEnterprise: Sized {
    fn because(refusal: Refusal) -> Self;
}

pub(super) trait OfAdmin: RefusedByEnterprise {
    const SIGN_IN_REQUIRED: Self;
}

macro_rules! refused_by_enterprise {
    ($($error:ident)*) => {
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
