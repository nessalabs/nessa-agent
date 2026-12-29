use super::content::digest_of;
use super::ports::{Answer, NewContent, ServiceProblem, SharedDocPorts};
use crate::domain::{after_refusal, Rest, Then};
use nessa_cloud_contract::{LivePage, Mode, PageRole, Refusal, SavedContent, UploadedContent};
use nessa_cloud_sealing::random_id;
use nessa_shared_docs_core::switch::{next_step, Page as SwitchPage, Step};
use nessa_telemetry::{Fact, Run};
use std::future::Future;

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

pub(super) fn is_not_found<T>(answer: &Answer<T>) -> bool {
    matches!(answer, Err(ServiceProblem::Refused(refusal)) if matches!(**refusal, Refusal::NotFound { .. }))
}

pub(super) struct PageSide {
    ports: SharedDocPorts,
    page: String,
    mode: Mode,
}

pub(super) const fn next(page: &LivePage, was_read: bool) -> Step {
    next_step(SwitchPage {
        waits: matches!(page.waits_for_content, Some(true)),
        was_read,
    })
}

impl PageSide {
    pub(super) fn new(ports: SharedDocPorts, page: &str, mode: Mode) -> Self {
        Self {
            ports,
            page: page.to_owned(),
            mode,
        }
    }

    pub(super) fn request(&self) -> Kept<String> {
        random_id(&*self.ports.entropy, "request_").map_err(|_| Then::AGAIN)
    }

    pub(super) async fn page(&self) -> Kept<LivePage> {
        let page = self.ports.live.page(&self.page).await?;
        if page.role != Some(PageRole::Owner) || page.mode != self.mode {
            return Err(Then::Rest(Rest::NotAllowed));
        }
        Ok(page)
    }

    pub(super) fn upload(
        &self,
        room: &str,
        bytes: Vec<u8>,
    ) -> impl Future<Output = Kept<UploadedContent>> + Send + use<> {
        let live = self.ports.live.clone();
        let room = room.to_owned();
        async move { Ok(live.upload(&room, &digest_of(&bytes), bytes).await?) }
    }

    pub(super) async fn fill(
        &self,
        page: &LivePage,
        through: u64,
        bytes: Vec<u8>,
    ) -> Kept<LivePage> {
        let content = NewContent {
            request: self.request()?,
            revision: page.revision,
            through,
            content: self.upload(&page.room, bytes).await?,
        };
        let replaced = self.ports.live.replace(&page.room, &content).await?;
        if replaced.waits_for_content == Some(true) {
            return Err(Then::AGAIN);
        }
        Run::here().raise(Fact::new("shared_page.content_set").id("page", &self.page));
        Ok(replaced)
    }

    pub(super) async fn read_saved(&self, room: &str, saved: &SavedContent) -> Kept<Vec<u8>> {
        let stored = self.ports.live.read(room, &saved.content).await;
        if is_not_found(&stored) {
            return Err(Then::AGAIN);
        }
        let stored = stored?;
        if digest_of(&stored) != saved.content.digest {
            return Err(Then::AGAIN);
        }
        Ok(stored)
    }
}
