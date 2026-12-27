use super::socket::{admit_grant, is_guest};
use super::state::ProductRouteState;
use crate::conversation::application::{
    AccessAction, AccessAsk, AccessDecision, AccessDenial, AccessResource, AccessSubject,
    RequestShape,
};
use crate::product::method_list::ProductMethod;
use nessa_auth::application::session::{AuthenticatedSession, VISITOR_CREDENTIAL_PREFIX};
use nessa_auth::domain::{AppNamespace, Owner, OwnerRef};
use nessa_contract_people::shapes::OwnersListPeopleParams;
use serde_json::Value;

pub(super) async fn admit(
    state: &ProductRouteState,
    session: &AuthenticatedSession,
    method: &str,
    params: &Value,
) -> Result<(), &'static str> {
    match ProductMethod::parse(method) {
        Some(ProductMethod::OwnersListPeople) => {
            let owner = serde_json::from_value::<OwnersListPeopleParams>(params.clone())
                .ok()
                .and_then(|params| OwnerRef::parse(&params.owner.kind, &params.owner.id))
                .ok_or("invalid_request")?;
            may_list(state, session, &owner)
        }
        Some(
            ProductMethod::EnterpriseGetInvite
            | ProductMethod::EnterpriseJoin
            | ProductMethod::EnterpriseRenewLink
            | ProductMethod::EnterpriseListInvites
            | ProductMethod::EnterpriseListAdmins
            | ProductMethod::EnterprisePrepareChange
            | ProductMethod::EnterpriseCreateInvite
            | ProductMethod::EnterpriseRevokeInvite
            | ProductMethod::EnterpriseRemoveOrganization
            | ProductMethod::EnterpriseSetPolicy
            | ProductMethod::EnterpriseSetIdentity
            | ProductMethod::EnterpriseSetAdmins
            | ProductMethod::EnterpriseRenamePerson
            | ProductMethod::EnterpriseSuspendPerson
            | ProductMethod::EnterpriseRemovePerson
            | ProductMethod::EnterpriseRestorePerson
            | ProductMethod::EnterpriseListPeople
            | ProductMethod::EnterpriseSearchPeople
            | ProductMethod::EnterpriseListTeams
            | ProductMethod::OrganizationListKeys
            | ProductMethod::OrganizationAttestGateway
            | ProductMethod::OrganizationAttestGuest
            | ProductMethod::ShareOffersCreate
            | ProductMethod::ShareOffersRevoke
            | ProductMethod::ShareOffersList
            | ProductMethod::OrganizationLink
            | ProductMethod::OrganizationUnlink
            | ProductMethod::OrganizationGetLink
            | ProductMethod::OrganizationProveGateway
            | ProductMethod::GuestsGetKey
            | ProductMethod::GuestsDial
            | ProductMethod::GuestsHangUp,
        ) => admit_grant(state, session, "owner.surface").await,
        Some(
            ProductMethod::SharesSet
            | ProductMethod::SharesRevoke
            | ProductMethod::SharesList
            | ProductMethod::SharesListReceived
            | ProductMethod::SharesListSessions
            | ProductMethod::SharesGetCandidates,
        ) if !shown_to_by_a_share(session) => admit_grant(state, session, "owner.surface").await,
        Some(ProductMethod::PagesCopy | ProductMethod::PagesCreateArtifact) => {
            admit_grant(state, session, "artifacts.change").await
        }
        _ => Ok(()),
    }
}

fn shown_to_by_a_share(session: &AuthenticatedSession) -> bool {
    let credential = session.context().credential_id().as_str();
    is_guest(session) || credential.starts_with(VISITOR_CREDENTIAL_PREFIX)
}

fn may_list(
    state: &ProductRouteState,
    session: &AuthenticatedSession,
    owner: &OwnerRef,
) -> Result<(), &'static str> {
    let policy = state
        .reads
        .conversation_access
        .as_deref()
        .ok_or("unavailable")?;
    let context = session.context();
    let owner = Owner::new(context.organization_id().clone(), owner.clone());
    let ask = AccessAsk {
        subject: AccessSubject::Person {
            organization: context.organization_id(),
            principal: context.principal_id(),
            app_namespace: context.app_namespace(),
        },
        action: AccessAction::List,
        resource: AccessResource::Catalogue {
            owner: &owner,
            app_namespace: &AppNamespace::DEFAULT,
        },
        held: None,
        request: RequestShape::default(),
        target: None,
    };
    match policy.evaluate(&ask) {
        AccessDecision::Allow { .. } => Ok(()),
        AccessDecision::Deny(AccessDenial::Unavailable) => Err("busy"),
        AccessDecision::Deny(_) => Err("not_allowed"),
    }
}
