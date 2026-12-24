use std::fmt::Debug;

use serde::de::DeserializeOwned;
use serde::Serialize;
use serde_json::Value;

use crate::SharedRefusal;

impl SharedRefusal {
    /// Whether a refusal with this code passes on its own, so that asking
    /// again later can be answered.
    pub fn passes(code: &str) -> bool {
        matches!(Self::from_code(code), Some(Self::Busy | Self::Unavailable))
    }
}

/// A typed reason a method was refused.
pub trait ErrorCode: Debug + 'static {
    /// The code as the wire spells it.
    fn code(&self) -> &'static str;

    /// What the refusal says beside its code, when its schema gives it details.
    fn details(&self) -> Option<Value> {
        None
    }
}

/// A typed reason that can be found again by what the wire says of it.
pub trait ReadBack: ErrorCode + Sized {
    /// The reason that is told by this code and these details, when the method has it.
    fn from_wire(code: &str, details: Option<Value>) -> Option<Self>;
}

/// A reason of a method that may say more beside any of its reasons.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WithDetails<E, D> {
    /// The reason.
    pub reason: Reason<E>,
    /// What is said beside it. It goes before what the reason says itself.
    pub beside: Option<D>,
}

/// A method's own reason, or a shared one that has something said beside it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Reason<E> {
    /// One of the reasons the method lists.
    Own(E),
    /// A reason any method may give.
    Shared(SharedRefusal),
}

impl<E: ErrorCode> ErrorCode for Reason<E> {
    fn code(&self) -> &'static str {
        match self {
            Self::Own(own) => own.code(),
            Self::Shared(shared) => shared.code(),
        }
    }

    fn details(&self) -> Option<Value> {
        match self {
            Self::Own(own) => own.details(),
            Self::Shared(shared) => shared.details(),
        }
    }
}

impl<E: ErrorCode, D: Serialize + Debug + 'static> ErrorCode for WithDetails<E, D> {
    fn code(&self) -> &'static str {
        self.reason.code()
    }

    fn details(&self) -> Option<Value> {
        let beside = self.beside.as_ref();
        let beside = beside.and_then(|beside| serde_json::to_value(beside).ok());
        beside.or_else(|| self.reason.details())
    }
}

impl<E: ReadBack, D: Serialize + DeserializeOwned + Debug + 'static> ReadBack
    for WithDetails<E, D>
{
    /// A shared reason is the method's own only with something beside it.
    fn from_wire(code: &str, details: Option<Value>) -> Option<Self> {
        let own = E::from_wire(code, details.clone()).map(Reason::Own);
        let beside = details.and_then(|details| serde_json::from_value(details).ok());
        let shared = || {
            SharedRefusal::from_code(code)
                .filter(|_| beside.is_some())
                .map(Reason::Shared)
        };
        let reason = own.or_else(shared)?;
        Some(Self { reason, beside })
    }
}
