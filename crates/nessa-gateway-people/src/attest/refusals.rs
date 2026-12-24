use nessa_contract_people::methods::{
    OrganizationAttestGatewayError, OrganizationAttestGuestError, ShareOffersCreateError,
    ShareOffersListError, ShareOffersRevokeError,
};
use nessa_gateway_frame::Refused;
use nessa_product_values::SharedRefusal;

use super::statements::OrgRefusal;

macro_rules! from_registry {
    ($($error:ident $unavailable:ident {
        $($refusal:ident => $code:ident,)*
    } never { $($never:ident)* })*) => {$(
        impl From<OrgRefusal> for Refused<$error> {
            fn from(refusal: OrgRefusal) -> Self {
                match refusal {
                    OrgRefusal::Invalid => Self::Shared(SharedRefusal::InvalidRequest),
                    $(OrgRefusal::$refusal => Self::Because($error::$code),)*
                    OrgRefusal::Unavailable $(| OrgRefusal::$never)* => {
                        Self::$unavailable($error::OrgUnavailable)
                    }
                }
            }
        }
    )*};
}

from_registry! {
    OrganizationAttestGatewayError Unknown {
        NotAMember => NotAMember,
        ProofInvalid => GatewayProofInvalid,
        Capacity => OfferLimitReached,
    } never { NoOffer NotRegistered SubjectNotFound OfferNotFound }
    OrganizationAttestGuestError Unknown {
        NotAMember => NotAMember,
        NoOffer => NoOffer,
        Capacity => OfferLimitReached,
    } never { ProofInvalid NotRegistered SubjectNotFound OfferNotFound }
    ShareOffersCreateError Unknown {
        NotAMember => NotAMember,
        NotRegistered => NotRegistered,
        SubjectNotFound => SubjectNotFound,
        Capacity => OfferLimitReached,
    } never { ProofInvalid NoOffer OfferNotFound }
    ShareOffersRevokeError Unknown {
        NotAMember => NotAMember,
        OfferNotFound => OfferNotFound,
        Capacity => OfferLimitReached,
    } never { ProofInvalid NoOffer NotRegistered SubjectNotFound }
    ShareOffersListError Because {
        NotAMember => NotAMember,
    } never { ProofInvalid NoOffer NotRegistered SubjectNotFound OfferNotFound Capacity }
}
