use async_trait::async_trait;
use nessa_product_values::{Method, SharedRefusal};

use crate::caller::Caller;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Refused<E> {
    Because(E),
    Shared(SharedRefusal),
    Unknown(E),
    UnknownShared(SharedRefusal),
}

#[async_trait]
pub trait Handle<M: Method>: Send + Sync {
    async fn handle(
        &self,
        caller: &Caller,
        params: M::Params,
    ) -> Result<M::Answer, Refused<M::Error>>;
}
