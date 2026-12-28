use async_trait::async_trait;
use futures_util::future::BoxFuture;
use nessa_auth_ports::application::session::AuthenticatedSession;
use nessa_gateway_frame_core::Happened;
use serde_json::Value;

use crate::caller::AdmittedAs;
use crate::end::End;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NotAdmitted {
    pub code: &'static str,
}

#[derive(Clone, Debug)]
pub struct Allowed {
    pub session: AuthenticatedSession,
    pub admitted_as: AdmittedAs,
}

#[async_trait]
pub trait Gate: Send + Sync {
    async fn admit(
        &self,
        connected: &AuthenticatedSession,
        method: &'static str,
        frame: &str,
        params: &Value,
    ) -> Result<Allowed, NotAdmitted>;
}

#[derive(Clone, Debug, PartialEq)]
pub struct Refusal {
    pub code: &'static str,
    pub happened: Happened,
    pub details: Option<Value>,
}

pub trait Wire: Send + Sync {
    type Message: Send;

    fn answer(&self, frame: &str, answer: &Value) -> Option<Self::Message>;

    fn refusal(&self, frame: &str, refusal: Refusal) -> Self::Message;
}

pub trait Ends: Send + Sync {
    fn ended(&self, end: &End);

    fn ended_late(&self, end: &End);

    fn carry(&self, work: BoxFuture<'static, ()>) -> BoxFuture<'static, ()> {
        work
    }
}
