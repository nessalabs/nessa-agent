use std::sync::Arc;

use async_trait::async_trait;
use nessa_cloud_client::{
    Applied, CallError, CallProblem, CloudRequest, Method, SignedCalls, Target,
};
use nessa_cloud_contract::{
    self as contract, CloseDraftRequest, InviteRequest, LivePage, Member, MemberPage,
    MemberRoleRequest, Page, PageToCopy, Refusal, Release, ReleaseSummaryPage, RemoveMemberRequest,
    RemovedMember, ReplacedContent, RestoreSaveRequest, Route, SavePage, SetDraftRequest,
};
use serde::{de::DeserializeOwned, Serialize};

use crate::application::Pages;
use crate::domain::PagesProblem;

const SERVED_UNDER: &str = "/_api/v1/";

#[derive(Clone)]
pub struct OneSignIn {
    pub account: String,
    pub calls: Arc<dyn SignedCalls>,
}

#[async_trait]
pub trait PageSignIns: Send + Sync {
    async fn current(&self) -> Result<OneSignIn, PagesProblem>;
}

struct Always(Result<OneSignIn, PagesProblem>);

#[async_trait]
impl PageSignIns for Always {
    async fn current(&self) -> Result<OneSignIn, PagesProblem> {
        self.0.clone()
    }
}

pub struct WirePages {
    sign_ins: Arc<dyn PageSignIns>,
}

fn target(
    route: Route,
    parts: &[(&str, &str)],
    after: Option<&str>,
) -> Result<Target, PagesProblem> {
    let mut path = Vec::new();
    let named = route.path.strip_prefix(SERVED_UNDER);
    for part in named.ok_or(PagesProblem::Refused)?.split('/') {
        let value = parts
            .iter()
            .find(|(name, _)| {
                part.strip_prefix('{').and_then(|it| it.strip_suffix('}')) == Some(name)
            })
            .map_or(part, |(_, value)| value);
        path.push(value);
    }
    let query: Vec<_> = after.map(|after| ("after", after)).into_iter().collect();
    Target::with_query(&path, &query).map_err(|_| PagesProblem::Refused)
}

fn refusal(refusal: Refusal) -> PagesProblem {
    match refusal {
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
        _ => PagesProblem::Refused,
    }
}

fn problem(error: CallError, change: bool) -> PagesProblem {
    let applied = error.applied();
    match error.into_problem() {
        CallProblem::SignInRequired => PagesProblem::NotConnected,
        _ if change && applied == Applied::Unknown => PagesProblem::Unconfirmed,
        CallProblem::Refused(refused) => refusal(*refused),
        CallProblem::RefusedWithUnknownCode(_) | CallProblem::CannotBeSent => PagesProblem::Refused,
        CallProblem::SignInEnded => PagesProblem::NotConnected,
        CallProblem::AnswerTooLarge | CallProblem::AnswerNotUnderstood => PagesProblem::Malformed,
        _ => PagesProblem::Unavailable,
    }
}

impl WirePages {
    #[must_use]
    pub fn new(sign_ins: Arc<dyn PageSignIns>) -> Self {
        Self { sign_ins }
    }

    #[must_use]
    pub fn of(sign_in: OneSignIn) -> Self {
        Self::new(Arc::new(Always(Ok(sign_in))))
    }

    async fn call(&self, request: &CloudRequest) -> Result<Vec<u8>, PagesProblem> {
        let signed_in = self.sign_ins.current().await?;
        let answered = signed_in.calls.send(request).await;
        answered.map_err(|error| problem(error, request.method() != Method::Get))
    }

    async fn download(&self, target: Target, most_bytes: u64) -> Result<Vec<u8>, PagesProblem> {
        let most_bytes = usize::try_from(most_bytes).map_err(|_| PagesProblem::Refused)?;
        self.call(&CloudRequest::get(target).answered_by_at_most(most_bytes))
            .await
    }

    async fn get<Answer: DeserializeOwned>(
        &self,
        route: Route,
        parts: &[(&str, &str)],
        after: Option<&str>,
    ) -> Result<Answer, PagesProblem> {
        let request = CloudRequest::get(target(route, parts, after)?);
        let body = self.call(&request).await?;
        serde_json::from_slice(&body).map_err(|_| PagesProblem::Malformed)
    }

    async fn post<Answer: DeserializeOwned>(
        &self,
        route: Route,
        parts: &[(&str, &str)],
        request: &(impl Serialize + Sync),
    ) -> Result<Answer, PagesProblem> {
        let target = target(route, parts, None)?;
        let request = CloudRequest::post(target, request).map_err(|_| PagesProblem::Refused)?;
        let body = self.call(&request).await?;
        serde_json::from_slice(&body).map_err(|_| PagesProblem::Unconfirmed)
    }
}

#[async_trait]
impl Pages for WirePages {
    async fn for_one_sign_in(&self) -> Option<Arc<dyn Pages>> {
        let current = self.sign_ins.current().await;
        Some(Arc::new(Self::new(Arc::new(Always(current)))))
    }

    async fn account(&self) -> Option<String> {
        Some(self.sign_ins.current().await.ok()?.account)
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
        self.download(target(contract::DOWNLOAD_FILE, &parts, None)?, most_bytes)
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
        self.download(
            target(contract::DOWNLOAD_FILE_TO_COPY, &parts, None)?,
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
