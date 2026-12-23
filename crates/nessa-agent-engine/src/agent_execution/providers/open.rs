#![deny(missing_docs)]

use super::{CleanupFuture, CleanupReport, OpenedProviderSession, SessionCloseRequest};
use crate::agent_execution::agents::AgentError;
use crate::agent_execution::caller_wake::{contain_caller_wake, CallerWaiter};
use crate::agent_execution::sessions::MessageCommitClock;
use nessa_agent_domain::agent_execution::sessions::{ExecutionSessionId, SessionId};
use std::{error::Error, fmt, future::Future, pin::Pin, sync::Arc};
use tokio::sync::watch;

/// One provider attachment request and its generation-bound startup control.
///
/// The SDK retains and polls the open future until it completes. A stop request
/// asks the provider to finish through its existing cleanup owner; it never
/// transfers resource ownership to this value or permits abandoning the future.
///
/// When a session manager opens the attachment, the request carries that
/// session's clock and the queue stamps a report from it. An open that names
/// no clock uses the runtime process timeline.
pub struct ProviderOpenRequest {
    session: Option<SessionId>,
    restore: Option<ExecutionSessionId>,
    control: ProviderOpenControl,
    arrival_clock: Option<Arc<dyn MessageCommitClock>>,
}
impl ProviderOpenRequest {
    #[doc(hidden)]
    pub fn new(
        session: SessionId,
        restore: Option<ExecutionSessionId>,
        control: ProviderOpenControl,
    ) -> Self {
        let control = ProviderOpenControl {
            session: Some(session.clone()),
            ..control
        };
        Self {
            session: Some(session),
            restore,
            control,
            arrival_clock: None,
        }
    }

    /// Stamp this open's queued reports from `clock`, the session's own clock.
    pub(crate) fn with_arrival_clock(mut self, clock: Arc<dyn MessageCommitClock>) -> Self {
        self.arrival_clock = Some(clock);
        self
    }

    /// The session clock for queue stamps, when this open names one.
    #[doc(hidden)]
    pub fn arrival_clock(&self) -> Option<Arc<dyn MessageCommitClock>> {
        self.arrival_clock.clone()
    }

    /// Construct a direct adapter request without lifecycle startup control.
    ///
    /// This is for callers that own the provider operation directly rather than
    /// through [`Agent`](crate::agent_execution::agents::Agent).
    /// It exposes no stop sender; [`ProviderOpenControl::wait`] returns `None`
    /// and the provider continues its normally bounded open operation. It
    /// names no SDK session, so nothing keyed by one is granted for it.
    pub fn without_startup_control(restore: Option<ExecutionSessionId>) -> Self {
        let (sender, receiver) = watch::channel(None);
        drop(sender);
        Self {
            session: None,
            restore,
            control: ProviderOpenControl::new(receiver),
            arrival_clock: None,
        }
    }

    /// The SDK session this open is for, when the request names one.
    ///
    /// Recorded on this process start's hooks audit. It does not choose the
    /// hooks setting: each process start reads the current switch.
    pub fn session_key(&self) -> Option<&str> {
        self.session.as_ref().map(|session| session.as_str())
    }

    /// Whether this open restores a saved provider context.
    pub fn restores(&self) -> bool {
        self.restore.is_some()
    }

    /// Split the request into the SDK session it opens for (when it names
    /// one), the requested restoration identity, and startup stop observation.
    ///
    /// Providers must keep polling their open operation after a stop is observed
    /// and return its actual cleanup result through [`ProviderOpenError`].
    pub fn into_parts(
        self,
    ) -> (
        Option<SessionId>,
        Option<ExecutionSessionId>,
        ProviderOpenControl,
    ) {
        (self.session, self.restore, self.control)
    }
}

/// Read-only control for stopping one exact provider startup generation.
///
/// [`Self::wait`] returns the lifecycle's first stop cause. `None` means the
/// lifecycle owner disappeared without requesting a stop; providers should then
/// disable this signal branch and continue their normally bounded open operation.
pub struct ProviderOpenControl {
    /// The SDK session being opened, for diagnostics; `None` until a request
    /// names one.
    session: Option<SessionId>,
    receiver: watch::Receiver<Option<SessionCloseRequest>>,
}
impl ProviderOpenControl {
    #[doc(hidden)]
    pub fn new(receiver: watch::Receiver<Option<SessionCloseRequest>>) -> Self {
        Self {
            session: None,
            receiver,
        }
    }

    /// Watch the same generation's stop from a second open of that generation.
    pub(crate) fn same_generation(&self) -> Self {
        Self {
            session: self.session.clone(),
            receiver: self.receiver.clone(),
        }
    }

    /// Return a stop already published for this generation, if any.
    pub fn requested(&self) -> Option<SessionCloseRequest> {
        self.receiver.borrow().clone()
    }

    /// Wait for this generation's first stop request or for its owner to vanish.
    ///
    /// The stop is published by the Agent's close. A panic raised by the
    /// polling task's `Waker` is logged and loses that one wake; it does not
    /// interrupt the close. See "Caller wakers" in
    /// docs/agent_execution/lifecycle.md.
    pub async fn wait(&mut self) -> Option<SessionCloseRequest> {
        let waiter = CallerWaiter::ProviderOpenStop(self.session.clone());
        contain_caller_wake(waiter, async {
            if let Some(request) = self.requested() {
                return Some(request);
            }
            loop {
                if self.receiver.changed().await.is_err() {
                    return self.requested();
                }
                if let Some(request) = self.requested() {
                    return Some(request);
                }
            }
        })
        .await
    }
}

/// Owned resources left by a failed provider attachment, without a session identity.
/// Keep this handle until cleanup is confirmed. Dropping a retry future must not
/// release the resources; a later call resumes cleanup of the same attachment.
pub trait ProviderCleanup: Send + Sync {
    /// Retry termination and confirm resource release, or retain ownership on error.
    /// Successful repeated calls return the previously confirmed outcome.
    fn retry_cleanup(&self) -> CleanupFuture<'_>;
}

/// Failed attachment plus any resources whose termination remains unconfirmed.
/// This error is an ownership boundary, not a serializable execution result.
/// The resource variant is authoritative; diagnostic causes never classify ownership.
/// ```compile_fail
/// use nessa_agent_engine::agent_execution::{agents::AgentError, providers::ProviderOpenError};
/// let invalid = ProviderOpenError { cause: AgentError::CleanupUncertain, cleanup: None };
/// ```
pub struct ProviderOpenError {
    cause: AgentError,
    cleanup: Box<FailedOpenCleanup>,
    cause_source: FailedOpenCauseSource,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[doc(hidden)]
pub enum FailedOpenCauseSource {
    Independent,
    CleanupReport,
}
#[doc(hidden)]
pub enum FailedOpenCleanup {
    NotStarted,
    Completed(CleanupReport),
    Retained {
        report: CleanupReport,
        owner: Arc<dyn ProviderCleanup>,
    },
}
impl ProviderOpenError {
    /// Report `cause` only when no attachment resources remain owned or live.
    ///
    /// The adapter remains responsible for this ownership claim. Causes
    /// describe diagnostics only. Use [`Self::with_cleanup`] whenever actual owned
    /// resources remain, regardless of the diagnostic variant.
    pub fn no_resources(cause: AgentError) -> Self {
        let cause = cause.bounded();
        Self {
            cause,
            cleanup: Box::new(FailedOpenCleanup::NotStarted),
            cause_source: FailedOpenCauseSource::Independent,
        }
    }

    /// Transfer unfinished attachment ownership together with its opening `cause`.
    ///
    /// `cleanup` must own the actual resources and support retrying their cleanup.
    /// The SDK retains the session's exclusive storage lease until that handle
    /// confirms cleanup, even when initialization's caller disappears. Any cause
    /// may accompany retained resources; it need not itself describe cleanup.
    pub fn with_cleanup(cause: AgentError, cleanup: Arc<dyn ProviderCleanup>) -> Self {
        Self {
            cause: cause.bounded(),
            cleanup: Box::new(FailedOpenCleanup::Retained {
                report: CleanupReport::unconfirmed(AgentError::CleanupUncertain),
                owner: cleanup,
            }),
            cause_source: FailedOpenCauseSource::Independent,
        }
    }

    #[doc(hidden)]
    pub fn with_cleanup_report(
        cause: AgentError,
        report: CleanupReport,
        cleanup: Option<Arc<dyn ProviderCleanup>>,
    ) -> Self {
        let reported_cause = report.clone().into_result().err();
        let cause_source = if reported_cause.is_some() {
            FailedOpenCauseSource::CleanupReport
        } else {
            FailedOpenCauseSource::Independent
        };
        let cause = reported_cause.unwrap_or(cause).bounded();
        let cleanup = match (report.is_confirmed(), cleanup) {
            (true, None) => FailedOpenCleanup::Completed(report),
            (false, Some(owner)) => FailedOpenCleanup::Retained { report, owner },
            _ => panic!("provider open cleanup evidence contradicts resource ownership"),
        };
        Self {
            cause,
            cleanup: Box::new(cleanup),
            cause_source,
        }
    }

    /// Original bounded opening failure, including cleanup and audit evidence.
    pub fn cause(&self) -> &AgentError {
        &self.cause
    }

    /// Borrow the owned cleanup handle, if resources still require supervision.
    /// Its presence is an ownership claim, not proof that a retry will succeed.
    pub fn cleanup(&self) -> Option<&Arc<dyn ProviderCleanup>> {
        match self.cleanup.as_ref() {
            FailedOpenCleanup::Retained { owner, .. } => Some(owner),
            FailedOpenCleanup::NotStarted | FailedOpenCleanup::Completed(_) => None,
        }
    }

    #[doc(hidden)]
    pub fn into_parts(self) -> (AgentError, FailedOpenCleanup, FailedOpenCauseSource) {
        (self.cause, *self.cleanup, self.cause_source)
    }
}
impl fmt::Debug for ProviderOpenError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ProviderOpenError")
            .field("cause", &self.cause)
            .field(
                "cleanup_report",
                &match self.cleanup.as_ref() {
                    FailedOpenCleanup::NotStarted => None,
                    FailedOpenCleanup::Completed(report)
                    | FailedOpenCleanup::Retained { report, .. } => Some(report),
                },
            )
            .field(
                "cleanup_pending",
                &matches!(self.cleanup.as_ref(), FailedOpenCleanup::Retained { .. }),
            )
            .finish()
    }
}
impl fmt::Display for ProviderOpenError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.cause.fmt(f)
    }
}
impl Error for ProviderOpenError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        Some(&self.cause)
    }
}

/// Attachment future whose error retains ownership of unfinished cleanup.
///
/// Agent retains and polls this future after startup receives a stop request.
/// Provider implementations must therefore finish through their normal cleanup
/// owner and must not rely on the future being dropped for resource release.
pub type ProviderOpenFuture<'a> =
    Pin<Box<dyn Future<Output = Result<OpenedProviderSession, ProviderOpenError>> + Send + 'a>>;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::agent_execution::permissions::ActionContext;

    fn close(request_id: &str) -> SessionCloseRequest {
        SessionCloseRequest::Explicit(
            ActionContext::new("caller", "startup-control", request_id).unwrap(),
        )
    }

    #[tokio::test]
    async fn sender_loss_preserves_a_published_first_request() {
        let (sender, receiver) = watch::channel(None);
        let mut control = ProviderOpenControl::new(receiver);
        let first = close("first");
        sender.send_replace(Some(first.clone()));
        sender.send_if_modified(|current| {
            if current.is_none() {
                *current = Some(close("second"));
                true
            } else {
                false
            }
        });
        drop(sender);

        assert_eq!(control.requested(), Some(first.clone()));
        assert_eq!(control.wait().await, Some(first));
    }

    #[tokio::test]
    async fn no_control_sender_disables_wait_without_inventing_a_cause() {
        let (session, _, mut control) =
            ProviderOpenRequest::without_startup_control(None).into_parts();
        assert_eq!(session, None);
        assert_eq!(control.requested(), None);
        assert_eq!(control.wait().await, None);
    }
}
