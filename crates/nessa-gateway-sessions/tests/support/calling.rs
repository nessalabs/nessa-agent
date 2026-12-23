use nessa_gateway_frame::testing::{owner, person};
use nessa_gateway_frame::{Caller, Handle, Refused};
use nessa_product_values::{Method, SharedRefusal};
use nessa_protocol::product::methods::UnlistedCode;
use nessa_protocol::product_contract::generated::ConversationErrorCode;
use serde_json::Value;

pub type Told = Result<Value, Refused<UnlistedCode>>;

pub fn caller(principal: &str) -> Caller {
    owner(person(principal, "org"))
}

pub async fn call<M: Method<Error = UnlistedCode>>(
    area: &impl Handle<M>,
    caller: &Caller,
    params: Value,
) -> Told {
    let Ok(params) = serde_json::from_value(params) else {
        return Err(Refused::Shared(SharedRefusal::InvalidRequest));
    };
    let answer = Handle::<M>::handle(area, caller, params).await?;
    Ok(serde_json::to_value(answer).expect("an answer is JSON"))
}

pub fn because(code: ConversationErrorCode) -> Told {
    Err(Refused::Because(UnlistedCode(code.as_str())))
}

pub fn unknown(code: ConversationErrorCode) -> Told {
    Err(Refused::Unknown(UnlistedCode(code.as_str())))
}

pub fn invalid() -> Told {
    Err(Refused::Shared(SharedRefusal::InvalidRequest))
}
