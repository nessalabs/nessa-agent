mod gateways;
mod offers;
mod refusals;
mod seal;
mod statements;

use std::sync::Arc;

use nessa_auth::application::ports::Clock;
use nessa_auth_pairing::domain::pairing::DeviceKey;
use nessa_contract_people::methods::{
    OrganizationAttestGateway, OrganizationAttestGuest, OrganizationListKeys, ShareOffersCreate,
    ShareOffersList, ShareOffersRevoke,
};
use nessa_gateway_frame::{Refused, Routes};
use nessa_product_values::SharedRefusal;

use crate::groups::WhoReaches;
pub use seal::SignerSeal;
pub use statements::{OrgAttest, OrgSeal};

pub struct AttestArea {
    pub attest: OrgAttest,
    pub clock: Arc<dyn Clock>,
    pub reaches: Option<Arc<dyn WhoReaches>>,
}

impl AttestArea {
    pub fn routes(self) -> Routes {
        let area = Arc::new(self);
        Routes::new()
            .on::<OrganizationListKeys, _>(&area)
            .on::<OrganizationAttestGateway, _>(&area)
            .on::<OrganizationAttestGuest, _>(&area)
            .on::<ShareOffersCreate, _>(&area)
            .on::<ShareOffersRevoke, _>(&area)
            .on::<ShareOffersList, _>(&area)
    }

    pub(super) fn reaches_may_have_changed(&self) {
        if let Some(reaches) = &self.reaches {
            reaches.may_have_changed();
        }
    }
}

fn key<E>(hex: &str) -> Result<DeviceKey, Refused<E>> {
    DeviceKey::from_hex(hex).ok_or(Refused::Shared(SharedRefusal::InvalidRequest))
}
