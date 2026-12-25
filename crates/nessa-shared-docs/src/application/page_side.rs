use super::locked::{digest_of, open, Bytes, Cover};
use super::ports::{Answer, KeyProblem, NewContent, ServiceProblem, SharedDocPorts};
use crate::domain::{after_refusal, key_for_room, PageLock, Rest, Then};
use nessa_account_key::application::KeySecret;
use nessa_cloud_contract::{
    KeyRef, LiveContent, LivePage, Mode, PageRole, Refusal, RoomKeyRequest, SavedContent,
    UploadedContent,
};
use nessa_cloud_sealing::random_id;
use nessa_shared_docs_core::switch::{next_step, Page as SwitchPage, Step};
use nessa_telemetry::{Fact, Run};
use std::future::Future;

const MOST_KEYS_KEPT: usize = 8;

pub(super) type Kept<T> = Result<T, Then>;

impl From<ServiceProblem> for Then {
    fn from(problem: ServiceProblem) -> Self {
        match problem {
            ServiceProblem::Unavailable | ServiceProblem::Malformed => Self::AGAIN,
            ServiceProblem::SignInRequired => Self::SignIn,
            ServiceProblem::Refused(refusal) => after_refusal(&refusal),
        }
    }
}

impl From<KeyProblem> for Then {
    fn from(problem: KeyProblem) -> Self {
        match problem {
            KeyProblem::Later | KeyProblem::NotFound => Self::AGAIN,
            KeyProblem::PersonChanged | KeyProblem::Refused => Self::Rest(Rest::NotAllowed),
        }
    }
}

pub(super) fn is_not_found<T>(answer: &Answer<T>) -> bool {
    matches!(answer, Err(ServiceProblem::Refused(refusal)) if matches!(**refusal, Refusal::NotFound { .. }))
}

pub(super) struct PageSide {
    ports: SharedDocPorts,
    page: String,
    lock: PageLock,
    was_public: bool,
    keys: Vec<KeySecret>,
}

impl PageSide {
    pub(super) fn new(ports: SharedDocPorts, page: &str, lock: PageLock, was_public: bool) -> Self {
        Self {
            ports,
            page: page.to_owned(),
            lock,
            was_public,
            keys: Vec::new(),
        }
    }

    pub(super) fn request(&self) -> Kept<String> {
        random_id(&*self.ports.entropy, "request_").map_err(|_| Then::AGAIN)
    }

    pub(super) async fn page(&self) -> Kept<LivePage> {
        let page = self.ports.live.page(&self.page).await?;
        if page.role != Some(PageRole::Owner) || page.mode != self.lock.mode() {
            return Err(Then::Rest(Rest::NotAllowed));
        }
        Ok(page)
    }

    pub(super) const fn may_be(&self, mode: Mode) -> bool {
        self.was_public || matches!(mode, Mode::Private)
    }

    pub(super) async fn secret(&mut self, key: &KeyRef) -> Kept<KeySecret> {
        if let Some(known) = self.keys.iter().find(|known| known.key == *key) {
            return Ok(known.clone());
        }
        let opened = self.ports.keys.open(key).await?;
        if self.keys.len() >= MOST_KEYS_KEPT {
            self.keys.remove(0);
        }
        self.keys.push(opened.clone());
        Ok(opened)
    }

    pub(super) async fn room_key(
        &mut self,
        room: &str,
        key: Option<&KeyRef>,
    ) -> Kept<Option<KeySecret>> {
        match key {
            None if self.lock == PageLock::Open => Ok(None),
            Some(key) if self.lock.takes(&self.page, room, &key.key) => {
                self.secret(key).await.map(Some)
            }
            _ => Err(Then::Rest(Rest::NotAllowed)),
        }
    }

    pub(super) async fn next(&self, page: &LivePage, was_read: bool) -> Kept<Step> {
        Ok(next_step(SwitchPage {
            is_private: self.lock.mode() == Mode::Private,
            has_key: self.has_newest_key(page, was_read).await?,
            waits: page.waits_for_content == Some(true),
            was_read,
        }))
    }

    async fn has_newest_key(&self, page: &LivePage, was_read: bool) -> Kept<bool> {
        let Some(key) = &page.key else {
            return Ok(false);
        };
        let wants_reading = page.waits_for_content == Some(true) && !was_read;
        if wants_reading || self.lock != PageLock::RoomKey {
            return Ok(true);
        }
        let newest = self.ports.keys.key_for(&key_for_room(&page.room)).await?;
        Ok(key.key != newest.key.key || key.version >= newest.key.version)
    }

    pub(super) async fn set_key(&self, page: &LivePage) -> Kept<LivePage> {
        if self.lock != PageLock::RoomKey {
            return Err(Then::Rest(Rest::NotAllowed));
        }
        let key = self.ports.keys.key_for(&key_for_room(&page.room)).await?;
        let request = RoomKeyRequest {
            request_id: self.request()?,
            revision: page.revision,
            key: key.key,
        };
        let changed = self.ports.live.set_key(&page.room, &request).await?;
        if changed.key.as_ref() != Some(&request.key) {
            return Err(Then::AGAIN);
        }
        Run::here().raise(Fact::new("shared_page.key_set").id("page", &self.page));
        Ok(changed)
    }

    pub(super) fn upload(
        &self,
        room: &str,
        key: Option<&KeySecret>,
        request: &str,
        plain: &[u8],
    ) -> Kept<impl Future<Output = Kept<UploadedContent>> + Send + use<>> {
        let cover = Cover::Saved { room, request };
        let bytes = cover.seal_bytes(&*self.ports.entropy, key, plain);
        let bytes = bytes.map_err(|_| Then::AGAIN)?;
        let live = self.ports.live.clone();
        let room = room.to_owned();
        Ok(async move { Ok(live.upload(&room, &digest_of(&bytes), bytes).await?) })
    }

    pub(super) async fn fill(
        &mut self,
        page: &LivePage,
        through: u64,
        plain: &[u8],
    ) -> Kept<LivePage> {
        let key = self.room_key(&page.room, page.key.as_ref()).await?;
        let request = self.request()?;
        let content = self
            .upload(&page.room, key.as_ref(), &request, plain)?
            .await?;
        let content = NewContent {
            request,
            revision: page.revision,
            through,
            content,
            key: key.map(|key| key.key),
        };
        let replaced = self.ports.live.replace(&page.room, &content).await?;
        if replaced.waits_for_content == Some(true) {
            return Err(Then::AGAIN);
        }
        Run::here().raise(Fact::new("shared_page.content_set").id("page", &self.page));
        Ok(replaced)
    }

    pub(super) async fn read_saved(
        &mut self,
        room: &str,
        mode: Option<Mode>,
        saved: &SavedContent,
    ) -> Kept<Option<Bytes>> {
        let stored = self.ports.live.read(room, &saved.content).await;
        if is_not_found(&stored) {
            return Err(Then::AGAIN);
        }
        let stored = stored?;
        if digest_of(&stored) != saved.content.digest {
            return Err(Then::AGAIN);
        }
        let key = match (&saved.key, mode) {
            (Some(key), Some(Mode::Private)) => Some(self.secret(key).await?),
            (None, Some(Mode::Public)) => None,
            _ => return Ok(None),
        };
        let cover = Cover::Saved {
            room,
            request: &saved.request_id,
        };
        Ok(cover.open_bytes(key.as_ref(), &stored).ok())
    }

    pub(super) async fn open(
        &mut self,
        mode: Option<Mode>,
        content: &LiveContent,
        cover: Cover<'_>,
    ) -> Kept<Option<Bytes>> {
        let key = match (content, mode) {
            (LiveContent::Open { .. }, Some(Mode::Public)) => None,
            (LiveContent::Locked { key, .. }, Some(Mode::Private)) => Some(self.secret(key).await?),
            _ => return Ok(None),
        };
        Ok(open(|_| key.clone(), cover, content).ok())
    }
}
