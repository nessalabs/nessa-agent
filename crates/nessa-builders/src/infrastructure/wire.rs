use std::sync::Arc;

use async_trait::async_trait;
use nessa_cloud_contract::{
    self as contract, CloseDraftRequest, InviteRequest, LivePage, Member, MemberPage,
    MemberRoleRequest, Page, PageToCopy, Refusal, Refused, Release, ReleaseSummaryPage,
    RemoveMemberRequest, RemovedMember, ReplacedContent, RestoreSaveRequest, Route, SavePage,
    SetDraftRequest,
};
use serde::{de::DeserializeOwned, Serialize};

use crate::application::Pages;
use crate::domain::PagesProblem;

const MOST_ANSWER_BYTES: u64 = 2 * 1024 * 1024;

#[derive(Clone, PartialEq, Eq)]
pub struct WireRequest {
    pub method: &'static str,
    pub path: String,
    pub query: Vec<(&'static str, String)>,
    pub json: Option<Vec<u8>>,
    pub most_bytes: u64,
}

#[derive(Clone, PartialEq, Eq)]
pub struct WireAnswer {
    pub status: u16,
    pub body: Vec<u8>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WireProblem {
    NotConnected,
    Locked,
    NotSent,
    NoAnswer,
}

#[async_trait]
pub trait PagesWire: Send + Sync {
    async fn for_one_sign_in(&self) -> Option<Arc<dyn PagesWire>> {
        None
    }

    async fn account(&self) -> Option<String>;

    async fn send(&self, request: WireRequest) -> Result<WireAnswer, WireProblem>;
}

pub struct WirePages {
    wire: Arc<dyn PagesWire>,
}

fn path(route: Route, parts: &[(&str, &str)]) -> Result<String, PagesProblem> {
    let mut path = route.path.to_owned();
    for (name, value) in parts {
        let plain = !value.is_empty()
            && value
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'-' | b':'));
        if !plain {
            return Err(PagesProblem::Refused);
        }
        path = path.replace(&format!("{{{name}}}"), value);
    }
    Ok(path)
}

fn refusal(status: u16, body: &[u8], change: bool) -> PagesProblem {
    let unknown = if change {
        PagesProblem::Unconfirmed
    } else {
        PagesProblem::Unavailable
    };
    let Ok(Refused { error }) = serde_json::from_slice::<Refused>(body) else {
        return if status >= 500 || change {
            unknown
        } else {
            PagesProblem::Malformed
        };
    };
    match error {
        Refusal::TemporarilyUnavailable { .. } => unknown,
        Refusal::SignInRequired { .. } => PagesProblem::NotConnected,
        Refusal::SlowDown { .. } => PagesProblem::Unavailable,
        Refusal::Changed { .. } => PagesProblem::Changed,
        Refusal::DraftChanged { current, .. } => PagesProblem::DraftChanged {
            current: current.map(Box::new),
        },
        Refusal::AlreadyInvited { .. } => PagesProblem::AlreadyInvited,
        Refusal::NotFound { .. } => PagesProblem::NotFound,
        Refusal::ReleaseGone { .. } => PagesProblem::ReleaseGone,
        Refusal::Forbidden { .. } => PagesProblem::Forbidden,
        Refusal::RequestReused { .. } => PagesProblem::RequestReused,
        Refusal::CopiesOff { .. } => PagesProblem::CopiesOff,
        Refusal::PageStopped { .. } => PagesProblem::PageStopped,
        Refusal::Paused { .. } => PagesProblem::Paused,
        Refusal::LimitReached { .. } => PagesProblem::LimitReached,
        Refusal::CursorExpired { .. } => PagesProblem::CursorExpired,
        _ if status >= 500 => unknown,
        _ => PagesProblem::Refused,
    }
}

impl WirePages {
    #[must_use]
    pub fn new(wire: Arc<dyn PagesWire>) -> Self {
        Self { wire }
    }

    async fn call(
        &self,
        route: Route,
        parts: &[(&str, &str)],
        query: Vec<(&'static str, String)>,
        json: Option<Vec<u8>>,
        most_bytes: u64,
    ) -> Result<Vec<u8>, PagesProblem> {
        let change = json.is_some();
        let request = WireRequest {
            method: route.method,
            path: path(route, parts)?,
            query,
            json,
            most_bytes,
        };
        match self.wire.send(request).await {
            Ok(answer) if (200..300).contains(&answer.status) => Ok(answer.body),
            Ok(answer) => Err(refusal(answer.status, &answer.body, change)),
            Err(WireProblem::NotConnected) => Err(PagesProblem::NotConnected),
            Err(WireProblem::Locked) => Err(PagesProblem::Locked),
            Err(WireProblem::NotSent) => Err(PagesProblem::Unavailable),
            Err(_) if change => Err(PagesProblem::Unconfirmed),
            Err(WireProblem::NoAnswer) => Err(PagesProblem::Unavailable),
        }
    }

    async fn get<Answer: DeserializeOwned>(
        &self,
        route: Route,
        parts: &[(&str, &str)],
        after: Option<&str>,
    ) -> Result<Answer, PagesProblem> {
        let query = after
            .map(|after| ("after", after.to_owned()))
            .into_iter()
            .collect();
        let body = self
            .call(route, parts, query, None, MOST_ANSWER_BYTES)
            .await?;
        serde_json::from_slice(&body).map_err(|_| PagesProblem::Malformed)
    }

    async fn post<Answer: DeserializeOwned>(
        &self,
        route: Route,
        parts: &[(&str, &str)],
        request: &(impl Serialize + Sync),
    ) -> Result<Answer, PagesProblem> {
        let json = serde_json::to_vec(request).map_err(|_| PagesProblem::Refused)?;
        let body = self
            .call(route, parts, Vec::new(), Some(json), MOST_ANSWER_BYTES)
            .await?;
        serde_json::from_slice(&body).map_err(|_| PagesProblem::Unconfirmed)
    }
}

#[async_trait]
impl Pages for WirePages {
    async fn for_one_sign_in(&self) -> Option<Arc<dyn Pages>> {
        let wire = self.wire.for_one_sign_in().await?;
        Some(Arc::new(Self::new(wire)))
    }

    async fn account(&self) -> Option<String> {
        self.wire.account().await
    }

    async fn page(&self, page: &str) -> Result<Page, PagesProblem> {
        let parts = [("page", page)];
        match self.get(contract::READ_PAGE, &parts, None).await {
            Err(PagesProblem::NotFound) if self.live_page(page).await.is_ok() => {
                self.get(contract::READ_PAGE, &parts, None).await
            }
            answer => answer,
        }
    }

    async fn releases(
        &self,
        page: &str,
        after: Option<&str>,
    ) -> Result<ReleaseSummaryPage, PagesProblem> {
        self.get(contract::LIST_RELEASES, &[("page", page)], after)
            .await
    }

    async fn release(&self, page: &str, release: &str) -> Result<Release, PagesProblem> {
        let parts = [("page", page), ("release", release)];
        self.get(contract::READ_RELEASE, &parts, None).await
    }

    async fn file(
        &self,
        page: &str,
        release: &str,
        digest: &str,
        most_bytes: u64,
    ) -> Result<Vec<u8>, PagesProblem> {
        let parts = [("page", page), ("release", release), ("digest", digest)];
        self.call(
            contract::DOWNLOAD_FILE,
            &parts,
            Vec::new(),
            None,
            most_bytes,
        )
        .await
    }

    async fn page_to_copy(&self, address: &str) -> Result<PageToCopy, PagesProblem> {
        self.get(contract::READ_PAGE_TO_COPY, &[("address", address)], None)
            .await
    }

    async fn file_to_copy(
        &self,
        address: &str,
        release: &str,
        digest: &str,
        most_bytes: u64,
    ) -> Result<Vec<u8>, PagesProblem> {
        let parts = [
            ("address", address),
            ("release", release),
            ("digest", digest),
        ];
        self.call(
            contract::DOWNLOAD_FILE_TO_COPY,
            &parts,
            Vec::new(),
            None,
            most_bytes,
        )
        .await
    }

    async fn set_draft(&self, page: &str, request: &SetDraftRequest) -> Result<Page, PagesProblem> {
        self.post(contract::SET_DRAFT, &[("page", page)], request)
            .await
    }

    async fn close_draft(
        &self,
        page: &str,
        request: &CloseDraftRequest,
    ) -> Result<Page, PagesProblem> {
        self.post(contract::CLOSE_DRAFT, &[("page", page)], request)
            .await
    }

    async fn members(&self, page: &str, after: Option<&str>) -> Result<MemberPage, PagesProblem> {
        self.get(contract::LIST_MEMBERS, &[("page", page)], after)
            .await
    }

    async fn invite(&self, page: &str, request: &InviteRequest) -> Result<Member, PagesProblem> {
        self.post(contract::INVITE_MEMBER, &[("page", page)], request)
            .await
    }

    async fn set_role(
        &self,
        page: &str,
        member: &str,
        request: &MemberRoleRequest,
    ) -> Result<Member, PagesProblem> {
        let parts = [("page", page), ("member", member)];
        self.post(contract::SET_MEMBER_ROLE, &parts, request).await
    }

    async fn remove(
        &self,
        page: &str,
        member: &str,
        request: &RemoveMemberRequest,
    ) -> Result<(), PagesProblem> {
        let parts = [("page", page), ("member", member)];
        self.post::<RemovedMember>(contract::REMOVE_MEMBER, &parts, request)
            .await
            .map(|_| ())
    }

    async fn live_page(&self, page: &str) -> Result<LivePage, PagesProblem> {
        self.get(contract::LIVE_PAGE, &[("page", page)], None).await
    }

    async fn saves(&self, room: &str, after: Option<&str>) -> Result<SavePage, PagesProblem> {
        self.get(contract::LIST_SAVES, &[("room", room)], after)
            .await
    }

    async fn restore_save(
        &self,
        room: &str,
        save: &str,
        request: &RestoreSaveRequest,
    ) -> Result<ReplacedContent, PagesProblem> {
        let parts = [("room", room), ("save", save)];
        self.post(contract::RESTORE_SAVE, &parts, request).await
    }
}
