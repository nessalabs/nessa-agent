use crate::core::RunError;
use async_trait::async_trait;
use nessa_deployment::application::{
    AdminError, AuditEvent, AuditSink, DeploymentAdministration, Initiator, LeaseGrant,
    RestoreSource, DEPLOYMENT_RESTORED, DEPLOYMENT_SANDBOXES_DESTROYED,
};
use nessa_deployment::{DeploymentId, LeaseTerm};
use nessa_sandbox::application::{InstanceState, SandboxProvider};
use nessa_sandbox::InstanceKey;
use std::{io::Write, time::Duration};

const AUDIT_WAIT: Duration = Duration::from_secs(30);
const COPY_ATTEMPTS: u32 = 3;
const NOT_LEADING: &str =
    "this command no longer leads the deployment, so it stopped before asking any other sandbox to go";
const CAUSE: &str = "nessa deployment adopt-restore";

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
    pub leading: &'a (dyn Fn() -> bool + Sync),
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

pub(crate) struct Destruction {
    pub asked: std::collections::BTreeSet<String>,
    pub failure: Option<String>,
}

pub(crate) async fn destroy_all(
    provider: &dyn SandboxProvider,
    deployment: &DeploymentId,
    timing: DestroyTiming,
    leading: &(dyn Fn() -> bool + Sync),
) -> Destruction {
    let mut asked = std::collections::BTreeSet::new();
    let mut left = Vec::new();
    let deposed = |asked| Destruction {
        asked,
        failure: Some(NOT_LEADING.to_owned()),
    };
    for round in 0..=timing.rounds {
        if !leading() {
            return deposed(asked);
        }
        let listed = match standing(provider, deployment).await {
            Ok(listed) => listed,
            Err(failure) => {
                return Destruction {
                    asked,
                    failure: Some(failure),
                }
            }
        };
        left = listed.iter().map(InstanceKey::name).collect();
        if listed.is_empty() {
            return Destruction {
                asked,
                failure: None,
            };
        }
        if round == timing.rounds {
            break;
        }
        for key in listed {
            if !leading() {
                return deposed(asked);
            }
            asked.insert(key.name());
            let _ = provider.destroy(&key).await;
        }
        nessa_timer::clock::sleep(timing.poll).await;
    }
    Destruction {
        asked,
        failure: Some(format!(
            "these sandboxes are not gone yet: {}",
            left.join(", ")
        )),
    }
}

enum Copied {
    Restored(LeaseTerm),
    Refused(AdminError),
    Unknown(AdminError),
}

async fn copy(restore: &Restore<'_>) -> Copied {
    let mut unknown = false;
    for attempt in 0..COPY_ATTEMPTS {
        if attempt > 0 {
            nessa_timer::clock::sleep(restore.timing.poll).await;
        }
        match restore
            .administration
            .adopt_restore(restore.grant, &restore.source)
            .await
        {
            Ok(term) => return Copied::Restored(term),
            Err(AdminError::Unavailable(detail)) => {
                unknown = true;
                if attempt + 1 == COPY_ATTEMPTS {
                    return Copied::Unknown(AdminError::Unavailable(detail));
                }
            }
            Err(error) if unknown => return Copied::Unknown(error),
            Err(error) => return Copied::Refused(error),
        }
    }
    Copied::Unknown(AdminError::Unavailable("no attempt was made".into()))
}

async fn recorded(audit: &dyn AuditSink, event: &AuditEvent) -> Result<(), String> {
    match nessa_timer::clock::timeout(AUDIT_WAIT, audit.record(event)).await {
        Ok(Ok(())) => Ok(()),
        Ok(Err(error)) => Err(error.to_string()),
        Err(_) => Err("the audit store did not answer in time".to_owned()),
    }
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
    let initiator = admitted(
        restore.deployment,
        restore.confirm,
        restore.initiator.clone(),
    )?;
    restore
        .administration
        .restorable(restore.grant, &restore.source)
        .await
        .map_err(|error| refused(&format!("{error}; nothing was changed")))?;
    let mut owed = Vec::new();
    let mut destroyed = 0;
    if let Some(provider) = restore.sandboxes {
        let destruction = destroy_all(
            provider,
            restore.deployment,
            restore.timing,
            restore.leading,
        )
        .await;
        destroyed = destruction.asked.len();
        if destroyed > 0 || destruction.failure.is_some() {
            let asked: Vec<&str> = destruction.asked.iter().map(String::as_str).collect();
            let event = AuditEvent::new(DEPLOYMENT_SANDBOXES_DESTROYED, initiator.clone())
                .with("deployment", restore.deployment.as_str())
                .with("cause", CAUSE)
                .with("epoch", restore.grant.epoch.get().to_string())
                .with("sandboxes", asked.join(","))
                .with(
                    "outcome",
                    destruction.failure.clone().unwrap_or_else(|| "gone".into()),
                );
            if let Err(error) = recorded(restore.audit, &event).await {
                owed.push(format!(
                    "the audit record of the sandboxes it destroyed ({}) was not written: {error}",
                    asked.join(", ")
                ));
            }
        }
        if let Some(failure) = destruction.failure {
            return Err(refused(&format!(
                "{failure}; nothing was restored, and {destroyed} sandboxes were asked to go{}",
                also(&owed)
            )));
        }
    }
    let term = match copy(&restore).await {
        Copied::Restored(term) => term,
        Copied::Refused(error) => {
            return Err(refused(&format!(
                "{error}; nothing was restored ({destroyed} sandboxes were destroyed first){}",
                also(&owed)
            )))
        }
        Copied::Unknown(error) => {
            return Err(refused(&format!(
                "{error}; it is NOT KNOWN whether the deployment was restored ({destroyed} sandboxes were destroyed first){}. Do not start its replicas; run the command again",
                also(&owed)
            )))
        }
    };
    let event = AuditEvent::new(DEPLOYMENT_RESTORED, initiator)
        .with("deployment", restore.deployment.as_str())
        .with("cause", CAUSE)
        .with("epoch", term.epoch.get().to_string())
        .with("store", term.store.to_string())
        .with("store_before", restore.grant.store.to_string())
        .with("sandboxes_destroyed", destroyed.to_string());
    if let Err(error) = recorded(restore.audit, &event).await {
        owed.push(format!("its audit record was not written: {error}"));
    }
    let restored = format!("the deployment WAS restored (epoch {})", term.epoch.get());
    let ended = match restore.sessions.end_all().await {
        Ok(ended) => ended,
        Err(error) => {
            return Err(refused(&format!(
                "{restored}, but its browser sessions were not ended: {error}{}. Do not start its replicas; run the command again",
                also(&owed)
            )))
        }
    };
    if !owed.is_empty() {
        return Err(refused(&format!(
            "{restored} and {ended} browser sessions were ended, but {}",
            owed.join("; ")
        )));
    }
    let _ = writeln!(
        out,
        "deployment {} was restored at epoch {}: {destroyed} sandboxes destroyed, {ended} browser sessions ended. Start the egress, then the replicas",
        restore.deployment.as_str(),
        term.epoch.get()
    );
    Ok(())
}

fn also(owed: &[String]) -> String {
    if owed.is_empty() {
        String::new()
    } else {
        format!("; also, {}", owed.join("; "))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use nessa_deployment::application::{DeploymentLease, Recreated, SchemaVersion};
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
        deposed_after: Option<Arc<std::sync::atomic::AtomicBool>>,
        log: Log,
        listed: Mutex<Vec<Listed>>,
        stubborn: AtomicUsize,
    }

    impl Sandboxes {
        fn holding(log: &Log, deployment_keys: &[InstanceKey], stubborn: usize) -> Self {
            Self {
                deposed_after: None,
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
            if let Some(deposed) = &self.deposed_after {
                deposed.store(true, Ordering::SeqCst);
            }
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
        answers: Mutex<Vec<Result<LeaseTerm, AdminError>>>,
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
            let mut answers = self.answers.lock().unwrap();
            if answers.len() > 1 {
                answers.remove(0)
            } else {
                answers[0].clone()
            }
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
        deposed: Arc<std::sync::atomic::AtomicBool>,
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
                deposed: Arc::default(),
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
            self.run_copies(confirm, sandboxes, vec![copy], sessions, audit, initiator)
                .await
        }

        async fn run_copies(
            &self,
            confirm: &str,
            sandboxes: Option<&dyn SandboxProvider>,
            copy: Vec<Result<LeaseTerm, AdminError>>,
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
                        answers: Mutex::new(copy),
                    },
                    sessions: &Sessions {
                        log: self.log.clone(),
                        answer: sessions,
                    },
                    audit,
                    initiator,
                    timing: QUICK,
                    leading: &|| !self.deposed.load(Ordering::SeqCst),
                },
                &mut out,
            )
            .await;
            (done, String::from_utf8(out).unwrap())
        }
    }

    fn fields(event: &AuditEvent) -> Vec<(&'static str, String)> {
        event.fields.clone()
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
        assert_eq!(events.len(), 2);
        assert_eq!(events[0].kind, DEPLOYMENT_SANDBOXES_DESTROYED);
        assert_eq!(events[0].initiator.as_str(), "operator:dana");
        assert_eq!(
            fields(&events[0]),
            [
                ("deployment", "acme".to_owned()),
                ("cause", "nessa deployment adopt-restore".to_owned()),
                ("epoch", case.grant.epoch.get().to_string()),
                ("sandboxes", format!("{},{}", one.name(), two.name())),
                ("outcome", "gone".to_owned()),
            ]
        );
        let events = &events[1..];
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
        let events = audit.events();
        assert_eq!(events.len(), 1);
        assert_eq!(events[0].kind, DEPLOYMENT_SANDBOXES_DESTROYED);
        assert_eq!(events[0].initiator.as_str(), "operator:dana");
        let recorded = fields(&events[0]);
        assert_eq!(recorded[3], ("sandboxes", key(1).name()));
        assert!(recorded[4].1.contains("not gone yet"), "{recorded:?}");
        assert!(out.is_empty());

        let case = Case::new().await;
        let sandboxes = Sandboxes::holding(&case.log, &[key(1)], usize::MAX);
        let (done, _) = case
            .run(
                "acme",
                Some(&sandboxes),
                Ok(case.term),
                Ok(0),
                &Broken,
                dana(),
            )
            .await;
        let error = done.unwrap_err().to_string();
        assert!(error.contains("not gone yet"), "{error}");
        assert!(error.contains(&key(1).name()), "{error}");
        assert!(error.contains("audit store is down"), "{error}");
    }

    #[tokio::test]
    async fn spec_dadm_006_losing_the_lease_stops_the_destroying_at_once() {
        let case = Case::new().await;
        let mut sandboxes = Sandboxes::holding(&case.log, &[key(1), key(2)], 0);
        sandboxes.deposed_after = Some(case.deposed.clone());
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
        assert!(error.contains("no longer leads the deployment"), "{error}");
        assert!(error.contains("nothing was restored"), "{error}");
        assert_eq!(
            case.log().len(),
            2,
            "one check and one destroy: {:?}",
            case.log()
        );
        let events = audit.events();
        assert_eq!(events.len(), 1);
        let recorded = fields(&events[0]);
        assert_eq!(recorded[3].0, "sandboxes");
        assert!(!recorded[3].1.contains(','), "{recorded:?}");
        assert!(recorded[4].1.contains("no longer leads"), "{recorded:?}");
        assert!(out.is_empty());
    }

    #[tokio::test]
    async fn spec_dadm_006_a_copy_refused_after_the_destroy_still_records_the_sandboxes() {
        let case = Case::new().await;
        let sandboxes = Sandboxes::holding(&case.log, &[key(1)], 0);
        let audit = MemoryAudit::default();
        let (done, out) = case
            .run(
                "acme",
                Some(&sandboxes),
                Err(AdminError::Deposed),
                Ok(0),
                &audit,
                dana(),
            )
            .await;
        let error = done.unwrap_err().to_string();
        assert!(error.contains("nothing was restored"), "{error}");
        let events = audit.events();
        assert_eq!(events.len(), 1);
        assert_eq!(events[0].kind, DEPLOYMENT_SANDBOXES_DESTROYED);
        assert_eq!(fields(&events[0])[3], ("sandboxes", key(1).name()));
        assert!(!case.log().iter().any(|step| step == "sessions"));
        assert!(out.is_empty());
    }

    #[tokio::test]
    async fn spec_dadm_006_a_copy_whose_answer_is_lost_is_asked_again_and_never_called_not_restored(
    ) {
        let lost = || Err(AdminError::Unavailable("connection reset".into()));
        let case = Case::new().await;
        let audit = MemoryAudit::default();
        let (done, out) = case
            .run_copies(
                "acme",
                None,
                vec![lost(), Ok(case.term)],
                Ok(3),
                &audit,
                dana(),
            )
            .await;
        done.unwrap();
        assert_eq!(case.log(), ["check", "copy", "copy", "sessions"]);
        assert_eq!(audit.events().len(), 1);
        assert!(out.contains("3 browser sessions ended"));

        for answers in [vec![lost()], vec![lost(), Err(AdminError::Deposed)]] {
            let case = Case::new().await;
            let audit = MemoryAudit::default();
            let (done, out) = case
                .run_copies("acme", None, answers, Ok(3), &audit, dana())
                .await;
            let error = done.unwrap_err().to_string();
            assert!(error.contains("NOT KNOWN"), "{error}");
            assert!(error.contains("Do not start its replicas"), "{error}");
            assert!(!error.contains("nothing was restored"), "{error}");
            assert!(!case.log().iter().any(|step| step == "sessions"));
            assert!(audit.events().is_empty());
            assert!(out.is_empty());
        }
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
