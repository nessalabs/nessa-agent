use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::mpsc::{self, RecvTimeoutError};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use nessa_timer::clock;
use objc2_web_kit::WKWebView;
use tauri::WebviewWindow;

use super::{finalize, take_cleanup, Cleanup, Installation, Result, INSTALLED, LIMIT};

#[derive(Debug, PartialEq, Eq)]
pub(super) enum Failure {
    Expired,
    WaitExpired,
    Panicked,
    Refused(String),
}

impl Failure {
    fn reason(self) -> String {
        match self {
            Self::Expired => "native dispatch expired before main-thread admission".into(),
            Self::WaitExpired => "worker timed out waiting for native dispatch".into(),
            Self::Panicked => "native dispatch action panicked".into(),
            Self::Refused(reason) => reason,
        }
    }
}

pub(super) struct Pending<T> {
    admission: Arc<Admission>,
    pub(super) reply: mpsc::Receiver<std::result::Result<T, Failure>>,
}

enum Claim {
    Queued,
    Admitted,
    Cancelled,
}

struct Admission {
    deadline: Instant,
    claim: Mutex<Claim>,
}

impl Admission {
    fn enter(&self) -> std::result::Result<(), Failure> {
        let mut claim = self
            .claim
            .lock()
            .map_err(|_| Failure::Refused("native dispatch admission lock poisoned".into()))?;
        if !matches!(*claim, Claim::Queued) || clock::os::now() >= self.deadline {
            return Err(Failure::Expired);
        }
        *claim = Claim::Admitted;
        Ok(())
    }

    fn cancel_wait(&self) {
        if let Ok(mut claim) = self.claim.lock() {
            if matches!(*claim, Claim::Queued) {
                *claim = Claim::Cancelled;
            }
        }
    }
}

pub(super) fn remaining(deadline: Instant) -> Duration {
    deadline.saturating_duration_since(clock::os::now())
}

fn post<T: Send + 'static>(
    window: &WebviewWindow,
    limit: Duration,
    before_claim: impl FnOnce() -> Result<()> + Send + 'static,
    action: impl FnOnce(&WKWebView) -> std::result::Result<T, Failure> + Send + 'static,
) -> Result<Pending<T>> {
    let admission = Arc::new(Admission {
        deadline: clock::os::now() + limit,
        claim: Mutex::new(Claim::Queued),
    });
    let main_admission = admission.clone();
    let (tx, reply) = mpsc::sync_channel(1);
    window
        .with_webview(move |platform| {
            let result = unsafe { platform.inner().cast::<WKWebView>().as_ref() }
                .ok_or_else(|| Failure::Refused("missing WKWebView".into()))
                .and_then(|view| {
                    before_claim().map_err(Failure::Refused)?;
                    main_admission.enter()?;
                    action(view)
                });
            let _ = tx.send(result);
        })
        .map_err(|error| error.to_string())?;
    Ok(Pending { admission, reply })
}

pub(super) fn post_action<T: Send + 'static>(
    window: &WebviewWindow,
    limit: Duration,
    before_claim: impl FnOnce() -> Result<()> + Send + 'static,
    action: impl FnOnce(&WKWebView) -> Result<T> + Send + 'static,
) -> Result<Pending<T>> {
    post(window, limit, before_claim, move |view| {
        if INSTALLED.with_borrow(|slot| matches!(slot, Installation::Stopped(_))) {
            return Err(Failure::Refused("native fixture already stopped".into()));
        }
        match catch_unwind(AssertUnwindSafe(|| action(view))) {
            Ok(outcome) => outcome.map_err(Failure::Refused),
            Err(_) => {
                finalize(view);
                Err(Failure::Panicked)
            }
        }
    })
}

impl<T> Pending<T> {
    pub(super) fn receive(&self) -> std::result::Result<T, Failure> {
        match self.reply.recv_timeout(remaining(self.admission.deadline)) {
            Ok(result) => result,
            Err(RecvTimeoutError::Timeout) => {
                self.admission.cancel_wait();
                Err(Failure::WaitExpired)
            }
            Err(error) => Err(Failure::Refused(format!("native dispatch reply: {error}"))),
        }
    }
}

pub(super) fn on_view<T: Send + 'static>(
    window: &WebviewWindow,
    action: impl FnOnce(&WKWebView) -> Result<T> + Send + 'static,
) -> Result<T> {
    post_action(window, LIMIT, || Ok(()), action)?
        .receive()
        .map_err(Failure::reason)
}

pub(super) fn finish(window: &WebviewWindow) -> Result<Cleanup> {
    post(
        window,
        LIMIT,
        || Ok(()),
        |view| take_cleanup(view).map_err(Failure::Refused),
    )?
    .receive()
    .map_err(Failure::reason)
}
