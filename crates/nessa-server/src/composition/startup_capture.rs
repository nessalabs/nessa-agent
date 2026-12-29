use super::agent::{agent_search_path, built_at_start, AgentsConfig};
use crate::agents::application::{settled, Capture, HostEnvironment};
use futures_util::future::{BoxFuture, FutureExt, Shared};
use nessa_sdk::search_path::LaunchSearchPath;
use nessa_types::agents::AgentId;
use std::collections::HashSet;
use std::ffi::OsString;
use std::sync::Arc;

pub(super) async fn capture_to_build_from(
    agents: &AgentsConfig,
    deferred: &HashSet<AgentId>,
    environment: &dyn HostEnvironment,
) -> Capture {
    capture_for(!built_at_start(agents, deferred).is_empty(), environment).await
}

pub(super) async fn capture_for(
    launches_before_serving: bool,
    environment: &dyn HostEnvironment,
) -> Capture {
    if launches_before_serving {
        settled(environment).await
    } else {
        environment.current()
    }
}

pub(super) struct StartupSearchPath(Shared<BoxFuture<'static, Option<OsString>>>);

impl StartupSearchPath {
    pub(super) fn of(
        environment: Arc<dyn HostEnvironment>,
        inherited: Option<OsString>,
    ) -> Arc<Self> {
        let found = async move { agent_search_path(&settled(&*environment).await, inherited) }
            .boxed()
            .shared();
        tokio::spawn(found.clone());
        Arc::new(Self(found))
    }
}

#[async_trait::async_trait]
impl LaunchSearchPath for StartupSearchPath {
    async fn search_path(&self) -> Option<OsString> {
        self.0.clone().await
    }
}

#[cfg(test)]
#[path = "../../tests/composition/startup_capture.rs"]
pub(super) mod tests;
