use crate::agent_warm_up::domain::{RuntimeFingerprint, WarmUpCause, WarmUpState};
use nessa_agent_engine::handles::{CloseError, StartFault};
use nessa_agent_ports::agent_execution::permissions::ActionContext;
use std::{
    error::Error,
    fmt::{self, Display, Formatter},
    future::Future,
    pin::Pin,
};

pub type WarmUpFuture<'a, T> = Pin<Box<dyn Future<Output = Result<T, WarmUpError>> + Send + 'a>>;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum WarmUpError {
    Records(String),
    Audit(String),
    Provider(ProviderFailure),
}
impl Display for WarmUpError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::Records(detail) => write!(formatter, "warm-up records: {detail}"),
            Self::Audit(detail) => write!(formatter, "warm-up audit: {detail}"),
            Self::Provider(failure) => write!(formatter, "warm-up provider: {failure}"),
        }
    }
}
impl Error for WarmUpError {}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum WarmUpFault {
    Start(StartFault),
    Close(CloseError),
    Initiator(String),
    Unfinished,
}
impl Display for WarmUpFault {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::Start(why) => why.fmt(formatter),
            Self::Close(why) => why.fmt(formatter),
            Self::Initiator(why) => write!(formatter, "the initiator is not valid: {why}"),
            Self::Unfinished => formatter.write_str("the warm-up did not finish"),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProviderFailure {
    pub cause: WarmUpFault,
    pub also: Vec<String>,
    pub cleanup_unconfirmed: bool,
}
impl Display for ProviderFailure {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}", self.cause)?;
        for sentence in &self.also {
            write!(formatter, "; then {sentence}")?;
        }
        if self.cleanup_unconfirmed {
            formatter.write_str(" (cleanup unconfirmed)")?;
        }
        Ok(())
    }
}

pub trait WarmUpRecords: Send + Sync {
    fn completed(&self, runtime: &RuntimeFingerprint) -> WarmUpFuture<'_, bool>;
    fn record_completed(
        &self,
        runtime: RuntimeFingerprint,
        observed_at_ms: u64,
    ) -> WarmUpFuture<'_, ()>;
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WarmUpAuditRecord {
    pub runtime: RuntimeFingerprint,
    pub before: WarmUpState,
    pub after: WarmUpState,
    pub cause: WarmUpCause,
    pub initiator: ActionContext,
    pub session_id: Option<String>,
    pub failure: Option<ProviderFailure>,
    pub correlation_id: String,
    pub requested_at_ms: u64,
    pub observed_at_ms: u64,
}

pub trait WarmUpAudit: Send + Sync {
    fn record(&self, record: WarmUpAuditRecord) -> WarmUpFuture<'_, ()>;
}
