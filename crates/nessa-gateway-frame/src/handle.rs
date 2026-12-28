use async_trait::async_trait;
use nessa_product_values::{Method, Reason, SharedRefusal};

use crate::caller::Caller;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Refused<E> {
    Because(E),
    Shared(SharedRefusal),
    Unknown(E),
    UnknownShared(SharedRefusal),
}

impl<E> Refused<E> {
    pub fn nothing_done(reason: Reason<E>) -> Self {
        match reason {
            Reason::Own(error) => Self::Because(error),
            Reason::Shared(shared) => Self::Shared(shared),
        }
    }

    pub fn maybe_done(reason: Reason<E>) -> Self {
        match reason {
            Reason::Own(error) => Self::Unknown(error),
            Reason::Shared(shared) => Self::UnknownShared(shared),
        }
    }
}

#[macro_export]
macro_rules! reason {
    (@shared $shared:ident) => {
        $crate::Reason::Shared($crate::SharedRefusal::$shared)
    };
    ($error:ty, InvalidRequest) => {
        $crate::reason!(@shared InvalidRequest)
    };
    ($error:ty, NotAllowed) => {
        $crate::reason!(@shared NotAllowed)
    };
    ($error:ty, NotSignedIn) => {
        $crate::reason!(@shared NotSignedIn)
    };
    ($error:ty, TooLarge) => {
        $crate::reason!(@shared TooLarge)
    };
    ($error:ty, Busy) => {
        $crate::reason!(@shared Busy)
    };
    ($error:ty, Unavailable) => {
        $crate::reason!(@shared Unavailable)
    };
    ($error:ty, NotSupported) => {
        $crate::reason!(@shared NotSupported)
    };
    ($error:ty, RequestReused) => {
        $crate::reason!(@shared RequestReused)
    };
    ($error:ty, RevisionMoved) => {
        $crate::Reason::Shared($crate::SharedRefusal::RevisionMoved { revision: None })
    };
    ($error:ty, $own:ident) => {
        $crate::Reason::Own(<$error>::$own)
    };
}

#[macro_export]
macro_rules! refused {
    (Because $error:ty, $code:ident) => {
        $crate::Refused::nothing_done($crate::reason!($error, $code))
    };
    (Unknown $error:ty, $code:ident) => {
        $crate::Refused::maybe_done($crate::reason!($error, $code))
    };
}

#[async_trait]
pub trait Handle<M: Method>: Send + Sync {
    async fn handle(
        &self,
        caller: &Caller,
        params: M::Params,
    ) -> Result<M::Answer, Refused<M::Error>>;
}
