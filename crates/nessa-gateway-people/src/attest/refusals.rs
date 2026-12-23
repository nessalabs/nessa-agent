use nessa_gateway_frame::Refused;
use nessa_product_values::SharedRefusal;
use nessa_protocol::product::methods::{
    OrgAttestGatewayError, OrgAttestSessionError, ShareOfferError, ShareOfferRevokeError,
    ShareOffersError,
};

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
    OrgAttestGatewayError Unknown {
        NotAMember => NotAMember,
        ProofInvalid => GatewayProofInvalid,
        Capacity => OfferCapacity,
    } never { NoOffer NotRegistered SubjectNotFound OfferNotFound }
    OrgAttestSessionError Unknown {
        NotAMember => NotAMember,
        NoOffer => NoOffer,
        Capacity => OfferCapacity,
    } never { ProofInvalid NotRegistered SubjectNotFound OfferNotFound }
    ShareOfferError Unknown {
        NotAMember => NotAMember,
        NotRegistered => NotRegistered,
        SubjectNotFound => SubjectNotFound,
        Capacity => OfferCapacity,
    } never { ProofInvalid NoOffer OfferNotFound }
    ShareOfferRevokeError Unknown {
        NotAMember => NotAMember,
        OfferNotFound => OfferNotFound,
        Capacity => OfferCapacity,
    } never { ProofInvalid NoOffer NotRegistered SubjectNotFound }
    ShareOffersError Because {
        NotAMember => NotAMember,
    } never { ProofInvalid NoOffer NotRegistered SubjectNotFound OfferNotFound Capacity }
}
