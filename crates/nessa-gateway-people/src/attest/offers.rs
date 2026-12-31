use async_trait::async_trait;
use nessa_auth::application::org_offers::{OfferRequest, ShareOffer as Offer};
use nessa_auth::domain::OwnerRef;
use nessa_contract_people::methods::{
    ShareOffersCreate, ShareOffersCreateError, ShareOffersList, ShareOffersListError,
    ShareOffersRevoke, ShareOffersRevokeError,
};
use nessa_contract_people::shapes::{
    OfferSubject, ShareOfferView, ShareOffersCreateParams, ShareOffersCreateResult,
    ShareOffersListParams, ShareOffersListResult, ShareOffersRevokeParams,
};
use nessa_gateway_frame::{Caller, Handle, Refused};
use nessa_product_values::shapes::EmptyResult;
use nessa_product_values::SharedRefusal;

use super::{key, AttestArea};

#[async_trait]
impl Handle<ShareOffersCreate> for AttestArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: ShareOffersCreateParams,
    ) -> Result<ShareOffersCreateResult, Refused<ShareOffersCreateError>> {
        let subject = OwnerRef::parse(&params.subject.kind, &params.subject.id);
        let request = OfferRequest {
            request_id: params.request_id,
            gateway_key: key(&params.gateway_key)?,
            relay: params.relay,
            subject: subject.ok_or(Refused::Shared(SharedRefusal::InvalidRequest))?,
            title: params.title,
        };
        let (organization, principal) = (caller.organization(), caller.principal());
        let offer_id = self.attest.offer(organization, principal, request).await?;
        Ok(ShareOffersCreateResult { offer_id })
    }
}

#[async_trait]
impl Handle<ShareOffersRevoke> for AttestArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: ShareOffersRevokeParams,
    ) -> Result<EmptyResult, Refused<ShareOffersRevokeError>> {
        let (organization, principal) = (caller.organization(), caller.principal());
        let withdrawn: Result<(), Refused<ShareOffersRevokeError>> = self
            .attest
            .withdraw(organization, principal, &params.offer_id)
            .await
            .map_err(Into::into);
        if matches!(
            withdrawn,
            Ok(()) | Err(Refused::Unknown(_) | Refused::UnknownShared(_))
        ) {
            self.reaches_may_have_changed();
        }
        withdrawn?;
        Ok(EmptyResult {})
    }
}

#[async_trait]
impl Handle<ShareOffersList> for AttestArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: ShareOffersListParams,
    ) -> Result<ShareOffersListResult, Refused<ShareOffersListError>> {
        let (organization, principal) = (caller.organization(), caller.principal());
        let offers = if params.sent == Some(true) {
            self.attest.sent(organization, principal).await?
        } else {
            self.attest.offers(organization, principal).await?
        };
        Ok(ShareOffersListResult {
            items: offers.into_iter().map(view).collect(),
        })
    }
}

fn view(offer: Offer) -> ShareOfferView {
    ShareOfferView {
        offer_id: offer.id,
        gateway_key: offer.gateway_key.hex(),
        relay: offer.relay,
        from: offer.from.as_str().to_owned(),
        subject: OfferSubject {
            kind: offer.subject.kind().to_owned(),
            id: offer.subject.id().to_owned(),
        },
        title: offer.title,
        offered_at_ms: offer.offered_at_ms,
    }
}
