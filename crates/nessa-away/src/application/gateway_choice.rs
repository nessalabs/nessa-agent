use super::{
    aways::now_ms,
    ports::{AwayAudit, SavedChoice},
};
use crate::domain::{AwayError, AwayEvent};
use std::sync::{Arc, Mutex, PoisonError};

const EVERY_CHAT: &str = "*";
const HERE: &str = "here";

struct Words {
    changed: &'static str,
    on: &'static str,
    off: &'static str,
}

const SHARES_DISK_SPACE: Words = Words {
    changed: "disk_sharing_changed",
    on: "shares disk space",
    off: "keeps files apart",
};

const CLEARS_UP: Words = Words {
    changed: "clearing_up_changed",
    on: "clears up old worktrees",
    off: "leaves old worktrees",
};

pub struct GatewayChoice {
    words: Words,
    saved: Arc<dyn SavedChoice>,
    audit: Arc<dyn AwayAudit>,
    changing: Mutex<()>,
}

impl GatewayChoice {
    fn new(words: Words, saved: Arc<dyn SavedChoice>, audit: Arc<dyn AwayAudit>) -> Self {
        Self {
            words,
            saved,
            audit,
            changing: Mutex::default(),
        }
    }

    pub fn shares_disk_space(saved: Arc<dyn SavedChoice>, audit: Arc<dyn AwayAudit>) -> Self {
        Self::new(SHARES_DISK_SPACE, saved, audit)
    }

    pub fn clears_up(saved: Arc<dyn SavedChoice>, audit: Arc<dyn AwayAudit>) -> Self {
        Self::new(CLEARS_UP, saved, audit)
    }

    pub fn is_on(&self) -> Result<bool, AwayError> {
        Ok(self.saved.read()?.unwrap_or(true))
    }

    pub(super) fn is_on_now(&self) -> bool {
        self.is_on().unwrap_or_else(|error| {
            let choice = self.words.on;
            tracing::warn!(%error, choice, "a choice can't be read, so it counts as off");
            false
        })
    }

    fn said(&self, is_on: bool) -> &'static str {
        if is_on {
            self.words.on
        } else {
            self.words.off
        }
    }

    fn said_now(&self) -> &'static str {
        self.is_on()
            .map_or("can't be read", |is_on| self.said(is_on))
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
            action: self.words.changed.into(),
            before: self.said_now().into(),
            after: self.said(is_on).into(),
            cause: "asked".into(),
            failure: None,
            initiator: who.to_owned(),
        };
        self.audit.record(&event)?;
        self.saved.save(is_on).inspect_err(|error| {
            event.after = self.said_now().into();
            event.failure = Some(error.to_string().into());
            if let Err(error) = self.audit.record(&event) {
                tracing::warn!(%error, "a change that could not be saved is written down as made");
            }
        })
    }
}
