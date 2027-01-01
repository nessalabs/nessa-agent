use super::*;
use crate::gateway::domain::value_objects::{AgentDirectories, ReconciliationCause};
use crate::gateway::{
    application::{
        GatewayReconciliationOutcome, GatewayReconciliationOutcomeError,
        GatewayReconciliationRequest,
    },
    domain::value_objects::{
        LifecycleHistory, LifecycleRecord, LifecycleRecordPayload, ReconciliationCorrelation,
        ReconciliationEvidence, ReconciliationInitiator, ServiceManager,
    },
};
use std::sync::Mutex;

const UNRETURNED: &str = "The step's result was not recorded before recovery";
const NOT_RUN: &str = "Not run by recovery; whether the interrupted attempt ran it is not recorded";

fn correlation(serial: u64) -> ReconciliationCorrelation {
    ReconciliationCorrelation::parse(format!("00000000-0000-4000-8000-{serial:012x}")).unwrap()
}

fn indeterminate(reason: &str) -> LifecycleCommandResult {
    LifecycleCommandResult::Indeterminate(reason.into())
}

#[test]
fn desktop_host_claim_uses_the_service_label_across_different_data_roots() {
    let home = tempfile::tempdir().unwrap();
    let target = ReconciliationTarget::new(
        "gui/501/so.nessa.gateway.prod".into(),
        "a".repeat(64),
        "b".repeat(64),
    )
    .unwrap();
    let manager = Arc::new(FakeLaunchctl::new(&target, FakeState::default()));
    let host = |stage: &str, instance: Option<&str>, data: &str| {
        Launchd::new(
            Arc::new(NeverDisabled),
            manager.clone(),
            ServiceConfiguration::new(
                stage.into(),
                home.path().join(data),
                instance.map(str::to_owned),
                7420,
                AgentDirectories::new(),
            )
            .unwrap(),
            home.path().to_path_buf(),
        )
    };
    let first = host("prod", None, "first-data");
    let second = host("prod", None, "second-data");
    let first_claim = first.claim_desktop_ownership().unwrap();
    assert!(matches!(first_claim, DesktopHostClaim::Acquired(_)));
    assert!(matches!(
        second.claim_desktop_ownership().unwrap(),
        DesktopHostClaim::Busy
    ));
    let ci_claim = host("ci", None, "first-data")
        .claim_desktop_ownership()
        .unwrap();
    let instance_claim = host("prod", Some("other"), "first-data")
        .claim_desktop_ownership()
        .unwrap();
    assert!(matches!(ci_claim, DesktopHostClaim::Acquired(_)));
    assert!(matches!(instance_claim, DesktopHostClaim::Acquired(_)));
    assert_eq!(*manager.bootouts.lock().unwrap(), 0);
    assert!(manager.signals.lock().unwrap().is_empty());
    drop(first_claim);
    assert!(matches!(
        second.claim_desktop_ownership().unwrap(),
        DesktopHostClaim::Acquired(_)
    ));
}

struct Scenario {
    home: tempfile::TempDir,
    label: String,
    target: ReconciliationTarget,
    records: Vec<LifecycleRecordPayload>,
    before: Option<ReconciliationIncarnation>,
    running: Option<u32>,
    loaded: bool,
    running_fingerprint: Option<String>,
}

struct FakeLaunchctl {
    target: ReconciliationTarget,
    state: Mutex<FakeState>,
    bootstrap: Option<(i32, FakeState)>,
    commands: bool,
    bootout_failure: Option<String>,
    signal_result: Option<LifecycleCommandResult>,
    bootouts: Mutex<usize>,
    looks_while_leaving: usize,
    leaving: Mutex<usize>,
    signals: Mutex<Vec<String>>,
    healthy_looks_left: Mutex<Option<usize>>,
}

#[derive(Clone, Default)]
struct FakeState {
    loaded: bool,
    running: Option<u32>,
    running_fingerprint: Option<String>,
}

impl FakeLaunchctl {
    fn new(target: &ReconciliationTarget, state: FakeState) -> Self {
        Self {
            target: target.clone(),
            state: Mutex::new(state),
            bootstrap: None,
            commands: false,
            bootout_failure: None,
            signal_result: None,
            bootouts: Mutex::new(0),
            looks_while_leaving: 0,
            leaving: Mutex::new(0),
            signals: Mutex::new(Vec::new()),
            healthy_looks_left: Mutex::new(None),
        }
    }
}

impl Launchctl for FakeLaunchctl {
    fn status(&self, _: &str) -> Result<ServiceStatus, String> {
        let mut leaving = self.leaving.lock().unwrap();
        if *leaving > 0 {
            *leaving -= 1;
            return Ok(ServiceStatus {
                loaded: true,
                pid: None,
                process_identity_known: true,
                last_exit: startup::LastExit::Unknown,
            });
        }
        let state = self.state.lock().unwrap();
        Ok(ServiceStatus {
            loaded: state.loaded,
            pid: state.running,
            process_identity_known: true,
            last_exit: startup::LastExit::Unknown,
        })
    }
    fn health(&self, _: u16) -> Option<Health> {
        if let Some(left) = self.healthy_looks_left.lock().unwrap().as_mut() {
            *left = left.checked_sub(1)?;
        }
        let state = self.state.lock().unwrap();
        state.running.map(|pid| {
            Health::Managed(ManagedRuntime {
                fingerprint: state
                    .running_fingerprint
                    .clone()
                    .unwrap_or_else(|| self.target.runtime_fingerprint().into()),
                generation: self.target.service_generation().into(),
                instance: "550e8400-e29b-41d4-a716-446655440001".into(),
                pid,
            })
        })
    }
    fn bootstrap(&self, _: &str, _: &Path) -> std::io::Result<Output> {
        use std::os::unix::process::ExitStatusExt;
        assert!(self.commands, "recovery runs no command");
        let (mut code, after) = self.bootstrap.clone().expect("no bootstrap was scripted");
        if *self.leaving.lock().unwrap() > 0 {
            code = 5;
        } else {
            *self.state.lock().unwrap() = after;
        }
        Ok(Output {
            status: std::process::ExitStatus::from_raw(code << 8),
            stdout: Vec::new(),
            stderr: b"Bootstrap failed: 5: Input/output error".to_vec(),
        })
    }
    fn bootout(&self, _: &str) -> LifecycleCommandResult {
        assert!(self.commands, "recovery runs no command");
        *self.bootouts.lock().unwrap() += 1;
        if let Some(failure) = &self.bootout_failure {
            return LifecycleCommandResult::Rejected(failure.clone());
        }
        *self.state.lock().unwrap() = FakeState::default();
        *self.leaving.lock().unwrap() = self.looks_while_leaving;
        LifecycleCommandResult::Accepted
    }
    fn signal(&self, _: &str, signal: &str, _: &mut dyn FnMut() -> bool) -> LifecycleCommandResult {
        assert!(self.commands, "recovery runs no command");
        self.signals.lock().unwrap().push(signal.into());
        self.signal_result
            .clone()
            .expect("no signal result was scripted")
    }
}

impl Scenario {
    fn new(before: Option<ReconciliationIncarnation>) -> Self {
        let uid = unsafe { libc::getuid() };
        let label = format!("so.nessa.gateway.recovery-test-{}", std::process::id());
        let target =
            ReconciliationTarget::new(format!("gui/{uid}/{label}"), "a".repeat(64), "b".repeat(64))
                .unwrap();
        Self {
            home: tempfile::tempdir().unwrap(),
            label,
            records: vec![LifecycleRecordPayload::Intent {
                request_correlation: correlation(1),
                cause: ReconciliationCause::Startup,
                initiator: ReconciliationInitiator::DesktopHost,
                target: target.clone(),
                before: before.clone(),
            }],
            target,
            before,
            running: None,
            loaded: false,
            running_fingerprint: None,
        }
    }

    fn other_running(mut self, pid: u32) -> Self {
        self.loaded = true;
        self.running = Some(pid);
        self.running_fingerprint = Some("c".repeat(64));
        self
    }

    fn target_running(mut self, pid: u32) -> Self {
        self.loaded = true;
        self.running = Some(pid);
        self
    }

    fn label_loaded(mut self) -> Self {
        self.loaded = true;
        self
    }

    fn plan(
        mut self,
        primary: LifecycleEffect,
        cleanup: Option<(LifecycleEffect, LifecycleEffectPredicate)>,
    ) -> Self {
        self.records.push(LifecycleRecordPayload::EffectPlan {
            plan_id: "plan".into(),
            expected_before: self.before.clone(),
            target: self.target.clone(),
            primary: LifecyclePlanStep::new(
                "primary".into(),
                primary,
                LifecycleEffectPredicate::Always,
            )
            .unwrap(),
            cleanup: cleanup
                .map(|(effect, predicate)| {
                    LifecyclePlanStep::new("cleanup".into(), effect, predicate).unwrap()
                })
                .into_iter()
                .collect(),
        });
        self
    }

    fn completed(mut self, step: &str, result: LifecycleCommandResult) -> Self {
        self.records.push(LifecycleRecordPayload::EffectCompletion {
            plan_id: "plan".into(),
            step_id: step.into(),
            result,
        });
        self
    }

    fn observed(mut self, step: &str, version: u64, artifact: bool) -> Self {
        self.records.push(LifecycleRecordPayload::Observation {
            source: LifecycleObservationSource::Effect {
                plan_id: "plan".into(),
                step_id: step.into(),
            },
            state: LifecycleObservation::new(version, None, artifact),
        });
        self
    }

    fn runtimes(&self) -> PathBuf {
        self.home
            .path()
            .join("Library/Application Support/Nessa/gateway-runtimes")
            .join(&self.label)
    }

    fn published(self) -> Self {
        let agents = self.home.path().join("Library/LaunchAgents");
        fs::create_dir_all(&agents).unwrap();
        let definition = serde_json::json!({
            "Label": self.label,
            "EnvironmentVariables": {"NESSA_SERVICE_GENERATION": self.target.service_generation()},
        });
        fs::write(
            agents.join(format!("{}.plist", self.label)),
            convert_definition_to_xml(&serde_json::to_vec(&definition).unwrap()).unwrap(),
        )
        .unwrap();
        self
    }

    fn stage(&self) -> LifecycleEffect {
        LifecycleEffect::StageRuntime {
            fingerprint: self.target.runtime_fingerprint().into(),
        }
    }

    fn prune(&self) -> LifecycleEffect {
        LifecycleEffect::PruneRuntime {
            fingerprint: self.target.runtime_fingerprint().into(),
        }
    }

    fn recover(&self) -> Recovered {
        let namespace = self.target.service().to_owned();
        let records = self
            .records
            .iter()
            .enumerate()
            .map(|(sequence, payload)| {
                LifecycleRecord::new(
                    namespace.clone(),
                    correlation(2),
                    sequence as u64,
                    payload.clone(),
                )
                .unwrap()
            })
            .collect::<Vec<_>>();
        let history = LifecycleHistory::restore(ServiceManager::Launchd, &records).unwrap();
        let request = GatewayReconciliationRequest::new(
            correlation(1),
            ReconciliationEvidence::new(
                ReconciliationCause::Startup,
                ReconciliationInitiator::DesktopHost,
            )
            .unwrap(),
        );
        let recovery = GatewayLifecycleRecovery::from_history(
            GatewayReconciliationAttempt::new(correlation(2), request).unwrap(),
            self.target.clone(),
            self.before.clone(),
            &history,
        );
        let journal = DomainJournal {
            namespace,
            history: Mutex::new(history),
            written: Mutex::new(Vec::new()),
        };
        let configuration = ServiceConfiguration::new(
            "recoverytest".into(),
            self.home.path().join("nessa"),
            None,
            7398,
            AgentDirectories::new(),
        )
        .unwrap();
        let host = Launchd::new(
            Arc::new(LaunchctlDisabledServiceStatus),
            Arc::new(FakeLaunchctl::new(
                &self.target,
                FakeState {
                    loaded: self.loaded,
                    running: self.running,
                    running_fingerprint: self.running_fingerprint.clone(),
                },
            )),
            configuration,
            self.home.path().to_path_buf(),
        );
        let result = host.recover(&recovery, &journal);
        Recovered {
            result,
            terminal: journal.history.into_inner().unwrap().is_terminal(),
            written: journal.written.into_inner().unwrap(),
        }
    }
}

struct Recovered {
    result: Result<(), GatewayError>,
    terminal: bool,
    written: Vec<LifecycleRecordPayload>,
}

impl Recovered {
    fn closed(self, row: &str) -> (Vec<Written>, LifecycleFailedPhase, String) {
        if let Err(error) = &self.result {
            panic!("{row}: {error}");
        }
        assert!(self.terminal, "{row}");
        let mut written = Vec::new();
        let mut outcome = None;
        for payload in self.written {
            match payload {
                LifecycleRecordPayload::EffectCompletion {
                    step_id, result, ..
                } => written.push(Written::Completed(step_id, result)),
                LifecycleRecordPayload::Observation { source, state } => {
                    written.push(Written::Observed(source, state.target_artifact_present()))
                }
                LifecycleRecordPayload::Outcome {
                    physical: LifecyclePhysicalOutcome::Failed { phase, message },
                    cleanup: ReconciliationCleanupDecision::RetainPrior,
                    ..
                } => outcome = Some((phase, message)),
                other => panic!("{row}: unexpected record {other:?}"),
            }
        }
        let (phase, message) = outcome.unwrap_or_else(|| panic!("{row}: no outcome"));
        (written, phase, message)
    }
}

impl Recovered {
    fn adopted(self, row: &str) -> Vec<Written> {
        if let Err(error) = &self.result {
            panic!("{row}: {error}");
        }
        assert!(self.terminal, "{row}");
        let mut written = Vec::new();
        let mut confirmed = false;
        for payload in self.written {
            match payload {
                LifecycleRecordPayload::EffectCompletion {
                    step_id, result, ..
                } => written.push(Written::Completed(step_id, result)),
                LifecycleRecordPayload::Observation { source, state } => {
                    written.push(Written::Observed(source, state.target_artifact_present()))
                }
                LifecycleRecordPayload::Outcome {
                    physical: LifecyclePhysicalOutcome::Confirmed(_),
                    cleanup: ReconciliationCleanupDecision::AdoptClaimed,
                    ..
                } => confirmed = true,
                other => panic!("{row}: unexpected record {other:?}"),
            }
        }
        assert!(confirmed, "{row}: no adoption");
        written
    }
}

#[derive(Debug, PartialEq)]
enum Written {
    Completed(String, LifecycleCommandResult),
    Observed(LifecycleObservationSource, bool),
}

fn observed(step: &str, artifact: bool) -> Written {
    Written::Observed(
        LifecycleObservationSource::Effect {
            plan_id: "plan".into(),
            step_id: step.into(),
        },
        artifact,
    )
}

fn completed(step: &str, reason: &str) -> Written {
    Written::Completed(step.into(), indeterminate(reason))
}

struct DomainJournal {
    namespace: String,
    history: Mutex<LifecycleHistory>,
    written: Mutex<Vec<LifecycleRecordPayload>>,
}

impl DomainJournal {
    fn append(
        &self,
        payload: LifecycleRecordPayload,
    ) -> Result<AuditDeliveryReceipt, GatewayError> {
        let mut history = self.history.lock().unwrap();
        let sequence = history.next_sequence();
        let kind = payload.kind();
        let record = LifecycleRecord::new(
            self.namespace.clone(),
            correlation(2),
            sequence,
            payload.clone(),
        )
        .map_err(|error| GatewayError::Registration(error.to_string()))?;
        history
            .append(&record)
            .map_err(|error| GatewayError::Registration(error.to_string()))?;
        self.written.lock().unwrap().push(payload);
        Ok(AuditDeliveryReceipt::new(correlation(2), sequence, kind))
    }
}

impl GatewayReconciliationJournalSession for DomainJournal {
    fn intent(&self, _: &GatewayReconciliationIntent) -> Result<(), GatewayError> {
        unreachable!("recovery admits no intent")
    }
    fn outcome(
        &self,
        _: &GatewayReconciliationOutcome,
    ) -> Result<(), GatewayReconciliationOutcomeError> {
        unreachable!("recovery records a physical outcome")
    }
    fn joined(&self, _: &GatewayReconciliationRequest) -> Result<(), GatewayError> {
        unreachable!("recovery joins no request")
    }
    fn effect_plan(
        &self,
        _: &str,
        _: Option<&ReconciliationIncarnation>,
        _: &ReconciliationTarget,
        _: &LifecyclePlanStep,
        _: &[LifecyclePlanStep],
    ) -> Result<AuditDeliveryReceipt, GatewayError> {
        unreachable!("recovery plans no effect")
    }
    fn effect_completion(
        &self,
        plan_id: &str,
        step_id: &str,
        result: &LifecycleCommandResult,
    ) -> Result<AuditDeliveryReceipt, GatewayError> {
        self.append(LifecycleRecordPayload::EffectCompletion {
            plan_id: plan_id.into(),
            step_id: step_id.into(),
            result: result.clone(),
        })
    }
    fn observation(
        &self,
        source: &LifecycleObservationSource,
        state: &LifecycleObservation,
    ) -> Result<AuditDeliveryReceipt, GatewayError> {
        self.append(LifecycleRecordPayload::Observation {
            source: source.clone(),
            state: state.clone(),
        })
    }
    fn physical_outcome(
        &self,
        physical: &LifecyclePhysicalOutcome,
        last_confirmed: Option<&LifecycleObservation>,
        cleanup: ReconciliationCleanupDecision,
    ) -> Result<AuditDeliveryReceipt, GatewayError> {
        self.append(LifecycleRecordPayload::Outcome {
            physical: physical.clone(),
            last_confirmed: last_confirmed.cloned(),
            cleanup,
        })
    }
}

#[test]
fn settled_plans_close_on_their_last_saved_observation() {
    let scenario = Scenario::new(None);
    let (stage, prune) = (scenario.stage(), scenario.prune());
    let (written, phase, message) = scenario
        .plan(
            stage,
            Some((prune, LifecycleEffectPredicate::PrimaryNotAccepted)),
        )
        .completed("primary", LifecycleCommandResult::Accepted)
        .observed("primary", 1, true)
        .recover()
        .closed("settled staging");
    assert!(written.is_empty());
    assert_eq!(phase, LifecycleFailedPhase::Observation);
    assert!(message.contains("last saved observation"), "{message}");

    let scenario = Scenario::new(None).published();
    let publish = LifecycleEffect::PublishServiceDefinition {
        target: scenario.target.clone(),
    };
    let (written, _, _) = scenario
        .plan(publish, None)
        .completed("primary", LifecycleCommandResult::Accepted)
        .observed("primary", 1, true)
        .recover()
        .closed("settled publication");
    assert!(written.is_empty());
}

#[test]
fn an_intent_without_a_plan_closes_on_the_fresh_observation() {
    let prior_target = ReconciliationTarget::new(
        Scenario::new(None).target.service().into(),
        "c".repeat(64),
        "d".repeat(64),
    )
    .unwrap();
    let prior = ReconciliationIncarnation::new(
        prior_target,
        "550e8400-e29b-41d4-a716-446655440000".into(),
        4242,
        7398,
    )
    .unwrap();
    let (written, phase, _) = Scenario::new(Some(prior)).recover().closed("no plan");
    assert_eq!(
        written,
        [Written::Observed(LifecycleObservationSource::Intent, false)]
    );
    assert_eq!(phase, LifecycleFailedPhase::Observation);
    let (written, _, _) = Scenario::new(None)
        .published()
        .recover()
        .closed("no plan, target installed");
    assert_eq!(
        written,
        [Written::Observed(LifecycleObservationSource::Intent, true)]
    );
}

#[test]
fn an_unreturned_step_is_settled_with_the_cleanup_it_makes_due() {
    let scenario = Scenario::new(None);
    let (stage, prune) = (scenario.stage(), scenario.prune());
    fs::create_dir_all(
        scenario
            .runtimes()
            .join(scenario.target.runtime_fingerprint()),
    )
    .unwrap();
    let (written, phase, _) = scenario
        .plan(
            stage,
            Some((prune, LifecycleEffectPredicate::PrimaryNotAccepted)),
        )
        .recover()
        .closed("first staging");
    assert_eq!(
        written,
        [
            completed("primary", UNRETURNED),
            observed("primary", true),
            completed("cleanup", NOT_RUN),
            observed("cleanup", true),
        ]
    );
    assert_eq!(phase, LifecycleFailedPhase::NativeDispatch);

    let scenario = Scenario::new(None);
    let bootstrap = LifecycleEffect::BootstrapService {
        target: scenario.target.clone(),
    };
    let unload = LifecycleEffect::UnloadService {
        service: scenario.target.service().into(),
    };
    let (written, _, message) = scenario
        .plan(
            bootstrap,
            Some((unload, LifecycleEffectPredicate::PrimaryNotAccepted)),
        )
        .recover()
        .closed("bootstrap without its target");
    assert_eq!(
        written,
        [
            completed("primary", UNRETURNED),
            observed("primary", false),
            completed("cleanup", NOT_RUN),
            observed("cleanup", false),
        ]
    );
    assert!(message.contains("nothing was booted out"), "{message}");

    let scenario = Scenario::new(None).published();
    let retired = ReconciliationIncarnation::new(
        ReconciliationTarget::new(
            scenario.target.service().into(),
            "c".repeat(64),
            "d".repeat(64),
        )
        .unwrap(),
        "550e8400-e29b-41d4-a716-446655440000".into(),
        4242,
        7398,
    )
    .unwrap();
    let rows = [
        (
            "publication",
            LifecycleEffect::PublishServiceDefinition {
                target: scenario.target.clone(),
            },
            true,
        ),
        ("pruning", scenario.prune(), false),
        (
            "staging cleanup",
            LifecycleEffect::RemoveStagingRuntime {
                generation: "d".repeat(64),
            },
            false,
        ),
    ];
    for (row, primary, artifact) in rows {
        let scenario = Scenario {
            home: tempfile::tempdir().unwrap(),
            ..Scenario::new(None)
        };
        let scenario = if row == "publication" {
            scenario.published()
        } else {
            scenario
        };
        let (written, _, _) = scenario.plan(primary, None).recover().closed(row);
        assert_eq!(
            written,
            [
                completed("primary", UNRETURNED),
                observed("primary", artifact)
            ],
            "{row}"
        );
    }

    let retirement = LifecycleEffect::RequestRetirement {
        incarnation: retired.clone(),
    };
    let (written, _, _) = Scenario::new(Some(retired))
        .published()
        .plan(retirement, None)
        .recover()
        .closed("retirement");
    assert_eq!(
        written,
        [completed("primary", UNRETURNED), observed("primary", true)]
    );
}

#[test]
fn an_unconditional_cleanup_already_journaled_is_not_settled_again() {
    let scenario = Scenario::new(None);
    let (stage, prune) = (scenario.stage(), scenario.prune());
    let (written, _, _) = scenario
        .plan(
            stage.clone(),
            Some((prune.clone(), LifecycleEffectPredicate::Always)),
        )
        .completed("cleanup", LifecycleCommandResult::Accepted)
        .observed("cleanup", 1, false)
        .recover()
        .closed("cleanup observed, primary unreturned");
    assert_eq!(
        written,
        [completed("primary", UNRETURNED), observed("primary", false)]
    );

    let scenario = Scenario::new(None);
    let (written, _, _) = scenario
        .plan(stage, Some((prune, LifecycleEffectPredicate::Always)))
        .completed("cleanup", LifecycleCommandResult::Accepted)
        .recover()
        .closed("cleanup awaiting its observation, primary unreturned");
    assert_eq!(
        written,
        [
            observed("cleanup", false),
            completed("primary", UNRETURNED),
            observed("primary", false),
        ]
    );
}

#[test]
fn a_bootstrap_whose_exact_target_runs_is_adopted() {
    let scenario = Scenario::new(None).target_running(42);
    let bootstrap = LifecycleEffect::BootstrapService {
        target: scenario.target.clone(),
    };
    let unload = LifecycleEffect::UnloadService {
        service: scenario.target.service().into(),
    };
    let written = scenario
        .plan(
            bootstrap,
            Some((unload, LifecycleEffectPredicate::PrimaryNotAccepted)),
        )
        .recover()
        .adopted("exact bootstrap");
    assert_eq!(
        written,
        [
            completed("primary", UNRETURNED),
            observed("primary", true),
            completed("cleanup", NOT_RUN),
            observed("cleanup", true),
        ]
    );
}

#[test]
fn an_unreturned_unload_is_settled_without_running_it() {
    for (row, scenario) in [
        ("label still loaded", Scenario::new(None).label_loaded()),
        ("target running", Scenario::new(None).target_running(42)),
        ("absent", Scenario::new(None)),
    ] {
        let loaded = scenario.loaded;
        let unload = LifecycleEffect::UnloadService {
            service: scenario.target.service().into(),
        };
        let (written, phase, message) = scenario.plan(unload, None).recover().closed(row);
        assert_eq!(
            written,
            [
                completed("primary", UNRETURNED),
                observed("primary", loaded)
            ],
            "{row}"
        );
        assert_eq!(phase, LifecycleFailedPhase::NativeDispatch, "{row}");
        assert!(message.contains("without replaying"), "{row}: {message}");
    }
}

#[test]
fn a_readiness_step_is_adopted_only_for_its_exact_target() {
    let scenario = Scenario::new(None).target_running(42);
    let adopt = LifecycleEffect::AdoptReadyIncarnation {
        target: scenario.target.clone(),
    };
    let written = scenario
        .plan(adopt.clone(), None)
        .recover()
        .adopted("ready");
    assert_eq!(
        written,
        [
            Written::Completed("primary".into(), LifecycleCommandResult::Accepted),
            observed("primary", true),
        ]
    );
    for (row, scenario) in [
        ("not ready", Scenario::new(None).label_loaded()),
        (
            "another runtime running",
            Scenario::new(None).other_running(43),
        ),
    ] {
        let (written, phase, _) = scenario.plan(adopt.clone(), None).recover().closed(row);
        assert_eq!(phase, LifecycleFailedPhase::NativeDispatch, "{row}");
        assert_eq!(
            written,
            [
                Written::Completed(
                    "primary".into(),
                    LifecycleCommandResult::Failed(
                        "The planned gateway incarnation was not ready at recovery".into()
                    )
                ),
                observed("primary", true),
            ],
            "{row}"
        );
    }
}

struct JournalProgress {
    journal: DomainJournal,
    target: ReconciliationTarget,
    refuse: Option<&'static str>,
    serving_after: Mutex<Option<usize>>,
    makes_copies: bool,
}

impl JournalProgress {
    fn new(target: &ReconciliationTarget, refuse: Option<&'static str>) -> Self {
        let record = LifecycleRecord::new(
            target.service().into(),
            correlation(2),
            0,
            LifecycleRecordPayload::Intent {
                request_correlation: correlation(1),
                cause: ReconciliationCause::Startup,
                initiator: ReconciliationInitiator::DesktopHost,
                target: target.clone(),
                before: None,
            },
        )
        .unwrap();
        Self {
            journal: DomainJournal {
                namespace: target.service().into(),
                history: Mutex::new(
                    LifecycleHistory::restore(ServiceManager::Launchd, &[record]).unwrap(),
                ),
                written: Mutex::new(Vec::new()),
            },
            target: target.clone(),
            refuse,
            serving_after: Mutex::new(None),
            makes_copies: false,
        }
    }

    fn refused(&self, what: &str) -> Result<(), GatewayError> {
        match self.refuse {
            Some(refused) if refused == what => Err(GatewayError::Registration(format!(
                "journal refused {what}"
            ))),
            _ => Ok(()),
        }
    }

    fn written(&self) -> Vec<String> {
        self.journal
            .written
            .lock()
            .unwrap()
            .iter()
            .map(|payload| match payload {
                LifecycleRecordPayload::EffectPlan { plan_id, .. } => format!("plan:{plan_id}"),
                LifecycleRecordPayload::EffectCompletion {
                    step_id, result, ..
                } => format!(
                    "{step_id}:{}",
                    match result {
                        LifecycleCommandResult::Accepted => "accepted",
                        LifecycleCommandResult::Rejected(_) => "rejected",
                        LifecycleCommandResult::Failed(_) => "failed",
                        LifecycleCommandResult::Indeterminate(_) => "indeterminate",
                    }
                ),
                LifecycleRecordPayload::Observation { source, state } => format!(
                    "observed:{}:{}",
                    match source {
                        LifecycleObservationSource::Effect { step_id, .. } => step_id.as_str(),
                        LifecycleObservationSource::Intent => "intent",
                    },
                    state.target_artifact_present()
                ),
                other => format!("{other:?}"),
            })
            .collect()
    }

    fn settled(&self) -> bool {
        self.journal
            .history
            .lock()
            .unwrap()
            .unsettled_steps()
            .is_empty()
    }
}

impl GatewayReconciliationProgress for JournalProgress {
    fn readiness_invalidated(&self) {}
    fn intent_admitted(&self, intent: GatewayReconciliationIntent) -> Result<(), GatewayError> {
        assert_eq!(intent.target(), &self.target);
        Ok(())
    }
    fn begin_deferred_stage(
        &self,
        _: &str,
        mut launch: DeferredStageLaunch,
    ) -> Result<(), GatewayError> {
        if self.makes_copies {
            let (reporter, result) = DeferredStageReporter::pair();
            launch.start(reporter);
            assert!(result.recv().unwrap().is_err());
        }
        Ok(())
    }
    fn gateway_serving(&self, gateway: &ReconciledGateway) {
        assert_eq!(gateway.audit_identity().unwrap().target(), &self.target);
        *self.serving_after.lock().unwrap() = Some(self.written().len());
    }
    fn history_observed(&self, _: ReconciliationHistoryFact) {}
    fn effect_planned(
        &self,
        plan_id: &str,
        primary: &LifecyclePlanStep,
        cleanup: &[LifecyclePlanStep],
    ) -> Result<AuditDeliveryReceipt, GatewayError> {
        let expected_before = self
            .journal
            .history
            .lock()
            .unwrap()
            .latest_observation()
            .and_then(|observation| observation.incarnation().cloned());
        self.journal.append(LifecycleRecordPayload::EffectPlan {
            plan_id: plan_id.into(),
            expected_before,
            target: self.target.clone(),
            primary: primary.clone(),
            cleanup: cleanup.to_vec(),
        })
    }
    fn effect_completed(
        &self,
        plan_id: &str,
        step_id: &str,
        result: &LifecycleCommandResult,
    ) -> Result<AuditDeliveryReceipt, GatewayError> {
        self.refused(&format!("complete:{step_id}"))?;
        self.journal.effect_completion(plan_id, step_id, result)
    }
    fn physical_observed(
        &self,
        source: &LifecycleObservationSource,
        incarnation: Option<ReconciliationIncarnation>,
        target_artifact_present: bool,
    ) -> Result<LifecycleObservation, GatewayError> {
        if let LifecycleObservationSource::Effect { step_id, .. } = source {
            self.refused(&format!("observe:{step_id}"))?;
        }
        let version = self
            .journal
            .history
            .lock()
            .unwrap()
            .latest_observation()
            .map_or(1, |prior| prior.version() + 1);
        let observation = LifecycleObservation::new(version, incarnation, target_artifact_present);
        self.journal.observation(source, &observation)?;
        Ok(observation)
    }
}

fn bootstrap_with(
    exit: i32,
    after: FakeState,
    refuse: Option<&'static str>,
) -> (Result<(), RegisterFailure>, JournalProgress, usize) {
    let scenario = Scenario::new(None);
    let mut launchctl = FakeLaunchctl::new(&scenario.target, FakeState::default());
    launchctl.commands = true;
    launchctl.bootstrap = Some((exit, after));
    let progress = JournalProgress::new(&scenario.target, refuse);
    let artifacts = LaunchdArtifacts::for_label(scenario.home.path(), &scenario.label);
    let result = bootstrap_service(
        &progress,
        &launchctl,
        &NeverDisabled,
        BootstrapRequest {
            domain: "gui/501",
            label: &scenario.label,
            service: scenario.target.service(),
            artifacts: &artifacts,
            port: 7398,
            target: &scenario.target,
        },
    );
    let bootouts = *launchctl.bootouts.lock().unwrap();
    (result, progress, bootouts)
}

struct NeverDisabled;

impl DisabledServiceStatus for NeverDisabled {
    fn is_disabled(&self, _: &str, _: &str) -> Result<bool, String> {
        Ok(false)
    }
}

fn running_target() -> FakeState {
    FakeState {
        loaded: true,
        running: Some(42),
        running_fingerprint: None,
    }
}

#[test]
fn a_bootstrap_that_succeeds_leaves_nothing_owed() {
    let (result, progress, bootouts) = bootstrap_with(0, running_target(), None);
    assert!(result.is_ok());
    assert_eq!(bootouts, 0);
    assert_eq!(
        progress.written(),
        [
            "plan:bootstrap-service",
            "primary:accepted",
            "observed:primary:true"
        ]
    );
    assert!(progress.settled());
}

#[test]
fn a_refused_bootstrap_records_its_owed_bootout_before_failing() {
    let (result, progress, bootouts) = bootstrap_with(5, FakeState::default(), None);
    assert!(matches!(result, Err(RegisterFailure::Physical(_))));
    assert_eq!(bootouts, 0);
    assert_eq!(
        progress.written(),
        [
            "plan:bootstrap-service",
            "primary:rejected",
            "observed:primary:false",
            "unload-bootstrapped-service:indeterminate",
            "observed:unload-bootstrapped-service:false",
        ]
    );
    assert!(progress.settled());

    let (result, progress, bootouts) = bootstrap_with(5, running_target(), None);
    assert!(result.is_err());
    assert_eq!(bootouts, 1);
    assert_eq!(
        progress.written()[3..],
        [
            "unload-bootstrapped-service:accepted",
            "observed:unload-bootstrapped-service:false",
        ]
    );
    assert!(progress.settled());

    for (row, state) in [
        (
            "another runtime",
            FakeState {
                running_fingerprint: Some("c".repeat(64)),
                ..running_target()
            },
        ),
        (
            "target not answering",
            FakeState {
                loaded: true,
                ..FakeState::default()
            },
        ),
    ] {
        let (result, progress, bootouts) = bootstrap_with(5, state, None);
        let Err(RegisterFailure::Physical(message)) = result else {
            panic!("{row}: a refused bootstrap fails");
        };
        assert!(
            message.contains("launchd reports a loaded service"),
            "{row}: {message}"
        );
        assert!(message.contains("bootout refused"), "{row}: {message}");
        assert_eq!(bootouts, 0, "{row}");
        assert_eq!(
            progress.written()[3..],
            [
                "unload-bootstrapped-service:rejected",
                "observed:unload-bootstrapped-service:true",
            ],
            "{row}"
        );
        assert!(progress.settled(), "{row}");
    }
}

#[test]
fn a_bootstrap_whose_record_fails_is_not_undone() {
    for refuse in ["complete:primary", "observe:primary"] {
        let (result, progress, bootouts) = bootstrap_with(0, running_target(), Some(refuse));
        assert!(matches!(result, Err(RegisterFailure::Audit(_))), "{refuse}");
        assert_eq!(bootouts, 0, "{refuse}");
        assert!(
            !progress
                .written()
                .iter()
                .any(|record| record.starts_with("unload-bootstrapped-service")),
            "{refuse}"
        );
    }
}

#[test]
fn journals_stuck_before_this_fix_recover_without_running_anything() {
    let scenario = Scenario::new(None);
    let (stage, prune) = (scenario.stage(), scenario.prune());
    let (written, phase, _) = scenario
        .plan(stage, Some((prune, LifecycleEffectPredicate::Always)))
        .completed("primary", LifecycleCommandResult::Accepted)
        .observed("primary", 1, true)
        .recover()
        .closed("stuck staging");
    assert_eq!(
        written,
        [completed("cleanup", NOT_RUN), observed("cleanup", false)]
    );
    assert_eq!(phase, LifecycleFailedPhase::NativeDispatch);

    let scenario = Scenario::new(None).target_running(42);
    let bootstrap = LifecycleEffect::BootstrapService {
        target: scenario.target.clone(),
    };
    let unload = LifecycleEffect::UnloadService {
        service: scenario.target.service().into(),
    };
    let (written, _, _) = scenario
        .plan(bootstrap, Some((unload, LifecycleEffectPredicate::Always)))
        .completed("primary", LifecycleCommandResult::Accepted)
        .observed("primary", 1, true)
        .recover()
        .closed("stuck bootstrap");
    assert_eq!(
        written,
        [completed("cleanup", NOT_RUN), observed("cleanup", true)]
    );
}

#[test]
fn a_bootstrap_launchd_refused_is_never_adopted() {
    let scenario = Scenario::new(None).target_running(42);
    let bootstrap = LifecycleEffect::BootstrapService {
        target: scenario.target.clone(),
    };
    let unload = LifecycleEffect::UnloadService {
        service: scenario.target.service().into(),
    };
    let (written, _, message) = scenario
        .plan(
            bootstrap,
            Some((unload, LifecycleEffectPredicate::PrimaryNotAccepted)),
        )
        .completed(
            "primary",
            LifecycleCommandResult::Rejected("Bootstrap failed: 5".into()),
        )
        .recover()
        .closed("refused, exact target running");
    assert_eq!(
        written,
        [
            observed("primary", true),
            completed("cleanup", NOT_RUN),
            observed("cleanup", true),
        ]
    );
    assert!(message.contains("nothing was booted out"), "{message}");
}

#[test]
fn observations_mean_the_target_itself_and_the_file_itself() {
    let scenario = Scenario::new(None).target_running(42);
    let prior = ReconciliationIncarnation::new(
        scenario.target.clone(),
        "550e8400-e29b-41d4-a716-446655440001".into(),
        42,
        7398,
    )
    .unwrap();
    let (written, _, _) = Scenario {
        before: Some(prior.clone()),
        records: vec![LifecycleRecordPayload::Intent {
            request_correlation: correlation(1),
            cause: ReconciliationCause::Startup,
            initiator: ReconciliationInitiator::DesktopHost,
            target: scenario.target.clone(),
            before: Some(prior),
        }],
        ..scenario
    }
    .recover()
    .closed("prior is the target");
    assert_eq!(
        written,
        [Written::Observed(LifecycleObservationSource::Intent, false)]
    );

    let scenario = Scenario::new(None).label_loaded();
    let publish = LifecycleEffect::PublishServiceDefinition {
        target: scenario.target.clone(),
    };
    let (written, _, _) = scenario
        .plan(publish, None)
        .recover()
        .closed("loaded, no plist");
    assert_eq!(
        written,
        [completed("primary", UNRETURNED), observed("primary", false)]
    );

    let scenario = Scenario::new(None);
    fs::create_dir_all(
        scenario
            .runtimes()
            .join(format!(".staging-{}", "d".repeat(64))),
    )
    .unwrap();
    let (written, _, _) = scenario
        .plan(
            LifecycleEffect::RemoveStagingRuntime {
                generation: "d".repeat(64),
            },
            None,
        )
        .recover()
        .closed("staging directory present");
    assert_eq!(
        written,
        [completed("primary", UNRETURNED), observed("primary", true)]
    );
}

struct Reopening {
    _directory: tempfile::TempDir,
    runtime: PathBuf,
    runtimes: PathBuf,
    target: ReconciliationTarget,
    launchctl: Arc<FakeLaunchctl>,
    host: Launchd,
}

impl Reopening {
    fn new() -> Self {
        let directory = tempfile::tempdir().unwrap();
        let home = directory.path().canonicalize().unwrap();
        let fingerprint = "a".repeat(64);
        let runtime = home.join("Nessa.app/Contents/Resources/runtime");
        fs::create_dir_all(&runtime).unwrap();
        fs::write(
            runtime.join("manifest.json"),
            serde_json::json!({"fingerprint": fingerprint}).to_string(),
        )
        .unwrap();
        let configuration = ServiceConfiguration::new(
            "prod".into(),
            home.join(".nessa"),
            Some("kept".into()),
            7398,
            AgentDirectories::new(),
        )
        .unwrap();
        let label = service_label("prod", Some("kept"));
        let artifacts = LaunchdArtifacts::for_label(&home, &label);
        fs::create_dir_all(artifacts.runtimes.join("c".repeat(64))).unwrap();
        let target = ReconciliationTarget::new(
            format!("gui/{}/{label}", unsafe { libc::getuid() }),
            fingerprint.clone(),
            "b".repeat(64),
        )
        .unwrap();
        let data = data_directory_path(configuration.data_root(), "prod", Some("kept")).unwrap();
        let mut definition = launch_definition(
            &label,
            &launch_settings(&runtime),
            &data,
            &service_environment(&configuration, &home, &fingerprint),
            &data.join("logs/gateway.log"),
        );
        definition["EnvironmentVariables"]["NESSA_SERVICE_GENERATION"] =
            target.service_generation().into();
        fs::create_dir_all(artifacts.plist.parent().unwrap()).unwrap();
        fs::write(
            &artifacts.plist,
            convert_definition_to_xml(definition.to_string().as_bytes()).unwrap(),
        )
        .unwrap();
        let launchctl = Arc::new(FakeLaunchctl::new(
            &target,
            FakeState {
                loaded: true,
                running: Some(42),
                running_fingerprint: None,
            },
        ));
        let host = Launchd::new(
            Arc::new(NeverDisabled),
            launchctl.clone(),
            configuration,
            home,
        );
        Self {
            _directory: directory,
            runtime,
            runtimes: artifacts.runtimes,
            target,
            launchctl,
            host,
        }
    }

    fn published(self) -> Self {
        fs::create_dir_all(self.current_copy()).unwrap();
        self
    }

    fn current_copy(&self) -> PathBuf {
        self.runtimes.join("a".repeat(64))
    }

    fn old_copy(&self) -> PathBuf {
        self.runtimes.join("c".repeat(64))
    }

    fn register(&self) -> (Result<ReconciledGateway, GatewayError>, JournalProgress) {
        self.register_with(JournalProgress::new(&self.target, None))
    }

    fn register_with(
        &self,
        progress: JournalProgress,
    ) -> (Result<ReconciledGateway, GatewayError>, JournalProgress) {
        let evidence = ReconciliationEvidence::new(
            ReconciliationCause::Startup,
            ReconciliationInitiator::DesktopHost,
        )
        .unwrap();
        let attempt = GatewayReconciliationAttempt::new(
            correlation(2),
            GatewayReconciliationRequest::new(correlation(1), evidence),
        )
        .unwrap();
        let result = self
            .host
            .register(&self.runtime, "prod", &attempt, &progress);
        (result, progress)
    }
}

fn pruned_old_copy() -> [String; 3] {
    [
        format!("plan:prune-runtime-{}", "c".repeat(64)),
        "primary:accepted".into(),
        "observed:primary:false".into(),
    ]
}

#[test]
fn spec_gwstart_004_reopening_keeps_the_running_service_and_runs_no_command() {
    let reopening = Reopening::new().published();
    let (gateway, progress) = reopening.register();
    assert_eq!(gateway.unwrap().process_id(), 42);
    let [plan, completion, observation] = pruned_old_copy();
    assert_eq!(
        progress.written(),
        ["observed:intent:true".into(), plan, completion, observation]
    );
    assert_eq!(
        *progress.serving_after.lock().unwrap(),
        Some(1),
        "ready comes after the observation and before the removal"
    );
    assert!(reopening.current_copy().is_dir());
    assert!(!reopening.old_copy().exists());
}

#[test]
fn spec_gwstart_004_a_service_that_stops_during_the_check_is_not_ready() {
    let reopening = Reopening::new().published();
    *reopening.launchctl.healthy_looks_left.lock().unwrap() = Some(1);
    let (gateway, progress) = reopening.register();
    assert!(gateway.is_err());
    assert_eq!(progress.written(), ["observed:intent:true"]);
    assert_eq!(*progress.serving_after.lock().unwrap(), None);
    assert!(reopening.old_copy().is_dir());
}

#[test]
fn spec_gwstart_004_only_a_healthy_service_of_this_build_keeps_the_bundle() {
    let managed = |fingerprint: &str| {
        Health::Managed(ManagedRuntime {
            fingerprint: fingerprint.into(),
            generation: "generation".into(),
            instance: "instance".into(),
            pid: 42,
        })
    };
    let fence = RetirementEvidence {
        fingerprint: "current".into(),
        generation: "generation".into(),
        retired: true,
    };
    let serves = |health: Option<Health>, pid, fence| {
        serves_fingerprint(health.as_ref(), pid, "current", [fence, None])
    };
    assert!(serves(Some(managed("current")), Some(42), None));
    assert!(!serves(None, None, None));
    assert!(!serves(None, Some(42), None));
    assert!(!serves(Some(Health::Legacy), Some(42), None));
    assert!(!serves(Some(managed("older")), Some(42), None));
    assert!(!serves(Some(managed("current")), Some(43), None));
    assert!(!serves(Some(managed("current")), Some(42), Some(&fence)));
}

#[test]
fn spec_gwstart_005_old_copies_go_only_after_a_copy_was_made_and_failed() {
    let reopening = Reopening::new();
    for makes_copies in [false, true] {
        let (gateway, progress) = reopening.register_with(JournalProgress {
            makes_copies,
            ..JournalProgress::new(&reopening.target, None)
        });
        gateway.unwrap();
        assert_eq!(progress.written(), Vec::<String>::new());
        assert!(reopening.old_copy().is_dir());
    }

    let (second, progress) = reopening.register();
    second.unwrap();
    assert_eq!(progress.written(), pruned_old_copy());
    assert!(!reopening.old_copy().exists());
}

fn unload_with(
    state: FakeState,
    bootout_failure: Option<&str>,
) -> (Result<(), RegisterFailure>, JournalProgress, usize) {
    let scenario = Scenario::new(None);
    let mut launchctl = FakeLaunchctl::new(&scenario.target, state);
    launchctl.commands = true;
    launchctl.bootout_failure = bootout_failure.map(str::to_owned);
    let progress = JournalProgress::new(&scenario.target, None);
    let artifacts = LaunchdArtifacts::for_label(scenario.home.path(), &scenario.label);
    let result = unload_service(
        &progress,
        &launchctl,
        &artifacts,
        "unload-stale-service",
        scenario.target.service(),
        7398,
    );
    let bootouts = *launchctl.bootouts.lock().unwrap();
    (result, progress, bootouts)
}

#[test]
fn the_new_service_starts_only_after_launchd_dropped_the_old_one() {
    let scenario = Scenario::new(None);
    let mut launchctl = FakeLaunchctl::new(&scenario.target, running_target());
    launchctl.commands = true;
    launchctl.looks_while_leaving = 3;
    launchctl.bootstrap = Some((0, running_target()));
    let progress = JournalProgress::new(&scenario.target, None);
    let artifacts = LaunchdArtifacts::for_label(scenario.home.path(), &scenario.label);
    let service = scenario.target.service();
    assert!(unload_service(
        &progress,
        &launchctl,
        &artifacts,
        "unload-stale-service",
        service,
        7398,
    )
    .is_ok());
    assert!(bootstrap_service(
        &progress,
        &launchctl,
        &NeverDisabled,
        BootstrapRequest {
            domain: "gui/501",
            label: &scenario.label,
            service,
            artifacts: &artifacts,
            port: 7398,
            target: &scenario.target,
        },
    )
    .is_ok());
    assert_eq!(*launchctl.bootouts.lock().unwrap(), 1);
    assert_eq!(
        progress.written(),
        [
            "plan:unload-stale-service",
            "primary:accepted",
            "observed:primary:false",
            "plan:bootstrap-service",
            "primary:accepted",
            "observed:primary:true",
        ]
    );
    assert!(progress.settled());
}

#[test]
fn a_label_launchd_never_drops_fails_the_unload() {
    let scenario = Scenario::new(None);
    let mut launchctl = FakeLaunchctl::new(&scenario.target, running_target());
    launchctl.commands = true;
    launchctl.looks_while_leaving = usize::MAX;
    let unload = control::unload(
        &launchctl,
        scenario.target.service(),
        std::time::Duration::from_millis(60),
    );
    assert_eq!(unload.command, LifecycleCommandResult::Accepted);
    let error = unload.dropped.unwrap_err();
    assert!(error.contains("launchd still lists"), "{error}");
}

#[test]
fn an_unload_is_judged_by_the_label_and_not_by_the_command() {
    use std::os::unix::process::ExitStatusExt;
    let exited = |code: i32| {
        Ok(Output {
            status: std::process::ExitStatus::from_raw(code << 8),
            stdout: Vec::new(),
            stderr: b"Boot-out failed".to_vec(),
        })
    };
    let slow = Err(control::BoundedOutputError::Deadline(LAUNCHCTL_DEADLINE));
    let accepted = LifecycleCommandResult::Accepted;
    assert_eq!(control::bootout_answer("s", exited(0)), accepted);
    assert_eq!(
        control::bootout_answer("s", exited(libc::EINPROGRESS)),
        accepted
    );
    assert!(matches!(
        control::bootout_answer("s", slow),
        LifecycleCommandResult::Indeterminate(_)
    ));
    assert!(matches!(
        control::bootout_answer("s", exited(5)),
        LifecycleCommandResult::Rejected(_)
    ));

    let (result, progress, bootouts) = unload_with(FakeState::default(), Some("No such process"));
    assert!(result.is_ok(), "the label was already gone");
    assert_eq!(bootouts, 1);
    assert_eq!(
        progress.written()[1..],
        ["primary:rejected", "observed:primary:false"]
    );
}

#[test]
fn an_unload_boots_out_the_label_and_records_what_launchd_shows_after() {
    let (result, progress, bootouts) = unload_with(running_target(), None);
    assert!(result.is_ok());
    assert_eq!(bootouts, 1);
    assert_eq!(
        progress.written(),
        [
            "plan:unload-stale-service",
            "primary:accepted",
            "observed:primary:false",
        ]
    );
    assert!(progress.settled());

    let (result, progress, bootouts) = unload_with(running_target(), Some("Boot-out failed: 5"));
    let Err(RegisterFailure::Physical(message)) = result else {
        panic!("a refused bootout fails the step");
    };
    assert!(message.contains("Boot-out failed"), "{message}");
    assert_eq!(bootouts, 1);
    assert_eq!(
        progress.written(),
        [
            "plan:unload-stale-service",
            "primary:rejected",
            "observed:primary:true",
        ]
    );
}

#[test]
fn readiness_is_read_through_launchctl() {
    let scenario = Scenario::new(None);
    let launchctl = FakeLaunchctl::new(&scenario.target, running_target());
    let log = scenario.home.path().join("logs/gateway.log");
    let running = control::wait_fingerprint(
        &launchctl,
        scenario.target.service(),
        (
            scenario.target.runtime_fingerprint(),
            scenario.target.service_generation(),
        ),
        7398,
        &log,
    )
    .unwrap();
    assert_eq!(running.pid, 42);
}

#[test]
fn the_retirement_signal_goes_through_launchctl() {
    let scenario = Scenario::new(None);
    let mut launchctl = FakeLaunchctl::new(&scenario.target, running_target());
    launchctl.commands = true;
    launchctl.signal_result = Some(LifecycleCommandResult::Rejected(
        "Could not find service".into(),
    ));
    let data = scenario.home.path().join("data");
    let target_generation = "d".repeat(64);
    let running = "c".repeat(64);
    let refused = control::retire(
        &launchctl,
        &data,
        control::Retirement {
            service: scenario.target.service(),
            target: scenario.target.runtime_fingerprint(),
            running: &running,
            instance: "550e8400-e29b-41d4-a716-446655440001",
            running_generation: scenario.target.service_generation(),
            target_generation: &target_generation,
        },
    )
    .unwrap_err();
    assert!(
        refused.to_string().contains("Could not find service"),
        "{refused}"
    );
    assert_eq!(*launchctl.signals.lock().unwrap(), ["SIGUSR2"]);
}

#[test]
fn a_namespace_this_host_does_not_own_stays_unresolved() {
    let mut scenario = Scenario::new(None);
    scenario.target = ReconciliationTarget::new(
        "gui/0/com.example.other".into(),
        "a".repeat(64),
        "b".repeat(64),
    )
    .unwrap();
    scenario.records = vec![LifecycleRecordPayload::Intent {
        request_correlation: correlation(1),
        cause: ReconciliationCause::Startup,
        initiator: ReconciliationInitiator::DesktopHost,
        target: scenario.target.clone(),
        before: None,
    }];
    let recovered = scenario.recover();
    assert!(recovered.result.is_err());
    assert!(!recovered.terminal);
    assert!(recovered.written.is_empty());
}
