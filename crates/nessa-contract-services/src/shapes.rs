#![allow(clippy::enum_variant_names)]
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum ServiceErrorCode {
    #[serde(rename = "session_not_found")]
    SessionNotFound,
    #[serde(rename = "service_not_found")]
    ServiceNotFound,
    #[serde(rename = "service_port_taken")]
    ServicePortTaken,
    #[serde(rename = "service_is_stopping")]
    ServiceIsStopping,
    #[serde(rename = "service_runs_already")]
    ServiceRunsAlready,
    #[serde(rename = "service_still_runs")]
    ServiceStillRuns,
    #[serde(rename = "services_too_many")]
    ServicesTooMany,
    #[serde(rename = "service_cannot_run_here")]
    ServiceCannotRunHere,
    #[serde(rename = "session_works_elsewhere")]
    SessionWorksElsewhere,
    #[serde(rename = "services_not_looked_for")]
    ServicesNotLookedFor,
}
impl ServiceErrorCode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::SessionNotFound => "session_not_found",
            Self::ServiceNotFound => "service_not_found",
            Self::ServicePortTaken => "service_port_taken",
            Self::ServiceIsStopping => "service_is_stopping",
            Self::ServiceRunsAlready => "service_runs_already",
            Self::ServiceStillRuns => "service_still_runs",
            Self::ServicesTooMany => "services_too_many",
            Self::ServiceCannotRunHere => "service_cannot_run_here",
            Self::SessionWorksElsewhere => "session_works_elsewhere",
            Self::ServicesNotLookedFor => "services_not_looked_for",
        }
    }
}
impl nessa_product_values::ErrorCode for ServiceErrorCode {
    fn code(&self) -> &'static str {
        self.as_str()
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum ServiceState {
    #[serde(rename = "starting")]
    Starting,
    #[serde(rename = "running")]
    Running,
    #[serde(rename = "answering")]
    Answering,
    #[serde(rename = "stopping")]
    Stopping,
    #[serde(rename = "still_running")]
    StillRunning,
    #[serde(rename = "stopped")]
    Stopped,
    #[serde(rename = "ended")]
    Ended,
    #[serde(rename = "failed")]
    Failed,
}
impl ServiceState {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Starting => "starting",
            Self::Running => "running",
            Self::Answering => "answering",
            Self::Stopping => "stopping",
            Self::StillRunning => "still_running",
            Self::Stopped => "stopped",
            Self::Ended => "ended",
            Self::Failed => "failed",
        }
    }
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Service {
    pub service_id: String,
    pub name: String,
    pub command: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub port: Option<u64>,
    pub run: u64,
    pub state: ServiceState,
    pub left_over: bool,
    pub started_at_ms: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ServicesListParams {
    pub session_id: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ServicesListResult {
    pub items: Vec<Service>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ServicesStartParams {
    pub request_id: String,
    pub session_id: String,
    pub service_id: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ServicesStartResult {
    pub service: Service,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ServicesStopParams {
    pub request_id: String,
    pub session_id: String,
    pub service_id: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ServicesStopResult {
    pub service: Service,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ServicesRemoveParams {
    pub request_id: String,
    pub session_id: String,
    pub service_id: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ServicesGetLogParams {
    pub session_id: String,
    pub service_id: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ServicesGetLogResult {
    pub run: u64,
    pub text: String,
    pub cut: bool,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct FoundServer {
    pub port: u64,
    pub program: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub folder: Option<String>,
    pub on_localhost: bool,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ServicesListFoundParams {
    pub session_id: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ServicesListFoundResult {
    pub items: Vec<FoundServer>,
    pub has_more: bool,
}
