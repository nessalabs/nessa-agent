use std::sync::Arc;

use async_trait::async_trait;
use url::Url;

use crate::application::team_owner::TeamConnectorOwner;
use crate::domain::{AttemptNonce, CallbackRefusal};

pub const MAX_CALLBACK_QUERY_BYTES: usize = 8192;
const MAX_DEPLOYMENT_BYTES: usize = 256;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ConsentState {
    pub deployment: String,
    pub nonce: AttemptNonce,
}

impl ConsentState {
    pub fn parse(text: &str) -> Option<Self> {
        let (deployment, nonce) = text.rsplit_once('.')?;
        let deployment_ok = !deployment.is_empty()
            && deployment.len() <= MAX_DEPLOYMENT_BYTES
            && !deployment.chars().any(char::is_control);
        deployment_ok.then_some(())?;
        Some(Self {
            deployment: deployment.to_owned(),
            nonce: AttemptNonce::parse(nonce)?,
        })
    }

    pub fn text(&self) -> String {
        format!("{}.{}", self.deployment, self.nonce.text())
    }
}

#[derive(Clone, Eq, PartialEq)]
pub struct ConsentCallbackQuery {
    pub state: ConsentState,
    pub code: Option<String>,
    pub error: Option<String>,
    pub binder: Option<String>,
}

impl std::fmt::Debug for ConsentCallbackQuery {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("ConsentCallbackQuery")
            .field("state", &self.state)
            .field("error", &self.error)
            .finish_non_exhaustive()
    }
}

impl ConsentCallbackQuery {
    pub fn from_query(raw: &str) -> Option<Self> {
        if raw.len() > MAX_CALLBACK_QUERY_BYTES {
            return None;
        }
        let (mut state, mut code, mut error) = (None, None, None);
        for (name, value) in url::form_urlencoded::parse(raw.as_bytes()) {
            let slot = match name.as_ref() {
                "state" => &mut state,
                "code" => &mut code,
                "error" => &mut error,
                _ => continue,
            };
            if slot.replace(value.into_owned()).is_some() {
                return None;
            }
        }
        if code.is_some() == error.is_some() {
            return None;
        }
        Some(Self {
            state: ConsentState::parse(&state?)?,
            code,
            error,
            binder: None,
        })
    }
}

#[async_trait]
pub trait ConsentLeader: Send + Sync {
    async fn deliver(
        &self,
        nonce: AttemptNonce,
        binder: Option<String>,
        code: Option<String>,
        error: Option<String>,
    ) -> Result<Url, CallbackRefusal>;
}

#[async_trait]
impl ConsentLeader for TeamConnectorOwner {
    async fn deliver(
        &self,
        nonce: AttemptNonce,
        binder: Option<String>,
        code: Option<String>,
        error: Option<String>,
    ) -> Result<Url, CallbackRefusal> {
        TeamConnectorOwner::deliver(self, nonce, binder.as_deref(), code, error).await
    }
}

pub trait ConsentLeaders: Send + Sync {
    fn leader(&self, deployment: &str) -> Result<Arc<dyn ConsentLeader>, CallbackRefusal>;
}

#[async_trait]
pub trait ConsentCallbackHost: Send + Sync {
    fn redirect_uri(&self) -> Url;

    async fn deliver(&self, query: ConsentCallbackQuery) -> Result<Url, CallbackRefusal>;
}

pub struct RoutedCallbackHost {
    redirect: Url,
    leaders: Arc<dyn ConsentLeaders>,
}

impl RoutedCallbackHost {
    pub fn new(redirect: Url, leaders: Arc<dyn ConsentLeaders>) -> Self {
        Self { redirect, leaders }
    }
}

#[async_trait]
impl ConsentCallbackHost for RoutedCallbackHost {
    fn redirect_uri(&self) -> Url {
        self.redirect.clone()
    }

    async fn deliver(&self, query: ConsentCallbackQuery) -> Result<Url, CallbackRefusal> {
        let leader = self.leaders.leader(&query.state.deployment)?;
        leader
            .deliver(query.state.nonce, query.binder, query.code, query.error)
            .await
    }
}

pub struct OneDeployment {
    deployment: String,
    leader: Arc<dyn ConsentLeader>,
}

impl OneDeployment {
    pub fn new(deployment: impl Into<String>, leader: Arc<dyn ConsentLeader>) -> Self {
        Self {
            deployment: deployment.into(),
            leader,
        }
    }
}

impl ConsentLeaders for OneDeployment {
    fn leader(&self, deployment: &str) -> Result<Arc<dyn ConsentLeader>, CallbackRefusal> {
        if deployment == self.deployment {
            Ok(self.leader.clone())
        } else {
            Err(CallbackRefusal::UnknownDeployment)
        }
    }
}
