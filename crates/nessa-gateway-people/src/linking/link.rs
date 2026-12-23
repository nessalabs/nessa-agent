use std::sync::Arc;

use async_trait::async_trait;
use nessa_auth::adapters::org_statement::open;
use nessa_auth::application::org_link::{may_hold, HeldLink, LinkOrg, OrgLink as Linked};
use nessa_auth::application::org_offers::MAX_OFFERS_PER_SENDER;
use nessa_auth::domain::pairing::DeviceKey;
use nessa_auth::domain::{OrganizationId, PrincipalId};
use nessa_contract_people::methods::{OrgGatewayProof, OrgLink, OrgLinkStatus, OrgUnlink};
use nessa_contract_people::methods::{
    OrgGatewayProofError, OrgLinkError, OrgLinkStatusError, OrgUnlinkError,
};
use nessa_contract_people::shapes::{
    OfferSubject, OrgGatewayProofParams, OrgGatewayProofResult, OrgLinkParams, OrgLinkStatusResult,
    OrgLinkView, OrgUnlinkResult,
};
use nessa_gateway_frame::{Caller, Handle, Refused};
use nessa_product_values::NoParams;

use super::refusals::{may_not_hold, not_linked, statement};
use super::{well_formed, LinkingArea, NotLinked};

impl LinkingArea {
    async fn link_may_have_changed(&self) {
        if let Some(visits) = &self.visits {
            visits.link_may_have_changed().await;
        }
    }
}

#[async_trait]
impl Handle<OrgLink> for LinkingArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: OrgLinkParams,
    ) -> Result<OrgLinkStatusResult, Refused<OrgLinkError>> {
        let unavailable = || Refused::Because(OrgLinkError::OrgLinkUnavailable);
        let here = self.this_gateway.as_ref().ok_or_else(unavailable)?;
        let links = self.links.as_ref().ok_or_else(unavailable)?;
        let organization = well_formed(OrganizationId::new(params.organization_id).ok())?;
        let keys = params.keys.iter().map(|key| DeviceKey::from_hex(key));
        let keys = well_formed(keys.collect::<Option<Vec<_>>>())?;
        let registration =
            open(&params.registration).map_err(|refusal| Refused::Because(statement(refusal)))?;
        let now_ms = self.clock.unix_milliseconds();
        let asked = LinkOrg {
            this_gateway: &here.key,
            now_ms,
            renews: params.renews,
        };
        let (name, relay) = (params.organization_name, params.relay);
        let decide = Box::new(move |held: Option<&Linked>| {
            let owner =
                held.map(|link| registered_owner(link).ok_or(NotLinked::HeldLinkUnreadable));
            let owner = owner.transpose()?;
            let held = held.zip(owner.as_ref());
            let held = held.map(|(link, owner)| HeldLink { link, owner });
            asked
                .execute(organization, name, keys, &registration, relay, held)
                .map_err(NotLinked::Refused)
        });
        let linked = links.link(decide, caller.principal(), now_ms).await;
        if matches!(linked, Ok(_) | Err(NotLinked::OutcomeUnknown)) {
            self.link_may_have_changed().await;
        }
        Ok(OrgLinkStatusResult {
            link: Some(view(&linked.map_err(not_linked)?)),
            gateway_key: None,
            shared_with: None,
            shared_with_complete: None,
        })
    }
}

#[async_trait]
impl Handle<OrgUnlink> for LinkingArea {
    async fn handle(
        &self,
        caller: &Caller,
        _: NoParams,
    ) -> Result<OrgUnlinkResult, Refused<OrgUnlinkError>> {
        let links = self.links.clone();
        let links = links.ok_or(Refused::Because(OrgUnlinkError::OrgLinkUnavailable))?;
        let by = caller.principal().clone();
        let at_ms = self.clock.unix_milliseconds();
        let removed = match &self.this_gateway {
            Some(here) => {
                let guests = Arc::clone(&here.guests);
                let unlinked = here.guests.transact(move |transition| async move {
                    let removed = links.unlink(&by, at_ms).await?;
                    guests.release_all(&transition, &by);
                    Ok(removed)
                });
                unlinked.await
            }
            None => links.unlink(&by, at_ms).await,
        };
        self.link_may_have_changed().await;
        let removed = removed.map_err(|_| Refused::Unknown(OrgUnlinkError::OrgLinkUnavailable))?;
        Ok(OrgUnlinkResult {
            removed_shares: u64::try_from(removed).unwrap_or(u64::MAX),
        })
    }
}

#[async_trait]
impl Handle<OrgLinkStatus> for LinkingArea {
    async fn handle(
        &self,
        _: &Caller,
        _: NoParams,
    ) -> Result<OrgLinkStatusResult, Refused<OrgLinkStatusError>> {
        let unavailable = || Refused::Because(OrgLinkStatusError::OrgLinkUnavailable);
        let links = self.links.as_ref().ok_or_else(unavailable)?;
        let held = links
            .with_shares(self.clock.unix_milliseconds(), MAX_OFFERS_PER_SENDER)
            .await
            .map_err(|_| unavailable())?;
        Ok(OrgLinkStatusResult {
            gateway_key: self.this_gateway.as_ref().map(|here| here.key.hex()),
            link: held.as_ref().map(|held| view(&held.link)),
            shared_with_complete: held.as_ref().map(|held| held.complete),
            shared_with: held.map(|held| {
                let subjects = held.shared_with.iter().map(|subject| OfferSubject {
                    kind: subject.kind().to_owned(),
                    id: subject.id().to_owned(),
                });
                subjects.collect()
            }),
        })
    }
}

#[async_trait]
impl Handle<OrgGatewayProof> for LinkingArea {
    async fn handle(
        &self,
        _: &Caller,
        params: OrgGatewayProofParams,
    ) -> Result<OrgGatewayProofResult, Refused<OrgGatewayProofError>> {
        let unavailable = || Refused::Because(OrgGatewayProofError::OrgLinkUnavailable);
        let organization = well_formed(OrganizationId::new(params.organization_id).ok())?;
        let person = well_formed(PrincipalId::new(params.person).ok())?;
        let here = self.this_gateway.as_ref().ok_or_else(unavailable)?;
        let links = self.links.as_ref().ok_or_else(unavailable)?;
        let held = links.current().await.map_err(|_| unavailable())?;
        let owner = held
            .as_ref()
            .map(|link| registered_owner(link).ok_or_else(unavailable));
        let owner = owner.transpose()?;
        let held = held.as_ref().zip(owner.as_ref());
        let held = held.map(|(link, owner)| HeldLink { link, owner });
        may_hold(held, &organization, &person).map_err(may_not_hold)?;
        let proved_at_ms = self.clock.unix_milliseconds();
        let proof = here.prover.prove(&organization, &person, proved_at_ms);
        let proof = proof.ok_or_else(unavailable)?;
        Ok(OrgGatewayProofResult {
            gateway_key: here.key.hex(),
            proof: proof.iter().map(|byte| format!("{byte:02x}")).collect(),
            proved_at_ms,
        })
    }
}

fn registered_owner(link: &Linked) -> Option<PrincipalId> {
    let registration = open(link.registration()).ok()?;
    registration.registered_owner().cloned()
}

fn view(link: &Linked) -> OrgLinkView {
    OrgLinkView {
        organization_id: link.organization().as_str().to_owned(),
        organization_name: link.organization_name().to_owned(),
        keys: link.keys().iter().map(DeviceKey::hex).collect(),
        registered_until_ms: link.registered_until_ms(),
        renew_from_ms: link.renew_from_ms(),
        relay: link.relay().map(str::to_owned),
    }
}
