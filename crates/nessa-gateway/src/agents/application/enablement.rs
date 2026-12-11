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
    pub snapshot: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum EnablerRefusal {
    NotCatalogAgent,
    LaunchChanged,
    Invalid,
    Storage,
    Unpublished,
}

pub trait AgentEnabler: Send + Sync {
    fn state(&self, agent: AgentId) -> Result<EnablementState, EnablerRefusal>;
    fn set_enabled(&self, command: &EnablementCommand)
        -> Result<EnablementOutcome, EnablerRefusal>;
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum EnablementAttempt {
    First,
    Finished(EnablementOutcome),
    Reused,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EnablementAuditFailed;

pub trait EnablementAudit: Send + Sync {
    fn requested(
        &self,
        command: &EnablementCommand,
        before: &EnablementState,
    ) -> Result<EnablementAttempt, EnablementAuditFailed>;
    fn finished(
        &self,
        command: &EnablementCommand,
        outcome: &EnablementOutcome,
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
        let before = self.enabler.state(command.agent).map_err(refusal)?;
        match self.audit.requested(command, &before) {
            Err(EnablementAuditFailed) => return Err(EnablementRefusal::Audit),
            Ok(EnablementAttempt::Reused) => return Err(EnablementRefusal::RequestReused),
            Ok(EnablementAttempt::Finished(outcome)) => return Ok(outcome),
            Ok(EnablementAttempt::First) => {}
        }
        let outcome = self.enabler.set_enabled(command).map_err(refusal)?;
        self.audit
            .finished(command, &outcome)
            .map_err(|EnablementAuditFailed| EnablementRefusal::Audit)?;
        Ok(outcome)
    }
}

fn refusal(refused: EnablerRefusal) -> EnablementRefusal {
    match refused {
        EnablerRefusal::NotCatalogAgent => EnablementRefusal::NotCatalogAgent,
        EnablerRefusal::LaunchChanged => EnablementRefusal::LaunchChanged,
        EnablerRefusal::Invalid => EnablementRefusal::Unavailable,
        EnablerRefusal::Storage => EnablementRefusal::Storage,
        EnablerRefusal::Unpublished => EnablementRefusal::Audit,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Held {
        enabled: Mutex<Option<String>>,
        digest: String,
        calls: Mutex<usize>,
    }

    impl AgentEnabler for Held {
        fn state(&self, agent: AgentId) -> Result<EnablementState, EnablerRefusal> {
            if agent.name() != "quokka" {
                return Err(EnablerRefusal::NotCatalogAgent);
            }
            Ok(EnablementState {
                launch_digest: Some(self.digest.clone()),
                enabled_digest: self.enabled.lock().unwrap().clone(),
            })
        }

        fn set_enabled(
            &self,
            command: &EnablementCommand,
        ) -> Result<EnablementOutcome, EnablerRefusal> {
            if command.enabled && command.launch_digest.as_ref() != Some(&self.digest) {
                return Err(EnablerRefusal::LaunchChanged);
            }
            *self.calls.lock().unwrap() += 1;
            *self.enabled.lock().unwrap() = command.enabled.then(|| self.digest.clone());
            Ok(EnablementOutcome {
                agent: command.agent,
                enabled: command.enabled,
                launch_digest: self.digest.clone(),
                snapshot: *self.calls.lock().unwrap() as u64,
            })
        }
    }

    #[derive(Default)]
    struct Records {
        requested: Mutex<Vec<(EnablementCommand, EnablementState)>>,
        finished: Mutex<Vec<(EnablementCommand, EnablementOutcome)>>,
        failing: bool,
    }

    impl EnablementAudit for Records {
        fn requested(
            &self,
            command: &EnablementCommand,
            before: &EnablementState,
        ) -> Result<EnablementAttempt, EnablementAuditFailed> {
            if self.failing {
                return Err(EnablementAuditFailed);
            }
            let same = |other: &EnablementCommand| {
                other.request_id == command.request_id
                    && other.initiator.principal_id == command.initiator.principal_id
            };
            let requested = self.requested.lock().unwrap();
            if let Some((earlier, _)) = requested.iter().find(|(other, _)| same(other)) {
                if earlier != command {
                    return Ok(EnablementAttempt::Reused);
                }
                return Ok(self
                    .finished
                    .lock()
                    .unwrap()
                    .iter()
                    .find(|(other, _)| same(other))
                    .map_or(EnablementAttempt::Reused, |(_, outcome)| {
                        EnablementAttempt::Finished(outcome.clone())
                    }));
            }
            drop(requested);
            self.requested
                .lock()
                .unwrap()
                .push((command.clone(), before.clone()));
            Ok(EnablementAttempt::First)
        }

        fn finished(
            &self,
            command: &EnablementCommand,
            outcome: &EnablementOutcome,
        ) -> Result<(), EnablementAuditFailed> {
            self.finished
                .lock()
                .unwrap()
                .push((command.clone(), outcome.clone()));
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
        }
    }

    fn commands(failing: bool) -> (Arc<Held>, Arc<Records>, EnablementCommands) {
        let held = Arc::new(Held {
            enabled: Mutex::new(None),
            digest: "digest-a".into(),
            calls: Mutex::new(0),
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
        let requested = records.requested.lock().unwrap();
        assert_eq!(requested.len(), 1);
        assert_eq!(requested[0].1.enabled_digest, None);
        assert_eq!(records.finished.lock().unwrap().len(), 1);
        assert_eq!(*held.enabled.lock().unwrap(), Some("digest-a".into()));
    }

    #[test]
    fn spec_agent_037_a_retry_is_answered_as_the_first_attempt_was() {
        let (held, _, commands) = commands(false);
        commands.set(&command("quokka", true, "on")).unwrap();
        commands.set(&command("quokka", false, "off")).unwrap();
        let retried = commands.set(&command("quokka", true, "on")).unwrap();
        assert!(retried.enabled);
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
        records.requested.lock().unwrap().push((
            on.clone(),
            EnablementState {
                launch_digest: Some("digest-a".into()),
                enabled_digest: None,
            },
        ));
        commands.set(&command("quokka", false, "off")).unwrap();
        assert_eq!(commands.set(&on), Err(EnablementRefusal::RequestReused));
        assert_eq!(*held.enabled.lock().unwrap(), None);
        let mut moved = command("quokka", true, "moved");
        moved.launch_digest = Some("digest-b".into());
        assert_eq!(commands.set(&moved), Err(EnablementRefusal::LaunchChanged));
        assert_eq!(*held.enabled.lock().unwrap(), None);
    }

    #[test]
    fn spec_agent_037_only_a_catalog_agent_is_enabled_and_nothing_changes_unaudited() {
        let (held, records, commands) = commands(false);
        assert_eq!(
            commands.set(&command("codex", true, "on")),
            Err(EnablementRefusal::NotCatalogAgent)
        );
        assert!(records.requested.lock().unwrap().is_empty());
        let (held_too, _, failing) = self::commands(true);
        assert_eq!(
            failing.set(&command("quokka", true, "on")),
            Err(EnablementRefusal::Audit)
        );
        assert_eq!(*held_too.calls.lock().unwrap(), 0);
        assert_eq!(*held.calls.lock().unwrap(), 0);
    }
}
