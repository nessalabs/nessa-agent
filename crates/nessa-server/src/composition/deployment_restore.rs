use crate::core::RunError;
use async_trait::async_trait;
use nessa_deployment::application::{
    AuditEvent, AuditSink, DeploymentAdministration, Initiator, LeaseGrant, RestoreSource,
    DEPLOYMENT_RESTORED,
};
use nessa_deployment::DeploymentId;
use nessa_sandbox::application::{InstanceState, SandboxProvider};
use nessa_sandbox::InstanceKey;
use std::{io::Write, time::Duration};

const AUDIT_WAIT: Duration = Duration::from_secs(30);

fn refused(error: &dyn std::fmt::Display) -> RunError {
    RunError::Agent(format!("nessa deployment: {error}"))
}

#[async_trait]
pub(crate) trait RestoredSessions: Send + Sync {
    async fn end_all(&self) -> Result<usize, String>;
}

#[derive(Clone, Copy)]
pub(crate) struct DestroyTiming {
    pub poll: Duration,
    pub rounds: u32,
}

impl Default for DestroyTiming {
    fn default() -> Self {
        Self {
            poll: Duration::from_secs(2),
            rounds: 150,
        }
    }
}

pub(crate) struct Restore<'a> {
    pub deployment: &'a DeploymentId,
    pub confirm: &'a str,
    pub grant: &'a LeaseGrant,
    pub source: RestoreSource,
    pub sandboxes: Option<&'a dyn SandboxProvider>,
    pub administration: &'a dyn DeploymentAdministration,
    pub sessions: &'a dyn RestoredSessions,
    pub audit: &'a dyn AuditSink,
    pub initiator: Option<Initiator>,
    pub timing: DestroyTiming,
}

async fn standing(
    provider: &dyn SandboxProvider,
    deployment: &DeploymentId,
) -> Result<Vec<InstanceKey>, String> {
    Ok(provider
        .list_deployment(deployment)
        .await
        .map_err(|error| format!("its sandboxes could not be listed: {error:?}"))?
        .into_iter()
        .filter(|listed| listed.state != InstanceState::Gone)
        .map(|listed| listed.key)
        .collect())
}

pub(crate) async fn destroy_all(
    provider: &dyn SandboxProvider,
    deployment: &DeploymentId,
    timing: DestroyTiming,
) -> Result<usize, String> {
    let mut destroyed = std::collections::BTreeSet::new();
    for round in 0..=timing.rounds {
        for key in standing(provider, deployment).await? {
            destroyed.insert(key.name());
            let _ = provider.destroy(&key).await;
        }
        if standing(provider, deployment).await?.is_empty() {
            return Ok(destroyed.len());
        }
        if round == timing.rounds {
            break;
        }
        nessa_timer::clock::sleep(timing.poll).await;
    }
    let left: Vec<String> = standing(provider, deployment)
        .await?
        .iter()
        .map(InstanceKey::name)
        .collect();
    Err(format!(
        "these sandboxes are not gone yet: {}",
        left.join(", ")
    ))
}

pub(crate) fn admitted(
    deployment: &DeploymentId,
    confirm: &str,
    initiator: Option<Initiator>,
) -> Result<Initiator, RunError> {
    if confirm != deployment.as_str() {
        return Err(refused(
            &"--confirm names another deployment; nothing was changed",
        ));
    }
    initiator.ok_or_else(|| {
        refused(&"this operating system account has no login name to record as the one who restored the deployment")
    })
}

pub(crate) async fn run(restore: Restore<'_>, out: &mut dyn Write) -> Result<(), RunError> {
    let initiator = admitted(restore.deployment, restore.confirm, restore.initiator)?;
    restore
        .administration
        .restorable(restore.grant, &restore.source)
        .await
        .map_err(|error| refused(&format!("{error}; nothing was changed")))?;
    let destroyed = match restore.sandboxes {
        Some(provider) => destroy_all(provider, restore.deployment, restore.timing)
            .await
            .map_err(|error| {
                refused(&format!(
                    "{error}; nothing was restored, and the sandboxes not named here were destroyed"
                ))
            })?,
        None => 0,
    };
    let term = restore
        .administration
        .adopt_restore(restore.grant, &restore.source)
        .await
        .map_err(|error| {
            refused(&format!(
                "{error}; nothing was restored ({destroyed} sandboxes were destroyed first)"
            ))
        })?;
    let event = AuditEvent::new(DEPLOYMENT_RESTORED, initiator)
        .with("deployment", restore.deployment.as_str())
        .with("cause", "nessa deployment adopt-restore")
        .with("epoch", term.epoch.get().to_string())
        .with("store", term.store.to_string())
        .with("store_before", restore.grant.store.to_string())
        .with("sandboxes_destroyed", destroyed.to_string());
    let audited = match tokio::time::timeout(AUDIT_WAIT, restore.audit.record(&event)).await {
        Ok(Ok(())) => Ok(()),
        Ok(Err(error)) => Err(error.to_string()),
        Err(_) => Err("the audit store did not answer in time".to_owned()),
    };
    let ended = restore.sessions.end_all().await;
    let restored = format!("the deployment WAS restored (epoch {})", term.epoch.get());
    let ended = match (ended, audited) {
        (Ok(ended), Ok(())) => ended,
        (Ok(ended), Err(audit)) => {
            return Err(refused(&format!(
                "{restored} and {ended} browser sessions were ended, but its audit record was not written: {audit}"
            )))
        }
        (Err(sessions), audited) => {
            let audit = audited.err().map_or_else(String::new, |audit| {
                format!(" Its audit record was not written either: {audit}.")
            });
            return Err(refused(&format!(
                "{restored}, but its browser sessions were not ended: {sessions}.{audit} Do not start its replicas; run the command again"
            )));
        }
    };
    let _ = writeln!(
        out,
        "deployment {} was restored at epoch {}: {destroyed} sandboxes destroyed, {ended} browser sessions ended. Start the egress, then the replicas",
        restore.deployment.as_str(),
        term.epoch.get()
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use nessa_deployment::application::{AdminError, DeploymentLease, Recreated, SchemaVersion};
    use nessa_deployment::infrastructure::{MemoryAudit, MemoryLease};
    use nessa_deployment::{LeaseTerm, SlotId, StoreIncarnation};
    use nessa_sandbox::application::{
        Asked, Created, Destroyed, Listed, ProviderCapabilities, SandboxError, SnapshotRequest,
    };
    use nessa_sandbox::{SandboxId, SandboxSpec, SnapshotRef};
    use std::sync::{
        atomic::{AtomicUsize, Ordering},
        Arc, Mutex,
    };

    type Log = Arc<Mutex<Vec<String>>>;

    struct Sandboxes {
        log: Log,
        listed: Mutex<Vec<Listed>>,
        stubborn: AtomicUsize,
    }

    impl Sandboxes {
        fn holding(log: &Log, deployment_keys: &[InstanceKey], stubborn: usize) -> Self {
            Self {
                log: log.clone(),
                listed: Mutex::new(
                    deployment_keys
                        .iter()
                        .map(|key| Listed {
                            key: key.clone(),
                            instance: nessa_sandbox::ProviderInstanceId(key.name()),
                            state: InstanceState::Running,
                        })
                        .collect(),
                ),
                stubborn: AtomicUsize::new(stubborn),
            }
        }
    }

    #[async_trait]
    impl SandboxProvider for Sandboxes {
        fn capabilities(&self) -> ProviderCapabilities {
            unreachable!()
        }
        async fn create(&self, _: &InstanceKey, _: &SandboxSpec) -> Result<Created, SandboxError> {
            unreachable!()
        }
        async fn restore(
            &self,
            _: &InstanceKey,
            _: &SandboxSpec,
            _: &SnapshotRef,
        ) -> Result<Created, SandboxError> {
            unreachable!()
        }
        async fn start(&self, _: &InstanceKey) -> Result<Asked, SandboxError> {
            unreachable!()
        }
        async fn stop(&self, _: &InstanceKey) -> Result<Asked, SandboxError> {
            unreachable!()
        }
        async fn state(&self, key: &InstanceKey) -> Result<InstanceState, SandboxError> {
            let there = self.listed.lock().unwrap().iter().any(|l| &l.key == key);
            Ok(if there {
                InstanceState::Stopping
            } else {
                InstanceState::Gone
            })
        }
        async fn snapshot(
            &self,
            _: &InstanceKey,
            _: SnapshotRequest,
        ) -> Result<SnapshotRef, SandboxError> {
            unreachable!()
        }
        async fn delete_snapshot(&self, _: &SnapshotRef) -> Result<Asked, SandboxError> {
            unreachable!()
        }
        async fn destroy(&self, key: &InstanceKey) -> Result<Destroyed, SandboxError> {
            self.log
                .lock()
                .unwrap()
                .push(format!("destroy {}", key.name()));
            let stubborn = self.stubborn.load(Ordering::SeqCst);
            if stubborn > 0 {
                self.stubborn.store(stubborn - 1, Ordering::SeqCst);
                return Ok(Destroyed::Uncertain);
            }
            self.listed.lock().unwrap().retain(|l| &l.key != key);
            Ok(Destroyed::Confirmed)
        }
        async fn list(&self, _: &SandboxId) -> Result<Vec<Listed>, SandboxError> {
            unreachable!()
        }
        async fn list_deployment(&self, _: &DeploymentId) -> Result<Vec<Listed>, SandboxError> {
            Ok(self.listed.lock().unwrap().clone())
        }
    }

    struct Administration {
        log: Log,
        answer: Result<LeaseTerm, AdminError>,
    }

    #[async_trait]
    impl DeploymentAdministration for Administration {
        async fn schema_report(&self) -> Result<Vec<SchemaVersion>, AdminError> {
            unreachable!()
        }
        async fn recreate(&self, _: &DeploymentId) -> Result<Recreated, AdminError> {
            unreachable!()
        }
        async fn restorable(
            &self,
            _: &LeaseGrant,
            source: &RestoreSource,
        ) -> Result<(), AdminError> {
            self.log.lock().unwrap().push("check".into());
            if source.database_url == UNFIT {
                return Err(AdminError::Source("it is from another build".into()));
            }
            Ok(())
        }
        async fn adopt_restore(
            &self,
            _: &LeaseGrant,
            _: &RestoreSource,
        ) -> Result<LeaseTerm, AdminError> {
            self.log.lock().unwrap().push("copy".into());
            self.answer.clone()
        }
    }

    struct Sessions {
        log: Log,
        answer: Result<usize, String>,
    }

    #[async_trait]
    impl RestoredSessions for Sessions {
        async fn end_all(&self) -> Result<usize, String> {
            self.log.lock().unwrap().push("sessions".into());
            self.answer.clone()
        }
    }

    struct Broken;

    #[async_trait]
    impl AuditSink for Broken {
        async fn record(&self, _: &AuditEvent) -> std::io::Result<()> {
            Err(std::io::Error::other("audit store is down"))
        }
    }

    fn store(byte: u8) -> StoreIncarnation {
        StoreIncarnation::from_bytes([byte; 16])
    }

    fn key(conversation: u8) -> InstanceKey {
        let conversation = format!("00000000-0000-4000-8000-0000000000{conversation:02x}");
        InstanceKey {
            sandbox: SandboxId::for_conversation(&conversation).unwrap(),
            store: store(1),
            generation: nessa_sandbox::Generation::FIRST,
        }
    }

    async fn grant() -> LeaseGrant {
        let lease = MemoryLease::new(Duration::from_secs(30));
        let replica = lease.join(&SlotId::new("admin").unwrap()).await.unwrap();
        lease.acquire(&replica).await.unwrap().unwrap()
    }

    const QUICK: DestroyTiming = DestroyTiming {
        poll: Duration::from_millis(1),
        rounds: 3,
    };

    const UNFIT: &str = "postgres://unfit";

    struct Case {
        log: Log,
        source: &'static str,
        deployment: DeploymentId,
        grant: LeaseGrant,
        term: LeaseTerm,
    }

    impl Case {
        async fn new() -> Self {
            let grant = grant().await;
            Self {
                log: Log::default(),
                source: "postgres://scratch",
                deployment: DeploymentId::new("acme").unwrap(),
                term: LeaseTerm {
                    store: store(9),
                    epoch: grant.epoch,
                },
                grant,
            }
        }

        fn log(&self) -> Vec<String> {
            self.log.lock().unwrap().clone()
        }

        async fn run(
            &self,
            confirm: &str,
            sandboxes: Option<&dyn SandboxProvider>,
            copy: Result<LeaseTerm, AdminError>,
            sessions: Result<usize, String>,
            audit: &dyn AuditSink,
            initiator: Option<Initiator>,
        ) -> (Result<(), RunError>, String) {
            let mut out = Vec::new();
            let done = run(
                Restore {
                    deployment: &self.deployment,
                    confirm,
                    grant: &self.grant,
                    source: RestoreSource {
                        database_url: self.source.into(),
                    },
                    sandboxes,
                    administration: &Administration {
                        log: self.log.clone(),
                        answer: copy,
                    },
                    sessions: &Sessions {
                        log: self.log.clone(),
                        answer: sessions,
                    },
                    audit,
                    initiator,
                    timing: QUICK,
                },
                &mut out,
            )
            .await;
            (done, String::from_utf8(out).unwrap())
        }
    }

    fn dana() -> Option<Initiator> {
        Initiator::operator("dana")
    }

    #[tokio::test]
    async fn spec_dadm_006_sandboxes_are_destroyed_before_the_copy_and_sessions_end_after_it() {
        let case = Case::new().await;
        let (one, two) = (key(1), key(2));
        let sandboxes = Sandboxes::holding(&case.log, &[one.clone(), two.clone()], 1);
        let audit = MemoryAudit::default();
        let (done, out) = case
            .run(
                "acme",
                Some(&sandboxes),
                Ok(case.term),
                Ok(4),
                &audit,
                dana(),
            )
            .await;
        done.unwrap();
        let log = case.log();
        let copy = log.iter().position(|step| step == "copy").unwrap();
        assert_eq!(log[0], "check");
        assert!(log[1..copy].iter().all(|step| step.starts_with("destroy ")));
        assert!(
            log[1..copy].len() >= 3,
            "an uncertain destroy is asked again: {log:?}"
        );
        assert_eq!(log[copy..], ["copy", "sessions"]);
        assert!(out.contains("2 sandboxes destroyed, 4 browser sessions ended"));
        let events = audit.events();
        assert_eq!(events.len(), 1);
        assert_eq!(events[0].kind, DEPLOYMENT_RESTORED);
        assert_eq!(events[0].initiator.as_str(), "operator:dana");
        let field = |name: &str| {
            events[0]
                .fields
                .iter()
                .find(|(field, _)| *field == name)
                .map(|(_, value)| value.clone())
        };
        assert_eq!(field("deployment").as_deref(), Some("acme"));
        assert_eq!(
            field("cause").as_deref(),
            Some("nessa deployment adopt-restore")
        );
        assert_eq!(field("epoch"), Some(case.grant.epoch.get().to_string()));
        assert_eq!(field("store"), Some(case.term.store.to_string()));
        assert_eq!(field("store_before"), Some(case.grant.store.to_string()));
        assert_eq!(field("sandboxes_destroyed").as_deref(), Some("2"));
    }

    #[tokio::test]
    async fn spec_dadm_006_a_sandbox_that_will_not_go_stops_the_restore_before_the_copy() {
        let case = Case::new().await;
        let sandboxes = Sandboxes::holding(&case.log, &[key(1)], usize::MAX);
        let audit = MemoryAudit::default();
        let (done, out) = case
            .run(
                "acme",
                Some(&sandboxes),
                Ok(case.term),
                Ok(0),
                &audit,
                dana(),
            )
            .await;
        let error = done.unwrap_err().to_string();
        assert!(error.contains("not gone yet"), "{error}");
        assert!(error.contains("nothing was restored"), "{error}");
        assert!(!case
            .log()
            .iter()
            .any(|step| step == "copy" || step == "sessions"));
        assert!(audit.events().is_empty());
        assert!(out.is_empty());
    }

    #[tokio::test]
    async fn spec_dadm_006_a_source_that_does_not_fit_destroys_no_sandbox() {
        let mut case = Case::new().await;
        case.source = UNFIT;
        let sandboxes = Sandboxes::holding(&case.log, &[key(1)], 0);
        let audit = MemoryAudit::default();
        let (done, out) = case
            .run(
                "acme",
                Some(&sandboxes),
                Ok(case.term),
                Ok(0),
                &audit,
                dana(),
            )
            .await;
        let error = done.unwrap_err().to_string();
        assert!(error.contains("it is from another build"), "{error}");
        assert!(error.contains("nothing was changed"), "{error}");
        assert_eq!(case.log(), ["check"]);
        assert!(audit.events().is_empty());
        assert!(out.is_empty());
    }

    #[tokio::test]
    async fn spec_dadm_006_a_wrong_id_or_no_login_changes_nothing() {
        let case = Case::new().await;
        let sandboxes = Sandboxes::holding(&case.log, &[key(1)], 0);
        let audit = MemoryAudit::default();
        for (confirm, initiator) in [("other", dana()), ("acme", None)] {
            let (done, _) = case
                .run(
                    confirm,
                    Some(&sandboxes),
                    Ok(case.term),
                    Ok(0),
                    &audit,
                    initiator,
                )
                .await;
            assert!(done.is_err());
        }
        assert!(case.log().is_empty());
        assert!(audit.events().is_empty());
    }

    #[tokio::test]
    async fn spec_dadm_006_a_refused_copy_ends_no_session_and_records_nothing() {
        let case = Case::new().await;
        let audit = MemoryAudit::default();
        let (done, out) = case
            .run(
                "acme",
                None,
                Err(AdminError::Deposed),
                Ok(0),
                &audit,
                dana(),
            )
            .await;
        let error = done.unwrap_err().to_string();
        assert!(error.contains("nothing was restored"), "{error}");
        assert_eq!(case.log(), ["check", "copy"]);
        assert!(audit.events().is_empty());
        assert!(out.is_empty());
    }

    #[tokio::test]
    async fn spec_dadm_006_a_failed_audit_or_session_removal_is_reported_and_never_a_success() {
        let case = Case::new().await;
        let (done, out) = case
            .run("acme", None, Ok(case.term), Ok(2), &Broken, dana())
            .await;
        let error = done.unwrap_err().to_string();
        assert!(error.contains("WAS restored"), "{error}");
        assert!(error.contains("2 browser sessions were ended"), "{error}");
        assert!(error.contains("audit store is down"), "{error}");
        assert_eq!(case.log(), ["check", "copy", "sessions"]);
        assert!(out.is_empty());

        let case = Case::new().await;
        let (done, out) = case
            .run(
                "acme",
                None,
                Ok(case.term),
                Err("the session store refused".into()),
                &Broken,
                dana(),
            )
            .await;
        let error = done.unwrap_err().to_string();
        assert!(error.contains("WAS restored"), "{error}");
        assert!(error.contains("the session store refused"), "{error}");
        assert!(error.contains("audit store is down"), "{error}");
        assert!(out.is_empty());

        let case = Case::new().await;
        let audit = MemoryAudit::default();
        let (done, out) = case
            .run(
                "acme",
                None,
                Ok(case.term),
                Err("the session store refused".into()),
                &audit,
                dana(),
            )
            .await;
        let error = done.unwrap_err().to_string();
        assert!(error.contains("WAS restored"), "{error}");
        assert!(error.contains("Do not start its replicas"), "{error}");
        assert_eq!(audit.events().len(), 1);
        assert!(out.is_empty());
    }
}
