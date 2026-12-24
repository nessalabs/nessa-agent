use nessa_gateway_frame::Refused;
use nessa_product_values::{ReadBack, SharedRefusal};
use serde::Serialize;
use serde_json::Value;

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Refusal {
    reason: Reason,
    nothing_happened: bool,
}

#[derive(Clone, Debug, PartialEq)]
enum Reason {
    Own {
        code: &'static str,
        details: Option<Value>,
    },
    Shared(SharedRefusal),
}

impl Refusal {
    pub(super) const INVALID: Self = Self {
        reason: Reason::Shared(SharedRefusal::InvalidRequest),
        nothing_happened: true,
    };

    pub(super) fn own(code: &'static str) -> Self {
        Self {
            reason: Reason::Own {
                code,
                details: None,
            },
            nothing_happened: true,
        }
    }

    pub(super) fn shared(refusal: SharedRefusal) -> Self {
        Self {
            reason: Reason::Shared(refusal),
            nothing_happened: true,
        }
    }

    pub(super) fn with(self, beside: Option<impl Serialize>) -> Self {
        let told = beside.and_then(|beside| serde_json::to_value(beside).ok());
        match self.reason {
            Reason::Own { code, .. } => Self {
                reason: Reason::Own {
                    code,
                    details: told,
                },
                ..self
            },
            Reason::Shared(_) => self,
        }
    }

    pub(super) fn is_sure(&self) -> bool {
        self.nothing_happened
    }

    pub(super) fn perhaps_done(self) -> Self {
        Self {
            nothing_happened: false,
            ..self
        }
    }
}

impl<E: ReadBack> From<Refusal> for Refused<E> {
    fn from(refusal: Refusal) -> Self {
        let Refusal {
            reason,
            nothing_happened,
        } = refusal;
        let shared = match reason {
            Reason::Own { code, details } => match E::from_wire(code, details) {
                Some(own) if nothing_happened => return Self::Because(own),
                Some(own) => return Self::Unknown(own),
                None => {
                    tracing::error!(code, "a method gave a reason that it does not list");
                    SharedRefusal::Unavailable
                }
            },
            Reason::Shared(shared) => shared,
        };
        if nothing_happened {
            Self::Shared(shared)
        } else {
            Self::UnknownShared(shared)
        }
    }
}
