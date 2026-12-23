use std::time::Duration;

use serde_json::Value;

use crate::generated::{ORDINARY_TIME_LIMIT, TRAVEL_TIME};

/// How long the gateway may work on a call before it answers without the result.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TimeLimit {
    /// The limit of a method that names none.
    Ordinary,
    /// The same limit for every call.
    Always(Duration),
    /// This limit when a call has one of these params and it is not `false`,
    /// otherwise the ordinary one.
    With(&'static [&'static str], Duration),
    /// This limit and as many seconds as the param says.
    Plus(&'static str, Duration),
}

impl TimeLimit {
    /// The limit for a call with these params.
    pub fn of(self, params: &Value) -> Duration {
        match self {
            Self::Ordinary => ORDINARY_TIME_LIMIT,
            Self::Always(limit) => limit,
            Self::With(names, limit) => {
                let asks = |name: &&str| {
                    !matches!(
                        params.get(name),
                        None | Some(Value::Null | Value::Bool(false))
                    )
                };
                if names.iter().any(asks) {
                    limit
                } else {
                    ORDINARY_TIME_LIMIT
                }
            }
            Self::Plus(name, limit) => {
                let more = params.get(name).and_then(Value::as_u64).unwrap_or(0);
                limit.saturating_add(Duration::from_secs(more))
            }
        }
    }

    /// How long a client waits for a call with these params.
    pub fn wait_for(self, params: &Value) -> Duration {
        self.of(params).saturating_add(TRAVEL_TIME)
    }
}
