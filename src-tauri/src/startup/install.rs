use super::AppInstallOutcome;
use std::{
    io,
    panic::{catch_unwind, AssertUnwindSafe},
    sync::Mutex,
};
use tokio::sync::watch;

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
#[serde(tag = "state", content = "outcome", rename_all = "kebab-case")]
enum InstallEffect<T = AppInstallOutcome> {
    Intent,
    Settled(T),
}

fn copy_with_receipt<T>(
    mut record: impl FnMut(InstallEffect<&T>) -> io::Result<()>,
    copy: impl FnOnce() -> T,
    uncertain: impl FnOnce() -> T,
    project: impl FnOnce(&T) -> AppInstallOutcome,
    on_receipt_failure: impl FnOnce(io::ErrorKind, T),
) -> AppInstallOutcome {
    if let Err(error) = record(InstallEffect::Intent) {
        tracing::warn!(target: "nessa.install", kind = ?error.kind(), "install intent was not acknowledged");
        return AppInstallOutcome::Failed;
    }
    let report = catch_unwind(AssertUnwindSafe(copy)).unwrap_or_else(|_| uncertain());
    let outcome = project(&report);
    if let Err(error) = record(InstallEffect::Settled(&report)) {
        on_receipt_failure(error.kind(), report);
        return AppInstallOutcome::Uncertain;
    }
    outcome
}

#[derive(Default)]
enum InstallPhase {
    #[default]
    Idle,
    Copying(watch::Receiver<Option<AppInstallOutcome>>),
    Settled(AppInstallOutcome),
    Closing,
}

#[derive(Default)]
struct InstallGate(Mutex<InstallPhase>);

impl InstallGate {
    fn try_close(&self) -> bool {
        let Ok(mut phase) = self.0.lock() else {
            return false;
        };
        if matches!(*phase, InstallPhase::Copying(_)) {
            return false;
        }
        *phase = InstallPhase::Closing;
        true
    }

    fn run(&self, copy: impl FnOnce() -> AppInstallOutcome) -> AppInstallOutcome {
        let sender = {
            let Ok(mut phase) = self.0.lock() else {
                return AppInstallOutcome::Uncertain;
            };
            match *phase {
                InstallPhase::Copying(_) => return AppInstallOutcome::Busy,
                InstallPhase::Settled(outcome) if outcome != AppInstallOutcome::Failed => {
                    return outcome;
                }
                InstallPhase::Closing => return AppInstallOutcome::Failed,
                InstallPhase::Idle | InstallPhase::Settled(_) => {
                    let (sender, receiver) = watch::channel(None);
                    *phase = InstallPhase::Copying(receiver);
                    sender
                }
            }
        };
        let outcome = catch_unwind(AssertUnwindSafe(copy)).unwrap_or(AppInstallOutcome::Uncertain);
        let Ok(mut phase) = self.0.lock() else {
            return AppInstallOutcome::Uncertain;
        };
        sender.send_replace(Some(outcome));
        *phase = InstallPhase::Settled(outcome);
        outcome
    }

    fn observation(
        &self,
    ) -> Result<Option<AppInstallOutcome>, watch::Receiver<Option<AppInstallOutcome>>> {
        let Ok(phase) = self.0.lock() else {
            return Ok(Some(AppInstallOutcome::Uncertain));
        };
        match &*phase {
            InstallPhase::Idle => Ok(None),
            InstallPhase::Copying(receiver) => Err(receiver.clone()),
            InstallPhase::Settled(outcome) => Ok(Some(*outcome)),
            InstallPhase::Closing => Ok(Some(AppInstallOutcome::Failed)),
        }
    }
}

#[cfg(target_os = "macos")]
mod receipt {
    use super::InstallEffect;
    use nessa_local_storage::PrivateDirectory;
    use std::{
        ffi::OsStr,
        io::{self, Write},
        path::Path,
        time::SystemTime,
    };

    pub(super) struct FileInstallReceipt<'a> {
        directory: PrivateDirectory,
        attempt: String,
        source: &'a serde_json::Value,
        destination: &'static str,
    }

    #[derive(serde::Serialize)]
    struct InstallRecord<'a, T> {
        attempt: &'a str,
        initiator: &'static str,
        source: &'a serde_json::Value,
        destination: &'static str,
        recorded_at: SystemTime,
        effect: InstallEffect<T>,
    }

    impl<'a> FileInstallReceipt<'a> {
        pub(super) fn new(
            root: &Path,
            source: &'a serde_json::Value,
            destination: &'static str,
        ) -> io::Result<Self> {
            let mut random = [0u8; 16];
            getrandom::fill(&mut random).map_err(|error| io::Error::other(error.to_string()))?;
            Ok(Self {
                directory: PrivateDirectory::create_path(root, &root.join("app-install-receipts"))?,
                attempt: random.iter().map(|byte| format!("{byte:02x}")).collect(),
                source,
                destination,
            })
        }

        pub(super) fn record<T: serde::Serialize>(
            &self,
            effect: InstallEffect<T>,
        ) -> io::Result<()> {
            let suffix = match &effect {
                InstallEffect::Intent => "intent",
                InstallEffect::Settled(_) => "outcome",
            };
            let name = format!("{}-{suffix}.json", self.attempt);
            let payload = serde_json::to_vec(&InstallRecord {
                attempt: &self.attempt,
                initiator: "main-webview-install-command",
                source: self.source,
                destination: self.destination,
                recorded_at: nessa_timer::clock::wall_now(),
                effect,
            })?;
            let mut temporary = self.directory.reserve_temp()?;
            temporary.as_file_mut().write_all(&payload)?;
            temporary
                .publish_new(OsStr::new(&name))
                .map_err(io::Error::other)?;
            Ok(())
        }

        pub(super) fn attempt(&self) -> &str {
            &self.attempt
        }
    }
}

#[cfg(target_os = "macos")]
pub(super) struct InstallOffer {
    root: std::path::PathBuf,
    source: crate::platform::InstallSource,
    gate: InstallGate,
}

#[cfg(target_os = "macos")]
impl InstallOffer {
    pub(super) fn capture(root: std::path::PathBuf, executable: &std::path::Path) -> Option<Self> {
        Some(Self {
            root,
            source: crate::platform::InstallSource::capture(executable).ok()?,
            gate: InstallGate::default(),
        })
    }

    pub(super) fn try_close(&self) -> bool {
        self.gate.try_close()
    }

    pub(super) fn copy(&self) -> AppInstallOutcome {
        use crate::platform::{InstallCopyError, InstallCopyReport, APP_INSTALL_DESTINATION};
        self.gate.run(|| {
            let Ok(source) = serde_json::to_value(self.source.identity()) else {
                return AppInstallOutcome::Failed;
            };
            let Ok(receipt) =
                receipt::FileInstallReceipt::new(&self.root, &source, APP_INSTALL_DESTINATION)
            else {
                tracing::warn!(target: "nessa.install", "private install receipts are unavailable");
                return AppInstallOutcome::Failed;
            };
            copy_with_receipt(
                |effect| receipt.record(effect),
                || self.source.copy_to_applications(),
                InstallCopyReport::uncertain,
                |report| match report.result() {
                    Ok(()) => AppInstallOutcome::Installed,
                    Err(InstallCopyError::Existing) => AppInstallOutcome::Existing,
                    Err(InstallCopyError::Failed) => AppInstallOutcome::Failed,
                    Err(InstallCopyError::Uncertain) => AppInstallOutcome::Uncertain,
                },
                |kind, report| {
                    tracing::warn!(
                        target: "nessa.install",
                        attempt = receipt.attempt(),
                        ?kind,
                        report = ?report.into_diagnostic(),
                        "install outcome was not acknowledged"
                    );
                },
            )
        })
    }

    pub(super) async fn observe(&self) -> Option<AppInstallOutcome> {
        match self.gate.observation() {
            Ok(outcome) => outcome,
            Err(mut receiver) => wait_for_install(&mut receiver).await,
        }
    }
}

async fn wait_for_install(
    receiver: &mut watch::Receiver<Option<AppInstallOutcome>>,
) -> Option<AppInstallOutcome> {
    Some(
        receiver
            .wait_for(Option::is_some)
            .await
            .ok()
            .and_then(|outcome| *outcome)
            .unwrap_or(AppInstallOutcome::Uncertain),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    fn copy_with_receipt(
        mut record: impl FnMut(InstallEffect) -> io::Result<()>,
        copy: impl FnOnce() -> AppInstallOutcome,
    ) -> AppInstallOutcome {
        super::copy_with_receipt(
            |effect| {
                record(match effect {
                    InstallEffect::Intent => InstallEffect::Intent,
                    InstallEffect::Settled(outcome) => InstallEffect::Settled(*outcome),
                })
            },
            copy,
            || AppInstallOutcome::Uncertain,
            |outcome| *outcome,
            |_, _| {},
        )
    }

    #[test]
    fn a_concurrent_caller_cannot_restart_the_copy_or_drop_an_uncertain_result() {
        let gate = std::sync::Arc::new(InstallGate::default());
        let worker_gate = gate.clone();
        let (started, wait_for_start) = std::sync::mpsc::channel();
        let (settle, wait_for_settlement) = std::sync::mpsc::channel();
        let worker = std::thread::spawn(move || {
            worker_gate.run(|| {
                started.send(()).unwrap();
                wait_for_settlement.recv().unwrap();
                AppInstallOutcome::Uncertain
            })
        });
        wait_for_start.recv().unwrap();
        assert!(!gate.try_close());
        assert_eq!(
            gate.run(|| panic!("duplicate copy")),
            AppInstallOutcome::Busy
        );
        settle.send(()).unwrap();
        let outcome = worker.join().unwrap();
        assert_eq!(outcome, AppInstallOutcome::Uncertain);
        assert_eq!(
            gate.run(|| panic!("cannot retry an unconfirmed copy")),
            outcome
        );
    }

    #[test]
    fn an_accepted_quit_fences_out_a_queued_copy() {
        let gate = InstallGate::default();
        assert!(gate.try_close());
        assert_eq!(
            gate.run(|| panic!("copy after quit")),
            AppInstallOutcome::Failed
        );
    }

    #[test]
    fn a_new_caller_rejoins_without_copying_and_keeps_the_attempt_it_observed() {
        let gate = InstallGate::default();
        assert_eq!(gate.observation().ok(), Some(None));
        let mut observer = None;
        assert_eq!(
            gate.run(|| {
                assert!(!gate.try_close());
                drop(gate.observation().unwrap_err());
                observer = Some(gate.observation().unwrap_err());
                AppInstallOutcome::Failed
            }),
            AppInstallOutcome::Failed
        );
        assert_eq!(
            gate.observation().ok(),
            Some(Some(AppInstallOutcome::Failed))
        );
        assert_eq!(
            gate.run(|| AppInstallOutcome::Installed),
            AppInstallOutcome::Installed
        );
        let runtime = tokio::runtime::Builder::new_current_thread()
            .build()
            .unwrap();
        assert_eq!(
            runtime.block_on(wait_for_install(&mut observer.unwrap())),
            Some(AppInstallOutcome::Failed)
        );
        assert!(gate.try_close());
    }

    #[test]
    fn only_a_conclusively_failed_copy_can_be_retried() {
        let gate = InstallGate::default();
        assert_eq!(
            gate.run(|| AppInstallOutcome::Failed),
            AppInstallOutcome::Failed
        );
        assert_eq!(
            gate.run(|| AppInstallOutcome::Installed),
            AppInstallOutcome::Installed
        );
        assert_eq!(
            gate.run(|| panic!("already installed")),
            AppInstallOutcome::Installed
        );
    }

    #[test]
    fn a_refused_intent_never_starts_a_copy() {
        let result = copy_with_receipt(
            |effect| {
                assert_eq!(effect, InstallEffect::Intent);
                Err(io::Error::other("no audit"))
            },
            || panic!("copy must not run"),
        );
        assert_eq!(result, AppInstallOutcome::Failed);
    }

    #[test]
    fn a_copy_is_reported_only_after_both_receipts() {
        for outcome in [AppInstallOutcome::Installed, AppInstallOutcome::Failed] {
            let effects = RefCell::new(Vec::new());
            let result = copy_with_receipt(
                |effect| {
                    effects.borrow_mut().push(effect);
                    Ok(())
                },
                || {
                    assert_eq!(*effects.borrow(), [InstallEffect::Intent]);
                    outcome
                },
            );
            assert_eq!(result, outcome);
            assert_eq!(
                *effects.borrow(),
                [InstallEffect::Intent, InstallEffect::Settled(outcome)]
            );
        }
    }

    #[test]
    fn losing_the_outcome_receipt_does_not_claim_that_nothing_was_copied() {
        let result = copy_with_receipt(
            |effect| match effect {
                InstallEffect::Intent => Ok(()),
                InstallEffect::Settled(AppInstallOutcome::Installed) => {
                    Err(io::Error::other("no audit"))
                }
                _ => unreachable!(),
            },
            || AppInstallOutcome::Installed,
        );
        assert_eq!(result, AppInstallOutcome::Uncertain);
    }

    #[test]
    fn copy_cleanup_and_outcome_delivery_failures_remain_distinct() {
        let physical = ("copy-failed", "cleanup-unconfirmed");
        let mut diagnostic = None;
        let result = super::copy_with_receipt(
            |effect| match effect {
                InstallEffect::Intent => Ok(()),
                InstallEffect::Settled(report) => {
                    assert_eq!(*report, physical);
                    Err(io::Error::from(io::ErrorKind::PermissionDenied))
                }
            },
            || physical,
            || panic!("copy did not panic"),
            |_| AppInstallOutcome::Uncertain,
            |kind, report| diagnostic = Some((kind, report)),
        );
        assert_eq!(result, AppInstallOutcome::Uncertain);
        assert_eq!(
            diagnostic,
            Some((io::ErrorKind::PermissionDenied, physical))
        );
    }

    #[test]
    fn a_copy_panic_records_an_uncertain_result() {
        let mut effects = Vec::new();
        let outcome = copy_with_receipt(
            |effect| {
                effects.push(effect);
                Ok(())
            },
            || panic!("lost copy"),
        );
        assert_eq!(outcome, AppInstallOutcome::Uncertain);
        assert_eq!(
            effects,
            [
                InstallEffect::Intent,
                InstallEffect::Settled(AppInstallOutcome::Uncertain)
            ]
        );
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn the_file_receipt_retains_target_initiator_and_outcome() {
        let fixture = tempfile::tempdir().unwrap();
        let root = fixture.path().canonicalize().unwrap().join("private");
        let source = serde_json::json!({"executable": "/Volumes/Nessa/Nessa.app/Contents/MacOS/nessa-app", "device": 2, "inode": 3});
        let destination = crate::platform::APP_INSTALL_DESTINATION;
        let receipt = receipt::FileInstallReceipt::new(&root, &source, destination).unwrap();
        let result = copy_with_receipt(
            |effect| receipt.record(effect),
            || AppInstallOutcome::Installed,
        );
        assert_eq!(result, AppInstallOutcome::Installed);
        drop(receipt);
        let directory = root.join("app-install-receipts");
        let records: Vec<serde_json::Value> = std::fs::read_dir(directory)
            .unwrap()
            .map(|entry| {
                serde_json::from_slice(&std::fs::read(entry.unwrap().path()).unwrap()).unwrap()
            })
            .collect();
        assert_eq!(records.len(), 2);
        for record in &records {
            assert_eq!(record["attempt"], records[0]["attempt"]);
            assert_eq!(record["initiator"], "main-webview-install-command");
            assert_eq!(record["source"], source);
            assert_eq!(record["destination"], destination);
        }
        assert!(records
            .iter()
            .any(|record| record["effect"]["state"] == "intent"));
        assert!(records
            .iter()
            .any(|record| record["effect"]["outcome"] == "installed"));
    }
}
