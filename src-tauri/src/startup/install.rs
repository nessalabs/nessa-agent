use super::AppInstallOutcome;
#[cfg(target_os = "macos")]
use crate::platform::{InstallCopyError, InstallCopyReport};
#[cfg(unix)]
use std::{fmt::Debug, sync::Arc};
use std::{
    panic::{catch_unwind, AssertUnwindSafe},
    sync::Mutex,
};
use tokio::sync::{oneshot, watch};

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
#[serde(tag = "state", content = "outcome", rename_all = "kebab-case")]
pub(super) enum InstallEffect<T = AppInstallOutcome> {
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
struct InstallGate {
    snapshots: watch::Sender<InstallSnapshot>,
    observer: Mutex<Option<oneshot::Sender<()>>>,
}

impl InstallGate {
    fn try_close(&self) -> bool {
        let mut allowed = false;
        self.snapshots.send_if_modified(|snapshot| {
            allowed = snapshot.state != InstallState::Copying;
            allowed
                && snapshot.state != InstallState::Closing
                && snapshot.advance(InstallState::Closing)
        });
        allowed
    }

    fn admit(&self, expected_revision: u32) -> Option<InstallAttempt> {
        self.snapshots
            .send_if_modified(|snapshot| match snapshot.state {
                InstallState::Idle
                | InstallState::Settled {
                    outcome: AppInstallOutcome::Failed,
                } if snapshot.revision == expected_revision => {
                    snapshot.advance(InstallState::Copying)
                }
                _ => false,
            })
            .then(|| InstallAttempt(Some(self.snapshots.clone())))
    }

    fn start(
        &self,
        expected_revision: u32,
        dispatch: impl FnOnce(InstallAttempt),
    ) -> InstallSnapshot {
        if let Some(attempt) = self.admit(expected_revision) {
            dispatch(attempt);
        }
        *self.snapshots.borrow()
    }

    async fn observe(&self, after: Option<u32>) -> InstallSnapshot {
        let mut subscription = self.snapshots.subscribe();
        let (active, superseded) = oneshot::channel();
        let previous = self
            .observer
            .lock()
            .expect("install observer lock")
            .replace(active);
        drop(previous);
        tokio::select! {
            _ = superseded => {},
            _ = nessa_timer::clock::timeout(
                std::time::Duration::from_secs(10),
                subscription.wait_for(|snapshot| Some(snapshot.revision) != after),
            ) => {},
        }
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

    pub(in crate::startup) struct FileInstallReceipt {
        directory: PrivateDirectory,
        attempt: String,
        source: serde_json::Value,
        destination: &'static str,
    }

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub(in crate::startup) enum ReceiptCheckpoint {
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

    #[derive(Clone, Debug)]
    pub(in crate::startup) struct ReceiptFailure {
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
        pub(in crate::startup) fn at(checkpoint: ReceiptCheckpoint, error: &io::Error) -> Self {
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

    impl FileInstallReceipt {
        pub(in crate::startup) fn new(
            root: &Path,
            source: serde_json::Value,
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
                source: &self.source,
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
                FileInstallReceipt::new(&root, source, "/Applications/Nessa.app").unwrap();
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

#[cfg(all(test, unix, not(target_os = "macos")))]
use receipt::ReceiptFailure;
#[cfg(target_os = "macos")]
pub(super) use receipt::{FileInstallReceipt, ReceiptCheckpoint, ReceiptFailure};

#[cfg(unix)]
pub(super) trait InstallReport {
    fn uncertain() -> Self;
    fn outcome(&self) -> AppInstallOutcome;
    fn into_diagnostic(self) -> impl Debug;
}

#[cfg(unix)]
pub(super) trait InstallReceipt<T> {
    fn record(&self, effect: InstallEffect<&T>) -> Result<(), ReceiptFailure>;
    fn attempt(&self) -> &str;
}

#[cfg(unix)]
impl<T: serde::Serialize> InstallReceipt<T> for receipt::FileInstallReceipt {
    fn record(&self, effect: InstallEffect<&T>) -> Result<(), ReceiptFailure> {
        self.record(effect)
    }

    fn attempt(&self) -> &str {
        self.attempt()
    }
}

#[cfg(target_os = "macos")]
impl InstallReport for InstallCopyReport {
    fn uncertain() -> Self {
        Self::uncertain()
    }

    fn outcome(&self) -> AppInstallOutcome {
        match self.result() {
            Ok(()) => AppInstallOutcome::Installed,
            Err(InstallCopyError::Existing) => AppInstallOutcome::Existing,
            Err(InstallCopyError::Failed) => AppInstallOutcome::Failed,
            Err(InstallCopyError::Uncertain) => AppInstallOutcome::Uncertain,
        }
    }

    fn into_diagnostic(self) -> impl Debug {
        self.into_diagnostic()
    }
}

#[cfg(unix)]
type OpenReceipt<T> = dyn Fn() -> Result<Box<dyn InstallReceipt<T>>, ReceiptFailure> + Send + Sync;

#[cfg(unix)]
pub(super) struct InstallOffer<T> {
    open_receipt: Box<OpenReceipt<T>>,
    copy: Box<dyn Fn() -> T + Send + Sync>,
    gate: InstallGate,
}

#[cfg(unix)]
impl<T: InstallReport + 'static> InstallOffer<T> {
    pub(super) fn new(
        open_receipt: impl Fn() -> Result<Box<dyn InstallReceipt<T>>, ReceiptFailure>
            + Send
            + Sync
            + 'static,
        copy: impl Fn() -> T + Send + Sync + 'static,
    ) -> Self {
        Self {
            open_receipt: Box::new(open_receipt),
            copy: Box::new(copy),
            gate: InstallGate::default(),
        }
    }

    pub(super) fn try_close(&self) -> bool {
        self.gate.try_close()
    }

    pub(super) fn start(self: &Arc<Self>, expected_revision: u32) -> InstallSnapshot {
        self.gate.start(expected_revision, |attempt| {
            let offer = self.clone();
            drop(tauri::async_runtime::spawn_blocking(move || {
                attempt.finish(offer.copy())
            }));
        })
    }

    fn copy(&self) -> AppInstallOutcome {
        let receipt = match (self.open_receipt)() {
            Ok(receipt) => receipt,
            Err(error) => {
                tracing::warn!(target: "nessa.install", checkpoint = ?error.checkpoint, source = ?error.source, "private install receipts are unavailable");
                return AppInstallOutcome::Failed;
            }
        };
        copy_with_receipt(
            |effect| receipt.record(effect),
            || (self.copy)(),
            T::uncertain,
            T::outcome,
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
                    report = ?report.map(T::into_diagnostic),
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

    #[cfg(unix)]
    impl InstallReport for AppInstallOutcome {
        fn uncertain() -> Self {
            Self::Uncertain
        }

        fn outcome(&self) -> AppInstallOutcome {
            *self
        }

        fn into_diagnostic(self) -> impl Debug {
            self
        }
    }

    #[cfg(unix)]
    mod admitted {
        use super::receipt::ReceiptCheckpoint;
        use super::*;
        use std::{
            future::{poll_fn, Future},
            pin::pin,
            sync::mpsc,
            task::Poll,
            time::Duration,
        };
        use tauri::async_runtime::block_on;

        #[derive(Clone, Copy, PartialEq, Eq)]
        enum Failure {
            Open,
            Intent,
            Outcome,
            OutcomePanic,
            None,
        }

        struct Receipt {
            failure: Failure,
            events: Arc<Mutex<Vec<&'static str>>>,
        }

        impl InstallReceipt<AppInstallOutcome> for Receipt {
            fn record(
                &self,
                effect: InstallEffect<&AppInstallOutcome>,
            ) -> Result<(), ReceiptFailure> {
                let (label, failure) = match effect {
                    InstallEffect::Intent => ("intent", Failure::Intent),
                    InstallEffect::Settled(AppInstallOutcome::Installed) => {
                        ("outcome", Failure::Outcome)
                    }
                    InstallEffect::Settled(outcome) => panic!("unexpected report: {outcome:?}"),
                };
                self.events.lock().unwrap().push(label);
                assert!(
                    self.failure != Failure::OutcomePanic || failure != Failure::Outcome,
                    "receipt adapter lost its worker after the copy",
                );
                if self.failure == failure {
                    return Err(refused(ReceiptCheckpoint::Publish));
                }
                Ok(())
            }

            fn attempt(&self) -> &str {
                "test-install-attempt"
            }
        }

        fn refused(checkpoint: ReceiptCheckpoint) -> ReceiptFailure {
            ReceiptFailure::at(
                checkpoint,
                &io::Error::from(io::ErrorKind::PermissionDenied),
            )
        }

        #[test]
        fn admitted_worker_publishes_receipt_failures_through_observation() {
            for (failure, outcome, expected) in [
                (Failure::Open, AppInstallOutcome::Failed, &["open"][..]),
                (
                    Failure::Intent,
                    AppInstallOutcome::Failed,
                    &["open", "intent"],
                ),
                (
                    Failure::Outcome,
                    AppInstallOutcome::Uncertain,
                    &["open", "intent", "copy", "outcome"],
                ),
                (
                    Failure::OutcomePanic,
                    AppInstallOutcome::Uncertain,
                    &["open", "intent", "copy", "outcome"],
                ),
                (
                    Failure::None,
                    AppInstallOutcome::Installed,
                    &["open", "intent", "copy", "outcome"],
                ),
            ] {
                let events = Arc::new(Mutex::new(Vec::new()));
                let receipts = Arc::clone(&events);
                let copies = Arc::clone(&events);
                let offer = Arc::new(InstallOffer::new(
                    move || {
                        receipts.lock().unwrap().push("open");
                        if failure == Failure::Open {
                            return Err(refused(ReceiptCheckpoint::OpenDirectory));
                        }
                        Ok(Box::new(Receipt {
                            failure,
                            events: Arc::clone(&receipts),
                        }))
                    },
                    move || {
                        copies.lock().unwrap().push("copy");
                        AppInstallOutcome::Installed
                    },
                ));

                let idle = block_on(offer.observe(None));
                assert_eq!(idle.state, InstallState::Idle);
                offer.start(idle.revision);
                let settled = block_on(offer.observe(Some(idle.revision + 1)));
                assert_eq!(settled.revision, idle.revision + 2);
                assert_eq!(settled.state, InstallState::Settled { outcome });
                assert_eq!(offer.start(idle.revision), settled);
                if outcome != AppInstallOutcome::Failed {
                    assert_eq!(offer.start(settled.revision), settled);
                    assert!(offer.try_close());
                }
                assert_eq!(*events.lock().unwrap(), expected);
                if outcome == AppInstallOutcome::Failed {
                    offer.start(settled.revision);
                    let retried = block_on(offer.observe(Some(settled.revision + 1)));
                    assert_eq!(retried.revision, settled.revision + 2);
                    assert_eq!(retried.state, InstallState::Settled { outcome });
                    assert_eq!(*events.lock().unwrap(), expected.repeat(2));
                }
            }
        }

        #[test]
        fn admitted_slow_copy_refuses_close_until_the_outcome_is_observed() {
            let (entered, copying) = mpsc::channel();
            let (release, waiting) = mpsc::channel();
            let waiting = Mutex::new(waiting);
            let events = Arc::new(Mutex::new(Vec::new()));
            let receipts = Arc::clone(&events);
            let offer = Arc::new(InstallOffer::new(
                move || {
                    Ok(Box::new(Receipt {
                        failure: Failure::None,
                        events: Arc::clone(&receipts),
                    }))
                },
                move || {
                    entered.send(()).unwrap();
                    waiting
                        .lock()
                        .unwrap()
                        .recv_timeout(Duration::from_secs(5))
                        .unwrap();
                    AppInstallOutcome::Installed
                },
            ));
            let idle = block_on(offer.observe(None));
            let admitted = offer.start(idle.revision);
            copying.recv_timeout(Duration::from_secs(5)).unwrap();
            assert_eq!(admitted.state, InstallState::Copying);
            assert_eq!(block_on(offer.observe(Some(idle.revision))), admitted);
            assert_eq!(block_on(offer.observe(None)), admitted);
            assert!(!offer.try_close());
            assert_eq!(offer.start(idle.revision), admitted);
            assert_eq!(*events.lock().unwrap(), ["intent"]);
            release.send(()).unwrap();
            let settled = block_on(offer.observe(Some(admitted.revision)));
            assert_eq!(
                settled.state,
                InstallState::Settled {
                    outcome: AppInstallOutcome::Installed
                }
            );
            assert_eq!(*events.lock().unwrap(), ["intent", "outcome"]);
            assert!(offer.try_close());
        }

        #[test]
        fn admitted_offer_does_not_open_receipts_if_close_wins() {
            let offer = Arc::new(InstallOffer::<AppInstallOutcome>::new(
                || panic!("receipt opened after close"),
                || panic!("copy attempted after close"),
            ));
            let idle = block_on(offer.observe(None));
            assert!(offer.try_close());
            let late = offer.start(idle.revision);
            assert_eq!(late.state, InstallState::Closing);
            assert_eq!(block_on(offer.observe(None)), late);
        }

        #[test]
        fn a_fresh_read_wakes_the_superseded_native_wait_at_the_same_revision() {
            let offer = InstallOffer::<AppInstallOutcome>::new(
                || panic!("observation must not open receipts"),
                || panic!("observation must not copy"),
            );
            block_on(async {
                let idle = offer.observe(None).await;
                let mut older = pin!(offer.observe(Some(idle.revision)));
                poll_fn(|context| {
                    assert!(older.as_mut().poll(context).is_pending());
                    Poll::Ready(())
                })
                .await;
                assert_eq!(offer.observe(None).await, idle);
                let superseded = nessa_timer::clock::timeout(Duration::from_secs(1), older)
                    .await
                    .expect(
                        "replacement must release the old read without waiting for a heartbeat",
                    );
                assert_eq!(superseded, idle);
            });
        }
    }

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
            assert_eq!(gate.snapshots.borrow().state, InstallState::Copying);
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
            gate.snapshots.borrow().state,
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

    #[cfg(unix)]
    #[test]
    fn the_admitted_file_receipt_retains_target_initiator_and_outcome() {
        use tauri::async_runtime::block_on;
        let fixture = tempfile::tempdir_in(env!("CARGO_MANIFEST_DIR")).unwrap();
        let root = fixture.path().canonicalize().unwrap().join("private");
        let source = serde_json::json!({"executable": "/Volumes/Nessa/Nessa.app/Contents/MacOS/nessa-app", "device": 2, "inode": 3});
        let destination = "/Applications/Nessa.app";
        let receipt_root = root.clone();
        let receipt_source = source.clone();
        let offer = Arc::new(InstallOffer::new(
            move || {
                let receipt = receipt::FileInstallReceipt::new(
                    &receipt_root,
                    receipt_source.clone(),
                    destination,
                )?;
                Ok(Box::new(receipt))
            },
            || AppInstallOutcome::Installed,
        ));
        let idle = block_on(offer.observe(None));
        offer.start(idle.revision);
        let settled = block_on(offer.observe(Some(idle.revision + 1)));
        assert_eq!(
            settled.state,
            InstallState::Settled {
                outcome: AppInstallOutcome::Installed
            }
        );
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
