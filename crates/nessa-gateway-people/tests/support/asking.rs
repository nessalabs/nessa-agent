use nessa_gateway_frame::{Caller, Handle, Refused};
use nessa_product_values::{ErrorCode, Method};
use serde_json::Value;

#[derive(Debug, PartialEq)]
pub enum Happened {
    Nothing,
    Unknown,
}

pub type Said = (Happened, &'static str, Option<Value>);

pub async fn ask<M: Method>(
    area: &impl Handle<M>,
    caller: &Caller,
    params: Value,
) -> Result<Value, Said> {
    let params = serde_json::from_value::<M::Params>(params).expect("the params are the method's");
    let answer = area.handle(caller, params).await;
    answer
        .map(|answer| serde_json::to_value(answer).unwrap())
        .map_err(|refused| match refused {
            Refused::Because(code) => (Happened::Nothing, code.code(), code.details()),
            Refused::Unknown(code) => (Happened::Unknown, code.code(), code.details()),
            Refused::Shared(code) => (Happened::Nothing, code.code(), code.details()),
            Refused::UnknownShared(code) => (Happened::Unknown, code.code(), code.details()),
        })
}
