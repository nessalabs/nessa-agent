//! The system's notifications, as a port.

use crate::domain::{Notice, NoticeAccess, NoticeId};

/// The system's notifications. Every call may block on the system, so
/// callers run them off the window thread.
pub trait NoticeCenter: Send + Sync {
    fn access(&self) -> NoticeAccess;
    /// Ask the person to allow notices, where the system asks. Answers what
    /// they chose, or what was already decided.
    fn ask(&self) -> NoticeAccess;
    /// Post a notice, or replace the one up with its id. `Err` when the
    /// system did not take it.
    fn post(&self, notice: &Notice) -> Result<(), String>;
    /// Take a notice back. `Err` when it may still be up.
    fn withdraw(&self, id: &NoticeId) -> Result<(), String>;
    /// Take back every notice this process left, including a previous run's
    /// where the system can find them. `Err` when one may still be up; it is
    /// tried again on the next call.
    fn withdraw_all(&self) -> Result<(), String>;
}

/// Where a click on a notice goes: it is handed the notice's target, on
/// whatever thread the system calls back on.
pub trait NoticeOpened: Send + Sync {
    fn opened(&self, target: &str);
}

/// A host with no notices: nothing is shown and nothing is asked.
pub struct NoNoticeCenter;

impl NoticeCenter for NoNoticeCenter {
    fn access(&self) -> NoticeAccess {
        NoticeAccess::Unsupported
    }
    fn ask(&self) -> NoticeAccess {
        NoticeAccess::Unsupported
    }
    fn post(&self, _notice: &Notice) -> Result<(), String> {
        Err("this host shows no notices".to_owned())
    }
    fn withdraw(&self, _id: &NoticeId) -> Result<(), String> {
        Ok(())
    }
    fn withdraw_all(&self) -> Result<(), String> {
        Ok(())
    }
}
