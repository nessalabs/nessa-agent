//! What a host is asked while its turn is submitted.

use std::future::Future;
use std::pin::Pin;

/// Told once that a queued turn was admitted, before its runner can publish.
///
/// The scheduler lock is held. The notice returns without waiting and without
/// calling back into the agent; a call that takes the scheduler lock again
/// deadlocks the admission. A panic fails that admission task. A recovered
/// retry of the same submission does not call it, and neither does
/// `Agent::steer`.
pub trait AdmissionNotice: Send + Sync {
    /// The turn is queued and its runner has not been started.
    fn admitted(&self);
}

/// Host decision after a steered turn's input is saved and before the
/// provider is asked to inject it, or before it is queued when it cannot
/// join the running turn.
///
/// The SDK calls [`AfterSaveCheck::after_save`] once, still holding its
/// scheduler lock. `Err` settles the saved attempt and does not inject or
/// queue it. `Ok(())` may keep a permit until
/// [`AfterSaveCheck::provider_operation_started`], which runs once the
/// provider operation has started and before the SDK waits for that
/// operation's response, and also when the SDK will not inject. A panic
/// from the check is the scheduling task's panic. Dropping the submitter
/// before `steer` runs drops the check without calling it; the check owns
/// whatever it must release on drop.
pub trait AfterSaveCheck: Send + Sync {
    /// Whether the saved turn may still be injected or queued.
    ///
    /// `Ok(())` continues. [`AfterSaveRefusal::Refused`] and
    /// [`AfterSaveRefusal::Unavailable`] both leave the provider uncalled;
    /// the first is the host's refusal, the second is the host being unable
    /// to decide. A permit kept for the provider call stays with the check
    /// until [`Self::provider_operation_started`].
    fn after_save<'a>(
        &'a self,
    ) -> Pin<Box<dyn Future<Output = Result<(), AfterSaveRefusal>> + Send + 'a>>;

    /// The provider operation has started, or the SDK will not inject.
    ///
    /// Release whatever [`Self::after_save`] kept so a later change can
    /// commit. Called before the SDK waits for the provider's response, and
    /// on the paths that queue or refuse instead of injecting. A provider
    /// operation that panics before it calls this is still released, before
    /// the SDK waits for that session's cleanup. A close that lands after
    /// the save check and before that provider future is polled releases it
    /// too, before the SDK settles the refusal. A second call releases
    /// nothing. A check that kept nothing does nothing.
    fn provider_operation_started(&self) {}
}

/// Why [`AfterSaveCheck`] declined to start a turn that was already saved.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AfterSaveRefusal {
    /// The host refuses to start this saved turn. Nothing is injected or queued.
    Refused,
    /// The host could not decide. Nothing is injected or queued.
    Unavailable,
}
