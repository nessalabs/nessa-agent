#![allow(clippy::enum_variant_names)]
use nessa_product_values::{ErrorCode, Method, ProductLane, TimeLimit};

use crate::shapes;

pub mod names {
    pub const SERVICES_LIST: &str = "services.list";
    pub const SERVICES_START: &str = "services.start";
    pub const SERVICES_STOP: &str = "services.stop";
    pub const SERVICES_REMOVE: &str = "services.remove";
    pub const SERVICES_GET_LOG: &str = "services.getLog";
    pub const SERVICES_LIST_FOUND: &str = "services.listFound";
    pub const ALL: &[&str] = &[
        SERVICES_LIST,
        SERVICES_START,
        SERVICES_STOP,
        SERVICES_REMOVE,
        SERVICES_GET_LOG,
        SERVICES_LIST_FOUND,
    ];
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ServicesListError {
    SessionNotFound,
}
impl ErrorCode for ServicesListError {
    fn code(&self) -> &'static str {
        match *self {
            Self::SessionNotFound => "session_not_found",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ServicesStartError {
    SessionNotFound,
    ServiceNotFound,
    ServicePortTaken,
    ServiceIsStopping,
    ServiceRunsAlready,
    ServicesTooMany,
    ServiceCannotRunHere,
}
impl ErrorCode for ServicesStartError {
    fn code(&self) -> &'static str {
        match *self {
            Self::SessionNotFound => "session_not_found",
            Self::ServiceNotFound => "service_not_found",
            Self::ServicePortTaken => "service_port_taken",
            Self::ServiceIsStopping => "service_is_stopping",
            Self::ServiceRunsAlready => "service_runs_already",
            Self::ServicesTooMany => "services_too_many",
            Self::ServiceCannotRunHere => "service_cannot_run_here",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ServicesStopError {
    SessionNotFound,
    ServiceNotFound,
    ServiceStillRuns,
}
impl ErrorCode for ServicesStopError {
    fn code(&self) -> &'static str {
        match *self {
            Self::SessionNotFound => "session_not_found",
            Self::ServiceNotFound => "service_not_found",
            Self::ServiceStillRuns => "service_still_runs",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ServicesRemoveError {
    SessionNotFound,
    ServiceNotFound,
    ServiceStillRuns,
}
impl ErrorCode for ServicesRemoveError {
    fn code(&self) -> &'static str {
        match *self {
            Self::SessionNotFound => "session_not_found",
            Self::ServiceNotFound => "service_not_found",
            Self::ServiceStillRuns => "service_still_runs",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ServicesGetLogError {
    SessionNotFound,
    ServiceNotFound,
}
impl ErrorCode for ServicesGetLogError {
    fn code(&self) -> &'static str {
        match *self {
            Self::SessionNotFound => "session_not_found",
            Self::ServiceNotFound => "service_not_found",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ServicesListFoundError {
    SessionNotFound,
    SessionWorksElsewhere,
    ServicesNotLookedFor,
}
impl ErrorCode for ServicesListFoundError {
    fn code(&self) -> &'static str {
        match *self {
            Self::SessionNotFound => "session_not_found",
            Self::SessionWorksElsewhere => "session_works_elsewhere",
            Self::ServicesNotLookedFor => "services_not_looked_for",
        }
    }
}
pub struct ServicesList;
impl Method for ServicesList {
    const NAME: &'static str = names::SERVICES_LIST;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("terminals.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::ServicesListParams;
    type Answer = shapes::ServicesListResult;
    type Error = ServicesListError;
}
pub struct ServicesStart;
impl Method for ServicesStart {
    const NAME: &'static str = names::SERVICES_START;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("terminals.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::ServicesStartParams;
    type Answer = shapes::ServicesStartResult;
    type Error = ServicesStartError;
}
pub struct ServicesStop;
impl Method for ServicesStop {
    const NAME: &'static str = names::SERVICES_STOP;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("terminals.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::ServicesStopParams;
    type Answer = shapes::ServicesStopResult;
    type Error = ServicesStopError;
}
pub struct ServicesRemove;
impl Method for ServicesRemove {
    const NAME: &'static str = names::SERVICES_REMOVE;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("terminals.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::ServicesRemoveParams;
    type Answer = nessa_product_values::shapes::EmptyResult;
    type Error = ServicesRemoveError;
}
pub struct ServicesGetLog;
impl Method for ServicesGetLog {
    const NAME: &'static str = names::SERVICES_GET_LOG;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("terminals.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::ServicesGetLogParams;
    type Answer = shapes::ServicesGetLogResult;
    type Error = ServicesGetLogError;
}
pub struct ServicesListFound;
impl Method for ServicesListFound {
    const NAME: &'static str = names::SERVICES_LIST_FOUND;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("terminals.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::ServicesListFoundParams;
    type Answer = shapes::ServicesListFoundResult;
    type Error = ServicesListFoundError;
}
