mod gateways;
mod offers;
mod refusals;
mod seal;
mod statements;

use std::sync::Arc;

use nessa_auth::application::ports::Clock;
use nessa_auth::domain::pairing::DeviceKey;
use nessa_gateway_frame::{Refused, Routes};
use nessa_product_values::SharedRefusal;
use nessa_protocol::product::methods::{
    OrgAttestGateway, OrgAttestSession, OrgKeys, ShareOffer, ShareOfferRevoke, ShareOffers,
};

pub use seal::SignerSeal;
pub use statements::{OrgAttest, OrgSeal};

pub struct AttestArea {
    pub attest: OrgAttest,
    pub clock: Arc<dyn Clock>,
}

impl AttestArea {
    pub fn routes(self) -> Routes {
        let area = Arc::new(self);
        Routes::new()
            .on::<OrgKeys, _>(&area)
            .on::<OrgAttestGateway, _>(&area)
            .on::<OrgAttestSession, _>(&area)
            .on::<ShareOffer, _>(&area)
            .on::<ShareOfferRevoke, _>(&area)
            .on::<ShareOffers, _>(&area)
    }
}

fn key<E>(hex: &str) -> Result<DeviceKey, Refused<E>> {
    DeviceKey::from_hex(hex).ok_or(Refused::Shared(SharedRefusal::InvalidRequest))
}
