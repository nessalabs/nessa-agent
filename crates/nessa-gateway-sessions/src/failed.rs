use nessa_gateway_frame::Refused;
use nessa_product_values::shapes::ConversationErrorCode;
use nessa_product_values::Applied;
use nessa_product_values::UnlistedCode;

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
