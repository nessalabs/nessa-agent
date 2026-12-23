//! What the box service asks of the world outside it. Its machines are asked
//! of `workspace_sdk::ports::IMachines` directly.
use crate::workspaces::{
    application::{BoxCloud, Settings},
    domain::{Cloud, CloudBoxError, CloudBoxId, CloudBoxRecord, CloudBoxState, CloudBoxUrl},
};
use async_trait::async_trait;
use std::{future::Future, pin::Pin, sync::Arc};
use workspace_sdk::ports::IConnection;
use zeroize::Zeroizing;

pub type BoxFuture<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;

#[derive(Debug)]
pub struct SetUp {
    pub url: CloudBoxUrl,
    pub credential: Zeroizing<String>,
}

#[async_trait]
pub trait BoxSetup: Send + Sync {
    async fn check(&self) -> Result<(), CloudBoxError>;
    async fn install(&self, machine: &dyn IConnection) -> Result<(), CloudBoxError>;
    async fn enroll(&self, machine: &dyn IConnection) -> Result<SetUp, CloudBoxError>;
    async fn start(&self, machine: &dyn IConnection) -> Result<CloudBoxUrl, CloudBoxError>;
    async fn drain(&self, machine: &dyn IConnection) -> Result<bool, CloudBoxError>;
    async fn reopen(&self, machine: &dyn IConnection) -> Result<(), CloudBoxError>;
    fn port(&self) -> Option<u16>;
}

/// Whether a client can open a gateway's product socket (`/session`) at a
/// box address now: the check an address must pass before a box is said to
/// answer there. A route that answers HTTP but drops the WebSocket upgrade
/// does not pass.
pub trait GatewayProbe: Send + Sync {
    fn opens<'a>(&'a self, url: &'a CloudBoxUrl) -> BoxFuture<'a, bool>;
}

pub trait CloudBoxStore: Send + Sync {
    fn list(&self) -> Result<Vec<CloudBoxRecord>, CloudBoxError>;
    fn read(&self, box_id: &CloudBoxId) -> Result<Option<CloudBoxRecord>, CloudBoxError>;
    fn save(&self, record: &CloudBoxRecord) -> Result<(), CloudBoxError>;
}

pub trait BoxHomes: Send + Sync {
    fn is_home<'a>(&'a self, box_id: &'a CloudBoxId) -> BoxFuture<'a, Result<bool, CloudBoxError>>;
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CloudBoxAuditEvent {
    pub box_id: Option<CloudBoxId>,
    pub cloud: Cloud,
    pub key: Option<String>,
    pub machine: Option<String>,
    pub before: Option<CloudBoxState>,
    pub after: Option<CloudBoxState>,
    pub action: &'static str,
    pub cause: String,
    pub failure: Option<&'static str>,
    pub initiator: String,
}

/// Durable audit sink for every cloud box transition, including refusal and
/// cleanup paths. Audit delivery failures are observable (`Err`).
pub trait CloudBoxAudit: Send + Sync {
    fn record(&self, event: &CloudBoxAuditEvent) -> Result<(), CloudBoxError>;
}

pub struct CloudBoxBackend {
    pub cloud: Cloud,
    pub settings: Arc<dyn Settings>,
    pub machines: Arc<dyn BoxCloud>,
}
