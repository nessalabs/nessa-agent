use nessa_types::agents::AgentId;
use std::sync::{Arc, Mutex, PoisonError};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CommandInitiator {
    pub organization_id: String,
    pub principal_id: String,
    pub surface_id: String,
    pub caller_kind: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EnablementCommand {
    pub agent: AgentId,
    pub enabled: bool,
    pub launch_digest: Option<String>,
    pub request_id: String,
    pub initiator: CommandInitiator,
    pub gateway_epoch: String,
}

impl EnablementCommand {
    pub fn correlation(&self) -> String {
        serde_json::json!([self.initiator.principal_id, self.request_id]).to_string()
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EnablementState {
    pub launch_digest: Option<String>,
    pub enabled_digest: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EnablementOutcome {
    pub agent: AgentId,
    pub enabled: bool,
    pub launch_digest: String,
    pub previous_digest: Option<String>,
    pub snapshot: u64,
    pub gateway_epoch: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum EnablerRefusal {
    NotCatalogAgent,
    LaunchChanged,
    Invalid,
    Storage,
    Unaudited,
    Stale,
}

pub trait AgentEnabler: Send + Sync {
    fn state(&self, agent: AgentId) -> Option<EnablementState>;
    fn set_enabled(&self, command: &EnablementCommand)
        -> Result<EnablementOutcome, EnablerRefusal>;
}

pub const MAX_ATTEMPTS: u32 = 16;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum EnablementAttempt {
    Run(u32),
    Finished(EnablementOutcome),
    Reused,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EnablementAuditFailed;

pub trait EnablementAudit: Send + Sync {
    fn requested(
        &self,
        command: &EnablementCommand,
        before: Option<&EnablementState>,
    ) -> Result<EnablementAttempt, EnablementAuditFailed>;
    fn finished(
        &self,
        command: &EnablementCommand,
        attempt: u32,
        result: &Result<EnablementOutcome, EnablementRefusal>,
    ) -> Result<(), EnablementAuditFailed>;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EnablementRefusal {
    NotCatalogAgent,
    LaunchChanged,
    RequestReused,
    Storage,
    Audit,
    Unavailable,
}

impl EnablementRefusal {
    pub fn name(self) -> &'static str {
        match self {
            Self::NotCatalogAgent => "not_a_catalog_agent",
            Self::LaunchChanged => "launch_changed",
            Self::RequestReused => "request_reused",
            Self::Storage => "agent_runtime_storage_failed",
            Self::Audit => "agent_runtime_audit_failed",
            Self::Unavailable => "temporarily_unavailable",
        }
    }
}

pub struct EnablementCommands {
    enabler: Arc<dyn AgentEnabler>,
    audit: Arc<dyn EnablementAudit>,
    one_at_a_time: Mutex<()>,
}

impl EnablementCommands {
    pub fn new(enabler: Arc<dyn AgentEnabler>, audit: Arc<dyn EnablementAudit>) -> Self {
        Self {
            enabler,
            audit,
            one_at_a_time: Mutex::new(()),
        }
    }

    pub fn set(&self, command: &EnablementCommand) -> Result<EnablementOutcome, EnablementRefusal> {
        let _one = self
            .one_at_a_time
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        let before = self.enabler.state(command.agent);
        let attempt = match self.audit.requested(command, before.as_ref()) {
            Err(EnablementAuditFailed) => return Err(EnablementRefusal::Audit),
            Ok(EnablementAttempt::Reused) => return Err(EnablementRefusal::RequestReused),
            Ok(EnablementAttempt::Finished(outcome)) => return Ok(outcome),
            Ok(EnablementAttempt::Run(attempt)) => attempt,
        };
        let result = self.enabler.set_enabled(command).map_err(refusal);
        self.audit
            .finished(command, attempt, &result)
            .map_err(|EnablementAuditFailed| EnablementRefusal::Audit)?;
        result
    }
}

fn refusal(refused: EnablerRefusal) -> EnablementRefusal {
    match refused {
        EnablerRefusal::NotCatalogAgent => EnablementRefusal::NotCatalogAgent,
        EnablerRefusal::LaunchChanged => EnablementRefusal::LaunchChanged,
        EnablerRefusal::Storage => EnablementRefusal::Storage,
        EnablerRefusal::Unaudited => EnablementRefusal::Audit,
        EnablerRefusal::Invalid | EnablerRefusal::Stale => EnablementRefusal::Unavailable,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Held {
        enabled: Mutex<Option<String>>,
        digest: String,
        calls: Mutex<usize>,
        storage_fails: Mutex<bool>,
    }

    impl AgentEnabler for Held {
        fn state(&self, agent: AgentId) -> Option<EnablementState> {
            (agent.name() == "quokka").then(|| EnablementState {
                launch_digest: Some(self.digest.clone()),
                enabled_digest: self.enabled.lock().unwrap().clone(),
            })
        }

        fn set_enabled(
            &self,
            command: &EnablementCommand,
        ) -> Result<EnablementOutcome, EnablerRefusal> {
            if command.agent.name() != "quokka" {
                return Err(EnablerRefusal::NotCatalogAgent);
            }
            if command.enabled && command.launch_digest.as_ref() != Some(&self.digest) {
                return Err(EnablerRefusal::LaunchChanged);
            }
            if *self.storage_fails.lock().unwrap() {
                return Err(EnablerRefusal::Storage);
            }
            *self.calls.lock().unwrap() += 1;
            let previous = self.enabled.lock().unwrap().clone();
            *self.enabled.lock().unwrap() = command.enabled.then(|| self.digest.clone());
            Ok(EnablementOutcome {
                agent: command.agent,
                enabled: command.enabled,
                launch_digest: self.digest.clone(),
                previous_digest: previous,
                snapshot: *self.calls.lock().unwrap() as u64,
                gateway_epoch: command.gateway_epoch.clone(),
            })
        }
    }

    type Finished = (
        EnablementCommand,
        u32,
        Result<EnablementOutcome, EnablementRefusal>,
    );

    #[derive(Default)]
    struct Records {
        requested: Mutex<Vec<(EnablementCommand, u32)>>,
        finished: Mutex<Vec<Finished>>,
        failing: bool,
    }

    impl EnablementAudit for Records {
        fn requested(
            &self,
            command: &EnablementCommand,
            _before: Option<&EnablementState>,
        ) -> Result<EnablementAttempt, EnablementAuditFailed> {
            if self.failing {
                return Err(EnablementAuditFailed);
            }
            let key = command.correlation();
            let mut requested = self.requested.lock().unwrap();
            let last = requested
                .iter()
                .rfind(|(other, _)| other.correlation() == key)
                .cloned();
            let attempt = match last {
                None => 1,
                Some((earlier, _))
                    if (earlier.agent, earlier.enabled, &earlier.launch_digest)
                        != (command.agent, command.enabled, &command.launch_digest) =>
                {
                    return Ok(EnablementAttempt::Reused)
                }
                Some((_, attempt)) => {
                    let finished = self.finished.lock().unwrap();
                    match finished
                        .iter()
                        .find(|(other, number, _)| other.correlation() == key && *number == attempt)
                    {
                        None => return Ok(EnablementAttempt::Reused),
                        Some((_, _, Ok(outcome))) => {
                            return Ok(EnablementAttempt::Finished(outcome.clone()))
                        }
                        Some((_, _, Err(_))) => attempt + 1,
                    }
                }
            };
            requested.push((command.clone(), attempt));
            Ok(EnablementAttempt::Run(attempt))
        }

        fn finished(
            &self,
            command: &EnablementCommand,
            attempt: u32,
            result: &Result<EnablementOutcome, EnablementRefusal>,
        ) -> Result<(), EnablementAuditFailed> {
            self.finished
                .lock()
                .unwrap()
                .push((command.clone(), attempt, result.clone()));
            Ok(())
        }
    }

    fn command(agent: &str, enabled: bool, request_id: &str) -> EnablementCommand {
        EnablementCommand {
            agent: AgentId::parse(agent).unwrap(),
            enabled,
            launch_digest: enabled.then(|| "digest-a".to_owned()),
            request_id: request_id.into(),
            initiator: CommandInitiator {
                organization_id: "org".into(),
                principal_id: "admin".into(),
                surface_id: "window".into(),
                caller_kind: "person".into(),
            },
            gateway_epoch: "epoch-1".into(),
        }
    }

    fn commands(failing: bool) -> (Arc<Held>, Arc<Records>, EnablementCommands) {
        let held = Arc::new(Held {
            enabled: Mutex::new(None),
            digest: "digest-a".into(),
            calls: Mutex::new(0),
            storage_fails: Mutex::new(false),
        });
        let records = Arc::new(Records {
            failing,
            ..Records::default()
        });
        let commands = EnablementCommands::new(held.clone(), records.clone());
        (held, records, commands)
    }

    #[test]
    fn spec_agent_037_an_enablement_is_audited_before_it_is_answered() {
        let (held, records, commands) = commands(false);
        let outcome = commands.set(&command("quokka", true, "on")).unwrap();
        assert!(outcome.enabled);
        assert_eq!(outcome.launch_digest, "digest-a");
        assert_eq!(outcome.previous_digest, None);
        assert_eq!(records.requested.lock().unwrap().len(), 1);
        assert_eq!(records.finished.lock().unwrap().len(), 1);
        assert_eq!(*held.enabled.lock().unwrap(), Some("digest-a".into()));
    }

    #[test]
    fn spec_agent_037_a_retry_is_answered_as_the_first_attempt_was() {
        let (held, _, commands) = commands(false);
        let first = commands.set(&command("quokka", true, "on")).unwrap();
        commands.set(&command("quokka", false, "off")).unwrap();
        let mut after_restart = command("quokka", true, "on");
        after_restart.gateway_epoch = "epoch-2".into();
        let retried = commands.set(&after_restart).unwrap();
        assert_eq!(retried, first);
        assert_eq!(retried.gateway_epoch, "epoch-1");
        assert_eq!(*held.calls.lock().unwrap(), 2);
        assert_eq!(*held.enabled.lock().unwrap(), None);
        assert_eq!(
            commands.set(&command("quokka", false, "on")),
            Err(EnablementRefusal::RequestReused)
        );
    }

    #[test]
    fn spec_agent_037_an_unfinished_request_is_not_run_again() {
        let (held, records, commands) = commands(false);
        let on = command("quokka", true, "on");
        records.requested.lock().unwrap().push((on.clone(), 1));
        commands.set(&command("quokka", false, "off")).unwrap();
        assert_eq!(commands.set(&on), Err(EnablementRefusal::RequestReused));
        assert_eq!(*held.enabled.lock().unwrap(), None);
    }

    #[test]
    fn spec_agent_037_a_refusal_is_recorded_and_the_request_may_be_sent_again() {
        let (held, records, commands) = commands(false);
        let mut moved = command("quokka", true, "moved");
        moved.launch_digest = Some("digest-b".into());
        assert_eq!(commands.set(&moved), Err(EnablementRefusal::LaunchChanged));
        *held.storage_fails.lock().unwrap() = true;
        let on = command("quokka", true, "on");
        assert_eq!(commands.set(&on), Err(EnablementRefusal::Storage));
        *held.storage_fails.lock().unwrap() = false;
        assert!(commands.set(&on).unwrap().enabled);
        let finished = records.finished.lock().unwrap();
        let attempts: Vec<_> = finished
            .iter()
            .map(|(command, attempt, result)| {
                (
                    command.request_id.as_str(),
                    *attempt,
                    result.as_ref().err().copied(),
                )
            })
            .collect();
        assert_eq!(
            attempts,
            [
                ("moved", 1, Some(EnablementRefusal::LaunchChanged)),
                ("on", 1, Some(EnablementRefusal::Storage)),
                ("on", 2, None),
            ]
        );
    }

    #[test]
    fn spec_agent_037_only_a_catalog_agent_is_enabled_and_nothing_changes_unaudited() {
        let (held, records, commands) = commands(false);
        assert_eq!(
            commands.set(&command("codex", true, "on")),
            Err(EnablementRefusal::NotCatalogAgent)
        );
        assert_eq!(records.finished.lock().unwrap().len(), 1);
        let (held_too, _, failing) = self::commands(true);
        assert_eq!(
            failing.set(&command("quokka", true, "on")),
            Err(EnablementRefusal::Audit)
        );
        assert_eq!(*held_too.calls.lock().unwrap(), 0);
        assert_eq!(*held.calls.lock().unwrap(), 0);
    }
}
