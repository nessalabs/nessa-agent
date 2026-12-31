use super::{readable, removed::Asked, NotCleared, OwnCopies, NESSA};
use crate::{
    application::{aways::now_ms, GatewayChoice},
    domain::{AwayError, OwnCopy},
};
use std::{path::Path, sync::Arc};

pub const QUIET_FOR_MS: u64 = 7 * 24 * 60 * 60 * 1000;

const BY_ITSELF: Asked<'static> = Asked {
    cause: "its chat was deleted, and nothing in it changed for a week",
    who: NESSA,
};

impl OwnCopies {
    pub fn bind_clearing_up(&self, choice: Arc<GatewayChoice>) {
        let _ = self.clears_up.set(choice);
    }

    fn may_clear_up(&self) -> bool {
        self.clears_up
            .get()
            .is_some_and(|choice| choice.is_on_now())
    }

    pub(super) fn when_kept_go(&self) -> impl Fn(&OwnCopy) -> Option<u64> {
        let (may, now) = (self.may_clear_up(), now_ms());
        move |kept| {
            let since = kept.quiet_since_ms.filter(|_| may)?;
            Some(since.saturating_add(QUIET_FOR_MS).max(now))
        }
    }

    fn counts_from(&self, kept: OwnCopy, since: u64) -> Result<(), AwayError> {
        self.records.keep(&OwnCopy {
            quiet_since_ms: Some(since),
            ..kept
        })
    }

    pub(super) async fn clears_when_old(
        &self,
        kept: OwnCopy,
        is_first: bool,
    ) -> Result<bool, AwayError> {
        let now = now_ms();
        let Some(since) = kept.quiet_since_ms.filter(|since| *since <= now) else {
            self.counts_from(kept, now)?;
            return Ok(false);
        };
        if !is_first || now - since < QUIET_FOR_MS || !self.may_clear_up() {
            return Ok(false);
        }
        let place = self.place_of(&kept).await?;
        match self.last_change_unless_used(&kept, &place).await {
            Ok(None) => self.counts_from(kept, now)?,
            Ok(Some(changed)) if now.saturating_sub(changed) < QUIET_FOR_MS => {
                self.counts_from(kept, changed.min(now))?;
            }
            Ok(_) if !self.may_clear_up() => {}
            Ok(Some(changed)) => self.clears_now(&kept, changed).await?,
            Err(error) => {
                self.did_not_clear(&kept.chat, &NotCleared::Failed(error))?;
            }
        }
        Ok(true)
    }

    async fn last_change_unless_used(
        &self,
        kept: &OwnCopy,
        place: &Path,
    ) -> Result<Option<u64>, AwayError> {
        let chats = self.chats.get().ok_or(AwayError::AtWork)?;
        let mut used = chats.folders_used().await?;
        let copies = readable(Ok(self.records.all()?), "own copies");
        let others = readable(Ok(self.records.all_kept()?), "kept copies");
        for copy in copies.into_iter().chain(others) {
            if copy.chat != kept.chat {
                used.push(copy.project);
                used.extend(copy.begun_in);
            }
        }
        if self.worktrees.has_one_of(&kept.folder, used).await? {
            return Ok(None);
        }
        self.worktrees.last_change_ms(place).await.map(Some)
    }

    pub(super) async fn is_still_old(
        &self,
        kept: &OwnCopy,
        place: &Path,
        last_change: Option<u64>,
    ) -> Result<(), NotCleared> {
        if last_change.is_none() || self.last_change_unless_used(kept, place).await? == last_change
        {
            return Ok(());
        }
        let why = "something used it while it was being removed";
        Err(AwayError::Stays(why.into()).into())
    }

    async fn clears_now(&self, kept: &OwnCopy, last_change: u64) -> Result<(), AwayError> {
        match self.clears_away(kept, BY_ITSELF, Some(last_change)).await {
            Ok(()) => Ok(()),
            Err(why) => self.did_not_clear(&kept.chat, &why),
        }
    }

    fn did_not_clear(&self, chat: &str, why: &NotCleared) -> Result<(), AwayError> {
        if let Some(kept) = self.records.read_kept(chat)? {
            self.counts_from(kept, now_ms())?;
        }
        self.note_not_cleared(chat, why, BY_ITSELF)
    }
}
