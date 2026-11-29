use super::AppInstallOutcome;
use std::panic::{catch_unwind, AssertUnwindSafe};
use tokio::sync::watch;

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
#[serde(tag = "state", content = "outcome", rename_all = "kebab-case")]
enum InstallEffect<T = AppInstallOutcome> {
    Intent,
    Settled(T),
}

fn copy_with_receipt<T, E>(
    mut record: impl FnMut(InstallEffect<&T>) -> Result<(), E>,
    copy: impl FnOnce() -> T,
    uncertain: impl FnOnce() -> T,
    project: impl FnOnce(&T) -> AppInstallOutcome,
    on_receipt_failure: impl FnOnce(E, Option<T>),
) -> AppInstallOutcome {
    if let Err(error) = record(InstallEffect::Intent) {
        on_receipt_failure(error, None);
        return AppInstallOutcome::Failed;
    }
    let report = catch_unwind(AssertUnwindSafe(copy)).unwrap_or_else(|_| uncertain());
    let outcome = project(&report);
    if let Err(error) = record(InstallEffect::Settled(&report)) {
        on_receipt_failure(error, Some(report));
        return AppInstallOutcome::Uncertain;
    }
    outcome
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize)]
#[serde(tag = "state", rename_all = "kebab-case")]
enum InstallState {
    #[default]
    Idle,
    Copying,
    Settled {
        outcome: AppInstallOutcome,
    },
    Closing,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize)]
pub(crate) struct InstallSnapshot {
    revision: u32,
    #[serde(flatten)]
    state: InstallState,
}

impl InstallSnapshot {
    fn advance(&mut self, state: InstallState) -> bool {
        self.revision += 1;
        self.state = state;
        true
    }
}

#[derive(Default)]
struct InstallGate(watch::Sender<InstallSnapshot>);

impl InstallGate {
    fn try_close(&self) -> bool {
        let mut allowed = false;
        self.0.send_if_modified(|snapshot| {
            allowed = snapshot.state != InstallState::Copying;
            allowed
                && snapshot.state != InstallState::Closing
                && snapshot.advance(InstallState::Closing)
        });
        allowed
    }

    fn admit(&self, expected_revision: u32) -> Option<InstallAttempt> {
        self.0
            .send_if_modified(|snapshot| match snapshot.state {
                InstallState::Idle
                | InstallState::Settled {
                    outcome: AppInstallOutcome::Failed,
                } if snapshot.revision == expected_revision => {
                    snapshot.advance(InstallState::Copying)
                }
                _ => false,
            })
            .then(|| InstallAttempt(Some(self.0.clone())))
    }

    fn start(
        &self,
        expected_revision: u32,
        dispatch: impl FnOnce(InstallAttempt),
    ) -> InstallSnapshot {
        if let Some(attempt) = self.admit(expected_revision) {
            dispatch(attempt);
        }
        *self.0.borrow()
    }

    async fn observe(&self, after: Option<u32>) -> InstallSnapshot {
        let mut subscription = self.0.subscribe();
        let _ = tokio::time::timeout(
            std::time::Duration::from_secs(10),
            subscription.wait_for(|snapshot| Some(snapshot.revision) != after),
        )
        .await;
        let snapshot = *subscription.borrow();
        snapshot
    }
}

struct InstallAttempt(Option<watch::Sender<InstallSnapshot>>);

impl InstallAttempt {
    fn finish(mut self, outcome: AppInstallOutcome) {
        self.settle(outcome);
    }

    fn settle(&mut self, outcome: AppInstallOutcome) {
        if let Some(sender) = self.0.take() {
            sender.send_modify(|snapshot| {
                snapshot.advance(InstallState::Settled { outcome });
            });
        }
    }
}

impl Drop for InstallAttempt {
    fn drop(&mut self) {
        self.settle(AppInstallOutcome::Uncertain);
    }
}

#[cfg(any(target_os = "macos", all(test, unix)))]
mod receipt {
    use super::InstallEffect;
    use nessa_local_storage::{
        PrivateDirectory, PrivatePublicationFailure, PrivatePublicationStage,
        PrivateReservationReopenFailure,
    };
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

    #[derive(Debug, PartialEq, Eq)]
    pub(super) enum ReceiptCheckpoint {
        #[cfg(target_os = "macos")]
        EncodeSource,
        GenerateAttempt,
        OpenDirectory,
        Encode,
        Reserve,
        ReopenReservation,
        Write,
        Publish,
    }

    #[derive(Debug)]
    pub(super) struct ReceiptFailure {
        pub(super) checkpoint: ReceiptCheckpoint,
        pub(super) publication: Option<PrivatePublicationStage>,
        pub(super) source: (io::ErrorKind, Option<i32>),
        pub(super) renamed: bool,
        pub(super) cleanup: Option<(io::ErrorKind, Option<i32>)>,
    }

    fn cause(error: &io::Error) -> (io::ErrorKind, Option<i32>) {
        (error.kind(), error.raw_os_error())
    }

    impl ReceiptFailure {
        pub(super) fn at(checkpoint: ReceiptCheckpoint, error: &io::Error) -> Self {
            Self {
                checkpoint,
                publication: None,
                source: cause(error),
                renamed: false,
                cleanup: None,
            }
        }

        fn reserve(error: io::Error) -> Self {
            if let Some(reopen) = PrivateReservationReopenFailure::from_io(&error) {
                let mut receipt =
                    Self::at(ReceiptCheckpoint::ReopenReservation, reopen.source_error());
                receipt.cleanup = reopen.cleanup_error().map(cause);
                receipt
            } else {
                Self::at(ReceiptCheckpoint::Reserve, &error)
            }
        }

        pub(super) fn publication(error: PrivatePublicationFailure) -> Self {
            Self {
                checkpoint: ReceiptCheckpoint::Publish,
                publication: Some(error.stage()),
                source: cause(error.source_error()),
                renamed: error.published().is_some(),
                cleanup: error.cleanup_error().map(cause),
            }
        }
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
        ) -> Result<Self, ReceiptFailure> {
            let mut random = [0u8; 16];
            getrandom::fill(&mut random).map_err(|error| {
                ReceiptFailure::at(
                    ReceiptCheckpoint::GenerateAttempt,
                    &io::Error::other(error.to_string()),
                )
            })?;
            Ok(Self {
                directory: PrivateDirectory::create_path(root, &root.join("app-install-receipts"))
                    .map_err(|error| {
                        ReceiptFailure::at(ReceiptCheckpoint::OpenDirectory, &error)
                    })?,
                attempt: random.iter().map(|byte| format!("{byte:02x}")).collect(),
                source,
                destination,
            })
        }

        pub(super) fn record<T: serde::Serialize>(
            &self,
            effect: InstallEffect<T>,
        ) -> Result<(), ReceiptFailure> {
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
            })
            .map_err(|error| ReceiptFailure::at(ReceiptCheckpoint::Encode, &error.into()))?;
            let mut temporary = self
                .directory
                .reserve_temp()
                .map_err(ReceiptFailure::reserve)?;
            if let Err(error) = temporary.as_file_mut().write_all(&payload) {
                let mut receipt = ReceiptFailure::at(ReceiptCheckpoint::Write, &error);
                receipt.cleanup = temporary.discard().err().as_ref().map(cause);
                return Err(receipt);
            }
            temporary
                .publish_new(OsStr::new(&name))
                .map_err(ReceiptFailure::publication)?;
            Ok(())
        }

        pub(super) fn attempt(&self) -> &str {
            &self.attempt
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn refused_receipt_rename_preserves_checkpoint_and_original_record() {
            let fixture = tempfile::tempdir_in(env!("CARGO_MANIFEST_DIR")).unwrap();
            let root = fixture.path().canonicalize().unwrap().join("private");
            let source = serde_json::json!({"from": "mounted app"});
            let receipt =
                FileInstallReceipt::new(&root, &source, "/Applications/Nessa.app").unwrap();
            assert!(!receipt.attempt().is_empty());
            assert!(receipt.record(InstallEffect::<()>::Intent).is_ok());
            let original = root
                .join("app-install-receipts")
                .join(format!("{}-intent.json", receipt.attempt()));
            let bytes = std::fs::read(&original).unwrap();
            let failure = receipt.record(InstallEffect::<()>::Intent).err().unwrap();
            assert_eq!(failure.checkpoint, ReceiptCheckpoint::Publish);
            assert_eq!(failure.publication, Some(PrivatePublicationStage::Rename));
            assert_eq!(failure.source.0, io::ErrorKind::AlreadyExists);
            assert!(!failure.renamed);
            assert_eq!(failure.cleanup, None);
            assert_eq!(std::fs::read(original).unwrap(), bytes);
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

    pub(super) fn start(self: &std::sync::Arc<Self>, expected_revision: u32) -> InstallSnapshot {
        self.gate.start(expected_revision, |attempt| {
            let offer = self.clone();
            drop(tauri::async_runtime::spawn_blocking(move || {
                attempt.finish(offer.copy())
            }));
        })
    }

    fn copy(&self) -> AppInstallOutcome {
        use crate::platform::{InstallCopyError, InstallCopyReport, APP_INSTALL_DESTINATION};
        use receipt::{FileInstallReceipt, ReceiptCheckpoint, ReceiptFailure};
        let source = match serde_json::to_value(self.source.identity()) {
            Ok(source) => source,
            Err(error) => {
                let error = ReceiptFailure::at(ReceiptCheckpoint::EncodeSource, &error.into());
                tracing::warn!(target: "nessa.install", checkpoint = ?error.checkpoint, source = ?error.source, "private install receipts are unavailable");
                return AppInstallOutcome::Failed;
            }
        };
        let receipt = match FileInstallReceipt::new(&self.root, &source, APP_INSTALL_DESTINATION) {
            Ok(receipt) => receipt,
            Err(error) => {
                tracing::warn!(target: "nessa.install", checkpoint = ?error.checkpoint, source = ?error.source, "private install receipts are unavailable");
                return AppInstallOutcome::Failed;
            }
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
            |error, report| {
                tracing::warn!(
                    target: "nessa.install",
                    attempt = receipt.attempt(),
                    record = if report.is_some() { "outcome" } else { "intent" },
                    checkpoint = ?error.checkpoint,
                    publication = ?error.publication,
                    source = ?error.source,
                    renamed = error.renamed,
                    cleanup = ?error.cleanup,
                    report = ?report.map(InstallCopyReport::into_diagnostic),
                    "install receipt was not acknowledged"
                );
            },
        )
    }

    pub(super) async fn observe(&self, after: Option<u32>) -> InstallSnapshot {
        self.gate.observe(after).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{cell::RefCell, io};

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
    fn admitted_copy_is_visible_while_the_blocking_worker_is_queued() {
        let gate = InstallGate::default();
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_time()
            .max_blocking_threads(1)
            .build()
            .unwrap();
        let idle = runtime.block_on(gate.observe(None));
        let (release, blocked) = std::sync::mpsc::channel();
        let blocking = runtime.spawn_blocking(move || {
            let _ = blocked.recv();
        });
        let admitted = gate.start(idle.revision, |attempt| {
            assert_eq!(gate.0.borrow().state, InstallState::Copying);
            drop(runtime.spawn_blocking(move || attempt.finish(AppInstallOutcome::Installed)));
        });
        let active = runtime.block_on(gate.observe(Some(idle.revision)));
        assert_eq!(active.state, InstallState::Copying);
        assert_eq!(admitted, active);
        assert_eq!(runtime.block_on(gate.observe(None)), active);
        assert!(!gate.try_close());
        assert!(gate.admit(active.revision).is_none());
        release.send(()).unwrap();
        let settled = runtime.block_on(gate.observe(Some(active.revision)));
        assert_eq!(
            settled.state,
            InstallState::Settled {
                outcome: AppInstallOutcome::Installed
            }
        );
        assert!(gate.try_close());
        runtime.block_on(blocking).unwrap();
    }

    #[test]
    fn an_accepted_quit_fences_out_a_queued_copy() {
        let gate = InstallGate::default();
        assert!(gate.try_close());
        assert!(gate.admit(0).is_none());
    }

    #[test]
    fn losing_the_worker_reservation_records_uncertainty_without_retry() {
        let gate = InstallGate::default();
        drop(gate.admit(0).unwrap());
        assert_eq!(
            gate.0.borrow().state,
            InstallState::Settled {
                outcome: AppInstallOutcome::Uncertain
            }
        );
        assert!(gate.admit(2).is_none());
        assert!(gate.try_close());
    }

    #[test]
    fn only_a_conclusively_failed_copy_can_be_retried() {
        let gate = InstallGate::default();
        gate.admit(0).unwrap().finish(AppInstallOutcome::Failed);
        let rejected = gate.start(0, |_| panic!("delayed request started a retry"));
        assert_eq!(rejected.revision, 2);
        gate.admit(rejected.revision)
            .unwrap()
            .finish(AppInstallOutcome::Installed);
        assert!(gate.admit(4).is_none());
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
            |error, report| diagnostic = Some((error.kind(), report)),
        );
        assert_eq!(result, AppInstallOutcome::Uncertain);
        assert_eq!(
            diagnostic,
            Some((io::ErrorKind::PermissionDenied, Some(physical)))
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
        let fixture = tempfile::tempdir_in(env!("CARGO_MANIFEST_DIR")).unwrap();
        let root = fixture.path().canonicalize().unwrap().join("private");
        let source = serde_json::json!({"executable": "/Volumes/Nessa/Nessa.app/Contents/MacOS/nessa-app", "device": 2, "inode": 3});
        let destination = crate::platform::APP_INSTALL_DESTINATION;
        let receipt = receipt::FileInstallReceipt::new(&root, &source, destination).unwrap();
        let result = super::copy_with_receipt(
            |effect| receipt.record(effect),
            || AppInstallOutcome::Installed,
            || AppInstallOutcome::Uncertain,
            |outcome| *outcome,
            |_, _| panic!("receipt should be acknowledged"),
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
