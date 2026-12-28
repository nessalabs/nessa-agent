use async_trait::async_trait;
use nessa_auth::application::identity_verifier::MembershipSource;
use nessa_auth::{
    application::hosted_people::InviteId, application::hosted_people::InvitedBy,
    application::hosted_people::WaitingInvite,
};
use nessa_contract_people::methods::{
    InvitesList, InvitesListError, OrganizationGetMembershipSource,
    OrganizationGetMembershipSourceError,
};
use nessa_contract_people::shapes::{
    InvitesListParams, InvitesListResult, MembershipSource as WireSource,
    OrganizationGetMembershipSourceResult, PersonInvite,
};
use nessa_gateway_frame::{Caller, Handle, Refused};
use nessa_product_values::{NoParams, SharedRefusal};

use super::refusals::FromRoster;
use super::{wire_role, PeopleArea};

const INVITES_PAGE: usize = 32;

#[async_trait]
impl Handle<OrganizationGetMembershipSource> for PeopleArea {
    async fn handle(
        &self,
        _: &Caller,
        _: NoParams,
    ) -> Result<OrganizationGetMembershipSourceResult, Refused<OrganizationGetMembershipSourceError>>
    {
        let roster = self.roster.as_ref();
        Ok(OrganizationGetMembershipSourceResult {
            source: roster.map(|roster| wire_source(roster.source)),
            managed: roster.is_some_and(|roster| roster.people.manages(roster.source)),
        })
    }
}

#[async_trait]
impl Handle<InvitesList> for PeopleArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: InvitesListParams,
    ) -> Result<InvitesListResult, Refused<InvitesListError>> {
        let after = match params.after {
            Some(after) => Some(
                InviteId::parse(&after).ok_or(Refused::Shared(SharedRefusal::InvalidRequest))?,
            ),
            None => None,
        };
        let (people, act) = self.roster(caller)?;
        let waiting = people.list_invites(&act).await;
        Ok(page(waiting.map_err(FromRoster::refused)?, after.as_ref()))
    }
}

fn page(mut waiting: Vec<WaitingInvite>, after: Option<&InviteId>) -> InvitesListResult {
    waiting.retain(|invite| after.is_none_or(|after| &invite.id > after));
    waiting.sort_by(|left, right| left.id.cmp(&right.id));
    let more = waiting.len() > INVITES_PAGE;
    waiting.truncate(INVITES_PAGE);
    InvitesListResult {
        next: waiting
            .last()
            .filter(|_| more)
            .map(|last| last.id.as_str().to_owned()),
        items: waiting.into_iter().map(wire_invite).collect(),
    }
}

fn wire_invite(invite: WaitingInvite) -> PersonInvite {
    PersonInvite {
        invite_id: invite.id.as_str().to_owned(),
        email: invite.email.as_str().to_owned(),
        role: wire_role(invite.role),
        display_name: invite.display_name.map(|name| name.as_str().to_owned()),
        invited_by: match invite.invited_by {
            InvitedBy::Principal(principal) => Some(principal.as_str().to_owned()),
            InvitedBy::Deployment | InvitedBy::Provider => None,
        },
        invited_at_seconds: invite.at,
        expires_at_seconds: invite.expires_at,
    }
}

fn wire_source(source: MembershipSource) -> WireSource {
    match source {
        MembershipSource::Feed => WireSource::Feed,
        MembershipSource::Listing => WireSource::Listing,
        MembershipSource::Roster => WireSource::Roster,
        MembershipSource::Token => WireSource::Token,
    }
}
