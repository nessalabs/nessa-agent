use crate::workspaces::{
    application::{BoxCloud, Settings},
    domain::{
        Cloud, CloudBoxError, CloudBoxId, CloudBoxRecord, CloudBoxState, CloudBoxUrl, MadeFor,
    },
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
    async fn install(
        &self,
        machine: &dyn IConnection,
        made_for: MadeFor,
    ) -> Result<(), CloudBoxError>;
    async fn enroll(&self, machine: &dyn IConnection) -> Result<SetUp, CloudBoxError>;
    async fn start(&self, machine: &dyn IConnection) -> Result<CloudBoxUrl, CloudBoxError>;
    async fn drain(&self, machine: &dyn IConnection) -> Result<bool, CloudBoxError>;
    async fn reopen(&self, machine: &dyn IConnection) -> Result<(), CloudBoxError>;
    fn port(&self) -> Option<u16>;
}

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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CloudBoxAction {
    CreateRequested,
    MachineSaved,
    MachineNotAnswered,
    SetupFailed,
    SetUp,
    EnrolledAgain,
    Starting,
    NotReached,
    NotRead,
    NotReady,
    WakeRequested,
    WakeFailed,
    Woken,
    Refused,
    RefusedSeen,
    StopRefusedRequested,
    StopRefusedTaken,
    StopRefusedFailed,
    SleepRequested,
    Stopping,
    SleepCompleted,
    SleepRefused,
    SleepNotTaken,
    SleepUnsettled,
    FoundRunning,
    FoundAtRest,
    RemoveRequested,
    MachineDeleted,
    RemovalPending,
    RemovalLostItsLabel,
    Removed,
    RemoveFailed,
    RemoveRefused,
    RemoveNotSaved,
    TakenOffTheList,
    SweepRequested,
    Swept,
    SweepFoundNothing,
    SweepPending,
    SweepLostItsLabel,
    SweepFailed,
    Renamed,
    AccountRecognised,
    NotSaved,
}

impl CloudBoxAction {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::CreateRequested => "create_requested",
            Self::MachineSaved => "machine_saved",
            Self::MachineNotAnswered => "machine_not_answered",
            Self::SetupFailed => "setup_failed",
            Self::SetUp => "set_up",
            Self::EnrolledAgain => "enrolled_again",
            Self::Starting => "starting",
            Self::NotReached => "not_reached",
            Self::NotRead => "not_read",
            Self::NotReady => "not_ready",
            Self::WakeRequested => "wake_requested",
            Self::WakeFailed => "wake_failed",
            Self::Woken => "woken",
            Self::Refused => "refused",
            Self::RefusedSeen => "refused_seen",
            Self::StopRefusedRequested => "stop_refused_requested",
            Self::StopRefusedTaken => "stop_refused_taken",
            Self::StopRefusedFailed => "stop_refused_failed",
            Self::SleepRequested => "sleep_requested",
            Self::Stopping => "stopping",
            Self::SleepCompleted => "sleep_completed",
            Self::SleepRefused => "sleep_refused",
            Self::SleepNotTaken => "sleep_not_taken",
            Self::SleepUnsettled => "sleep_unsettled",
            Self::FoundRunning => "found_running",
            Self::FoundAtRest => "found_at_rest",
            Self::RemoveRequested => "remove_requested",
            Self::MachineDeleted => "machine_deleted",
            Self::RemovalPending => "removal_pending",
            Self::RemovalLostItsLabel => "removal_lost_its_label",
            Self::Removed => "removed",
            Self::RemoveFailed => "remove_failed",
            Self::RemoveRefused => "remove_refused",
            Self::RemoveNotSaved => "remove_not_saved",
            Self::TakenOffTheList => "taken_off_the_list",
            Self::SweepRequested => "sweep_requested",
            Self::Swept => "swept",
            Self::SweepFoundNothing => "sweep_found_nothing",
            Self::SweepPending => "sweep_pending",
            Self::SweepLostItsLabel => "sweep_lost_its_label",
            Self::SweepFailed => "sweep_failed",
            Self::Renamed => "renamed",
            Self::AccountRecognised => "account_recognised",
            Self::NotSaved => "not_saved",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CloudBoxAuditEvent {
    pub box_id: Option<CloudBoxId>,
    pub cloud: Cloud,
    pub key: Option<String>,
    pub machine: Option<String>,
    pub before: Option<CloudBoxState>,
    pub after: Option<CloudBoxState>,
    pub action: CloudBoxAction,
    pub cause: String,
    pub failure: Option<&'static str>,
    pub initiator: String,
}

pub trait CloudBoxAudit: Send + Sync {
    fn record(&self, event: &CloudBoxAuditEvent) -> Result<(), CloudBoxError>;
}

pub struct CloudBoxBackend {
    pub cloud: Cloud,
    pub settings: Arc<dyn Settings>,
    pub machines: Arc<dyn BoxCloud>,
}
