use super::{
    aways::now_ms,
    ports::{AwayAudit, SharingChoice},
};
use crate::domain::{AwayError, AwayEvent};
use std::sync::{Arc, Mutex, PoisonError};

const EVERY_CHAT: &str = "*";
const HERE: &str = "here";

pub struct DiskSharing {
    choice: Arc<dyn SharingChoice>,
    audit: Arc<dyn AwayAudit>,
    changing: Mutex<()>,
}

fn said(is_on: bool) -> &'static str {
    if is_on {
        "shares disk space"
    } else {
        "keeps files apart"
    }
}

impl DiskSharing {
    pub fn new(choice: Arc<dyn SharingChoice>, audit: Arc<dyn AwayAudit>) -> Self {
        Self {
            choice,
            audit,
            changing: Mutex::default(),
        }
    }

    pub fn is_on(&self) -> Result<bool, AwayError> {
        Ok(self.choice.read()?.unwrap_or(true))
    }

    pub(super) fn is_on_now(&self) -> bool {
        self.is_on().unwrap_or_else(|error| {
            tracing::warn!(%error, "whether worktrees share disk space can't be read, so this one doesn't");
            false
        })
    }

    fn said_now(&self) -> &'static str {
        self.is_on().map_or("can't be read", said)
    }

    pub fn change(&self, is_on: bool, who: &str) -> Result<(), AwayError> {
        let _alone = self.changing.lock().unwrap_or_else(PoisonError::into_inner);
        if self.is_on() == Ok(is_on) {
            return Ok(());
        }
        let mut event = AwayEvent {
            at_ms: now_ms(),
            thread: EVERY_CHAT.into(),
            machine: HERE.into(),
            action: "disk_sharing_changed".into(),
            before: self.said_now().into(),
            after: said(is_on).into(),
            cause: "asked".into(),
            failure: None,
            initiator: who.to_owned(),
        };
        self.audit.record(&event)?;
        self.choice.save(is_on).inspect_err(|error| {
            event.after = self.said_now().into();
            event.failure = Some(error.to_string().into());
            if let Err(error) = self.audit.record(&event) {
                tracing::warn!(%error, "a change that could not be saved is written down as made");
            }
        })
    }
}
