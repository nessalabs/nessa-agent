use super::org_attest::{admitted, code, key};
use super::socket::{failure, success};
use super::state::ProductRouteState;
use nessa_auth::application::{org_offers::OfferRequest, session::AuthenticatedSession};
use nessa_auth::domain::{pairing::DeviceKey, OwnerRef};
use nessa_protocol::product::generated::{
    EmptyResult, OfferSubject, OrgErrorCode, ProductMethod, ShareOfferParams, ShareOfferResult,
    ShareOfferRevokeParams, ShareOfferView, ShareOffersParams, ShareOffersResult,
};
use nessa_protocol::protocol::{OutgoingMessage, RequestFrame};

pub(super) async fn dispatch(
    state: &ProductRouteState,
    session: &AuthenticatedSession,
    method: ProductMethod,
    frame: RequestFrame,
) -> OutgoingMessage {
    let answer = async {
        let org = admitted(state, session).await?;
        let context = session.context();
        let organization = context.organization_id();
        let caller = context.principal_id();
        match method {
            ProductMethod::ShareOffer => {
                let params: ShareOfferParams = serde_json::from_value(frame.params.clone())
                    .map_err(|_| OrgErrorCode::InvalidRequest)?;
                let request = OfferRequest {
                    request_id: params.request_id,
                    gateway_key: key(&params.gateway_key)?,
                    relay: params.relay,
                    subject: OwnerRef::parse(&params.subject.kind, &params.subject.id)
                        .ok_or(OrgErrorCode::InvalidRequest)?,
                    title: params.title,
                };
                let offer_id = org
                    .offer(organization, caller, request)
                    .await
                    .map_err(code)?;
                Ok(success(&frame.id, &ShareOfferResult { offer_id }))
            }
            ProductMethod::ShareOfferRevoke => {
                let params: ShareOfferRevokeParams = serde_json::from_value(frame.params.clone())
                    .map_err(|_| OrgErrorCode::InvalidRequest)?;
                org.withdraw(organization, caller, &params.offer_id)
                    .await
                    .map_err(code)?;
                Ok(success(&frame.id, &EmptyResult {}))
            }
            ProductMethod::ShareOffers => {
                let params: ShareOffersParams = serde_json::from_value(frame.params.clone())
                    .map_err(|_| OrgErrorCode::InvalidRequest)?;
                let offers = if params.sent == Some(true) {
                    org.sent(organization, caller).await
                } else {
                    org.offers(organization, caller).await
                }
                .map_err(code)?;
                Ok(success(
                    &frame.id,
                    &ShareOffersResult {
                        offers: offers
                            .into_iter()
                            .map(|offer| ShareOfferView {
                                offer_id: offer.id,
                                gateway_key: DeviceKey::hex(&offer.gateway_key),
                                relay: offer.relay,
                                from: offer.from.as_str().to_owned(),
                                subject: OfferSubject {
                                    kind: offer.subject.kind().to_owned(),
                                    id: offer.subject.id().to_owned(),
                                },
                                title: offer.title,
                                offered_at_ms: offer.offered_at_ms,
                            })
                            .collect(),
                    },
                ))
            }
            _ => Err(OrgErrorCode::InvalidRequest),
        }
    }
    .await;
    answer.unwrap_or_else(|code: OrgErrorCode| {
        tracing::info!(code = code.as_str(), "share offer command refused");
        failure(&frame.id, code.as_str())
    })
}
