use nessa_gateway_frame::Refused;
use nessa_product_values::shapes::ConversationErrorCode;
use nessa_product_values::{Applied, ErrorCode, ReadBack, SharedRefusal, UnlistedCode};
use serde_json::Value;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Failed {
    pub code: ConversationErrorCode,
    pub applied: Applied,
}

impl From<Failed> for Refused<UnlistedCode> {
    fn from(Failed { code, applied }: Failed) -> Self {
        let code = UnlistedCode(code.as_str());
        match applied {
            Applied::No => Self::Because(code),
            Applied::Unknown => Self::Unknown(code),
        }
    }
}

pub(crate) fn told<E: ReadBack>(
    code: &str,
    details: Option<Value>,
    applied: Applied,
) -> Refused<E> {
    let own = E::from_wire(code, details).ok_or_else(|| shared(code));
    match (applied, own) {
        (Applied::No, Ok(own)) => Refused::Because(own),
        (Applied::No, Err(shared)) => Refused::Shared(shared),
        (Applied::Unknown, Ok(own)) => Refused::Unknown(own),
        (Applied::Unknown, Err(shared)) => Refused::UnknownShared(shared),
    }
}

fn shared(code: &str) -> SharedRefusal {
    [SharedRefusal::InvalidRequest, SharedRefusal::NotAllowed]
        .into_iter()
        .find(|shared| shared.code() == code)
        .unwrap_or(SharedRefusal::Unavailable)
}
