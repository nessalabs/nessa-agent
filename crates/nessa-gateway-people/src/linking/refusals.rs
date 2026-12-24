use nessa_auth::application::org_link::LinkRefusal;
use nessa_auth::domain::org_statement::StatementRefusal;
use nessa_contract_people::methods::{
    GuestsDialError, GuestsGetKeyError, GuestsHangUpError, OrganizationLinkError,
    OrganizationProveGatewayError,
};
use nessa_gateway_frame::Refused;
use nessa_product_values::SharedRefusal;

use super::{NotLinked, VisitRefusal};
use crate::statement_code::statement_code;

pub(super) fn statement(refusal: StatementRefusal) -> OrganizationLinkError {
    statement_code!(OrganizationLinkError, refusal, StatementOlder)
}

pub(super) fn not_linked(refusal: NotLinked) -> Refused<OrganizationLinkError> {
    Refused::Because(match refusal {
        NotLinked::Refused(LinkRefusal::Malformed) => {
            return Refused::Shared(SharedRefusal::InvalidRequest)
        }
        NotLinked::OutcomeUnknown => return Refused::UnknownShared(SharedRefusal::Unavailable),
        NotLinked::HeldLinkUnreadable => return Refused::Shared(SharedRefusal::Unavailable),
        NotLinked::Refused(LinkRefusal::OtherOrganization) => {
            OrganizationLinkError::OrganizationMismatch
        }
        NotLinked::Refused(LinkRefusal::OtherPerson) => OrganizationLinkError::PersonMismatch,
        NotLinked::Refused(LinkRefusal::Changed) => {
            return Refused::Shared(SharedRefusal::RevisionMoved { revision: None })
        }
        NotLinked::Refused(LinkRefusal::Statement(refusal)) => statement(refusal),
    })
}

pub(super) fn may_not_hold(refusal: LinkRefusal) -> Refused<OrganizationProveGatewayError> {
    Refused::Because(match refusal {
        LinkRefusal::OtherOrganization => OrganizationProveGatewayError::OrganizationMismatch,
        LinkRefusal::OtherPerson => OrganizationProveGatewayError::PersonMismatch,
        LinkRefusal::Malformed | LinkRefusal::Changed | LinkRefusal::Statement(_) => {
            return Refused::Shared(SharedRefusal::Unavailable)
        }
    })
}

macro_rules! from_visits {
    ($($error:ident)*) => {$(
        impl From<VisitRefusal> for Refused<$error> {
            fn from(refusal: VisitRefusal) -> Self {
                match refusal {
                    VisitRefusal::NotTheLinker => Self::Shared(SharedRefusal::NotAllowed),
                    VisitRefusal::NotLinked => Self::Because($error::OrganizationNotLinked),
                    VisitRefusal::Unavailable
                    | VisitRefusal::Capacity
                    | VisitRefusal::Statement(_) => Self::Shared(SharedRefusal::Unavailable),
                }
            }
        }
    )*};
}

from_visits! { GuestsGetKeyError GuestsHangUpError }

pub(super) fn not_dialed(refusal: VisitRefusal) -> Refused<GuestsDialError> {
    Refused::Because(match refusal {
        VisitRefusal::NotTheLinker => return Refused::Shared(SharedRefusal::NotAllowed),
        VisitRefusal::NotLinked => GuestsDialError::OrganizationNotLinked,
        VisitRefusal::Capacity => GuestsDialError::GuestLimitReached,
        VisitRefusal::Unavailable => return Refused::Shared(SharedRefusal::Unavailable),
        VisitRefusal::Statement(refusal) => {
            statement_code!(GuestsDialError, refusal, StatementExpired)
        }
    })
}
