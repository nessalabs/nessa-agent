use nessa_auth::application::org_link::LinkRefusal;
use nessa_auth::domain::org_statement::StatementRefusal;
use nessa_gateway_frame::Refused;
use nessa_product_values::SharedRefusal;
use nessa_protocol::product::methods::{
    GuestDialError, GuestHangUpError, GuestKeyError, OrgGatewayProofError, OrgLinkError,
};

use super::{NotLinked, VisitRefusal};

macro_rules! statement_code {
    ($error:ident, $refusal:expr, $older:ident) => {
        match $refusal {
            StatementRefusal::Malformed => $error::StatementMalformed,
            StatementRefusal::BadSignature => $error::StatementBadSignature,
            StatementRefusal::WrongKind => $error::StatementWrongKind,
            StatementRefusal::UnknownSigner => $error::StatementUnknownSigner,
            StatementRefusal::OtherOrganization => $error::StatementOtherOrganization,
            StatementRefusal::OtherGateway => $error::StatementOtherGateway,
            StatementRefusal::OtherKey => $error::StatementOtherKey,
            StatementRefusal::NotYetValid => $error::StatementNotYetValid,
            StatementRefusal::Expired => $error::StatementExpired,
            StatementRefusal::TooLong => $error::StatementTooLong,
            StatementRefusal::Older => $error::$older,
        }
    };
}

pub(super) fn statement(refusal: StatementRefusal) -> OrgLinkError {
    statement_code!(OrgLinkError, refusal, StatementOlder)
}

pub(super) fn not_linked(refusal: NotLinked) -> Refused<OrgLinkError> {
    Refused::Because(match refusal {
        NotLinked::Refused(LinkRefusal::Malformed) => {
            return Refused::Shared(SharedRefusal::InvalidRequest)
        }
        NotLinked::OutcomeUnknown => return Refused::Unknown(OrgLinkError::OrgLinkUnavailable),
        NotLinked::HeldLinkUnreadable => OrgLinkError::OrgLinkUnavailable,
        NotLinked::Refused(LinkRefusal::OtherOrganization) => OrgLinkError::OrgMismatch,
        NotLinked::Refused(LinkRefusal::OtherPerson) => OrgLinkError::PersonMismatch,
        NotLinked::Refused(LinkRefusal::Changed) => OrgLinkError::OrgLinkChanged,
        NotLinked::Refused(LinkRefusal::Statement(refusal)) => statement(refusal),
    })
}

pub(super) fn may_not_hold(refusal: LinkRefusal) -> Refused<OrgGatewayProofError> {
    Refused::Because(match refusal {
        LinkRefusal::OtherOrganization => OrgGatewayProofError::OrgMismatch,
        LinkRefusal::OtherPerson => OrgGatewayProofError::PersonMismatch,
        LinkRefusal::Malformed | LinkRefusal::Changed | LinkRefusal::Statement(_) => {
            OrgGatewayProofError::OrgLinkUnavailable
        }
    })
}

macro_rules! from_visits {
    ($($error:ident)*) => {$(
        impl From<VisitRefusal> for Refused<$error> {
            fn from(refusal: VisitRefusal) -> Self {
                match refusal {
                    VisitRefusal::NotTheLinker => Self::Shared(SharedRefusal::NotAllowed),
                    VisitRefusal::NotLinked => Self::Because($error::OrgNotLinked),
                    VisitRefusal::Unavailable
                    | VisitRefusal::Capacity
                    | VisitRefusal::Statement(_) => Self::Because($error::GuestUnavailable),
                }
            }
        }
    )*};
}

from_visits! { GuestKeyError GuestHangUpError }

pub(super) fn not_dialed(refusal: VisitRefusal) -> Refused<GuestDialError> {
    Refused::Because(match refusal {
        VisitRefusal::NotTheLinker => return Refused::Shared(SharedRefusal::NotAllowed),
        VisitRefusal::NotLinked => GuestDialError::OrgNotLinked,
        VisitRefusal::Capacity => GuestDialError::GuestCapacity,
        VisitRefusal::Unavailable => GuestDialError::GuestUnavailable,
        VisitRefusal::Statement(refusal) => {
            statement_code!(GuestDialError, refusal, StatementExpired)
        }
    })
}
