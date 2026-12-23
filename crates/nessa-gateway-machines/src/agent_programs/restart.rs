use std::sync::Arc;
use std::time::Duration;

use nessa_gateway_frame::{Caller, Refused};
use nessa_product_values::SharedRefusal;
use nessa_protocol::product::generated::AgentStartedSource;
use nessa_protocol::product::methods::AgentsApplyLaunchSourcesError as Error;
use nessa_telemetry::Run;
use nessa_types::agents::AgentId;

use super::AgentProgramsArea;
use crate::agents::application::{LaunchSourceRestart, LaunchSourceRestartPhase, StartedSource};
use crate::agents::infrastructure::LaunchSourcePreferences;

pub type RestartEnded = Box<dyn Fn(LaunchSourceRestartPhase) + Send + Sync>;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RestartHold {
    Held,
    AlreadyHeld,
    Refused,
}

pub trait GatewayRestart: Send + Sync {
    fn holds(&self, command: &str) -> bool;
    fn hold(&self, command: &str, ended: RestartEnded) -> RestartHold;
    fn begin(&self);
}

const ANSWER_GRACE: Duration = Duration::from_millis(250);

impl AgentProgramsArea {
    pub(super) async fn apply_launch_sources(
        &self,
        caller: &Caller,
        request_id: String,
    ) -> Result<bool, Refused<Error>> {
        let sources = self.parts.shown.launch_sources.clone();
        let sources = sources.ok_or(Refused::Because(Error::ConversationsNotConfigured))?;
        let by = self.initiator(caller);
        let command = serde_json::json!(["launch_sources", by.principal_id, request_id]);
        let command = command.to_string();
        let _one_at_a_time = self.applying.lock().await;
        if let Some(restart) = &self.parts.restart {
            if restart.holds(&command) {
                return Ok(true);
            }
        }
        let started = self.parts.shown.composed()?.agents;
        let started = started.iter().filter_map(|row| {
            let source = match row.launch_source {
                AgentStartedSource::Default => StartedSource::Default,
                AgentStartedSource::Mock => StartedSource::Mock,
                AgentStartedSource::MockMissing => StartedSource::MockMissing,
            };
            Some((AgentId::parse(&row.agent)?, source))
        });
        let owed = sources.selection().owed(started);
        if owed.is_empty() {
            return Ok(false);
        }
        let restart = self.parts.restart.clone();
        let restart = restart.ok_or(Refused::Because(Error::GatewayCannotRestart))?;
        let record = Record {
            sources,
            restart: Arc::new(LaunchSourceRestart {
                request_id,
                organization_id: by.organization_id,
                principal_id: by.principal_id,
                surface_id: by.surface_id,
                caller_kind: by.caller_kind,
                owed,
            }),
        };
        if !record.written(LaunchSourceRestartPhase::Requested).await {
            return Err(Refused::Because(Error::AgentRuntimeAuditFailed));
        }
        match restart.hold(&command, record.clone().when_it_ends()) {
            RestartHold::Held => {}
            RestartHold::AlreadyHeld => return Ok(true),
            RestartHold::Refused => {
                if !record.written(LaunchSourceRestartPhase::Cancelled).await {
                    tracing::error!("the refused launch sources restart was not audited");
                }
                return Err(Refused::Shared(SharedRefusal::Unavailable));
            }
        }
        tokio::spawn(async move {
            nessa_timer::clock::sleep(ANSWER_GRACE).await;
            restart.begin();
        });
        Ok(true)
    }
}

#[derive(Clone)]
struct Record {
    sources: Arc<LaunchSourcePreferences>,
    restart: Arc<LaunchSourceRestart>,
}

impl Record {
    async fn written(&self, phase: LaunchSourceRestartPhase) -> bool {
        let Self { sources, restart } = self.clone();
        let written = nessa_telemetry::blocking(move || sources.record_restart(&restart, phase));
        matches!(written.await, Ok(Ok(())))
    }

    fn when_it_ends(self) -> RestartEnded {
        let run = Run::here();
        Box::new(move |phase| {
            run.within(|| {
                if self.sources.record_restart(&self.restart, phase).is_err() {
                    tracing::error!(
                        phase = phase.name(),
                        "the launch sources restart outcome was not audited"
                    );
                }
            });
        })
    }
}
