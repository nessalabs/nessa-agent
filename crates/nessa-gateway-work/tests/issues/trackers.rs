use std::sync::Mutex;

use async_trait::async_trait;
use nessa_auth::application::owner_moves::OwnerMoves;
use nessa_contract_work::shapes::{
    IssueErrorCode, IssueSlotCallParams, IssueSlotCallResult, IssueSlotName, IssueSlotResult,
    IssueSyncParams, IssueSyncStatus, ProviderCloseOutcome, ProviderCloseParams,
    ProviderProbeParams,
};
use nessa_gateway_frame::Caller;
use nessa_gateway_work::issues::{Board, Selected, Standstill, Trackers};
use nessa_issues::application::SourceView;
use nessa_issues::domain::{Issue, ProjectId};
use nessa_issues_wire::{ProbeRefused, TrackerRefused};
use nessa_product_values::SharedRefusal;
use serde_json::{json, Value};
use uuid::Uuid;

use crate::fixture::*;

pub const PROVIDER: &str = "tracker";

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Went {
    Offer,
    Select(String, u64),
    Release(String, u64),
    Sync,
    OpenPage(String),
    CallPage(String),
    EndPage(String),
    Probe,
    Close(String),
}

#[derive(Default)]
pub struct StandInTrackers {
    went: Mutex<Vec<Went>>,
    refuses: Mutex<Option<TrackerRefused>>,
    probe_refuses: Mutex<Option<ProbeRefused>>,
}

impl StandInTrackers {
    pub fn went(&self) -> Vec<Went> {
        std::mem::take(&mut self.went.lock().unwrap())
    }

    pub fn refuses(&self, refusal: TrackerRefused) {
        *self.refuses.lock().unwrap() = Some(refusal);
    }

    fn goes(&self, went: Went) -> Result<(), TrackerRefused> {
        self.went.lock().unwrap().push(went);
        self.refuses.lock().unwrap().map_or(Ok(()), Err)
    }
}

async fn standstill() -> Standstill {
    Standstill {
        access: Box::new(()),
        steady: OwnerMoves::default().steady().await,
    }
}

#[async_trait]
impl Trackers for StandInTrackers {
    async fn on_offer(&self, _: &Caller, _: &ProjectId, _: &SourceView) -> Option<String> {
        self.goes(Went::Offer).ok()?;
        Some(PROVIDER.to_owned())
    }

    async fn select(
        &self,
        _: &Caller,
        project: &str,
        provider: &str,
        version: u64,
    ) -> Result<Selected, TrackerRefused> {
        assert_eq!(provider, PROVIDER);
        self.goes(Went::Select(project.to_owned(), version))?;
        Ok(Selected {
            project: ProjectId::new(project).unwrap(),
            registration: Uuid::from_u128(9),
            standstill: standstill().await,
        })
    }

    async fn release(
        &self,
        _: &Caller,
        project: &ProjectId,
        version: u64,
    ) -> Result<Standstill, TrackerRefused> {
        self.goes(Went::Release(project.as_str().to_owned(), version))?;
        Ok(standstill().await)
    }

    async fn sync(
        &self,
        _: &Caller,
        params: &IssueSyncParams,
    ) -> Result<IssueSyncStatus, TrackerRefused> {
        self.goes(Went::Sync)?;
        Ok(IssueSyncStatus {
            state: "idle".to_owned(),
            source_version: params.provider_source_version.unwrap(),
            last_synced_at: None,
            last_outcome: None,
            last_attempt_at: None,
        })
    }

    async fn open_page(
        &self,
        _: &Caller,
        _: &Board,
        issue: &Issue,
        _: IssueSlotName,
    ) -> Result<IssueSlotResult, TrackerRefused> {
        self.goes(Went::OpenPage(issue.id.as_str().to_owned()))?;
        Ok(IssueSlotResult {
            issue_version: issue.version,
            source_version: 1,
            page_id: Some("page".to_owned()),
            page: None,
            transfer: None,
        })
    }

    async fn call_page(
        &self,
        _: &Caller,
        _: &Board,
        params: IssueSlotCallParams,
    ) -> Result<IssueSlotCallResult, TrackerRefused> {
        self.goes(Went::CallPage(params.page))?;
        Ok(IssueSlotCallResult {
            outcome: "applied".to_owned(),
            comment: None,
        })
    }

    fn end_page(&self, _: &Caller, page: &str) {
        self.went
            .lock()
            .unwrap()
            .push(Went::EndPage(page.to_owned()));
    }

    async fn probe(&self, _: &Caller, _: ProviderProbeParams) -> Result<(), ProbeRefused> {
        self.went.lock().unwrap().push(Went::Probe);
        self.probe_refuses.lock().unwrap().map_or(Ok(()), Err)
    }

    async fn close_issue(
        &self,
        _: &Caller,
        params: ProviderCloseParams,
    ) -> Result<ProviderCloseOutcome, TrackerRefused> {
        self.goes(Went::Close(params.issue_id))?;
        Ok(ProviderCloseOutcome::Conflict)
    }
}

fn open_page(issue: &Issue) -> Value {
    json!({"issue": issue.id.as_str(), "slot": "issue.details"})
}

fn close_issue() -> Value {
    json!({
        "projectId": "default", "providerSourceVersion": 1, "issueId": "theirs",
        "closeToken": "token"
    })
}

fn call_page() -> Value {
    json!({"page": "page", "call": {"tool": "comment", "body": "Seen"}})
}

#[tokio::test]
async fn spec_workarea_042_a_page_is_opened_used_and_closed_by_the_same_person() {
    let fixture = Fixture::new();
    let issue = fixture.open("Task", None).await;
    let opened = fixture.call("issue.slot", open_page(&issue)).await.unwrap();
    assert_eq!(opened["pageId"], "page");
    let called = fixture.call("issue.slotCall", call_page()).await.unwrap();
    assert_eq!(called["outcome"], "applied");
    let closed = fixture
        .call("issue.slotClose", json!({"page": "page"}))
        .await
        .unwrap();
    assert_eq!(closed, json!({}));
    assert_eq!(
        fixture.trackers.went(),
        [
            Went::OpenPage(issue.id.as_str().to_owned()),
            Went::CallPage("page".to_owned()),
            Went::EndPage("page".to_owned()),
        ]
    );
    fixture
        .trackers
        .refuses(TrackerRefused::during(IssueErrorCode::IssuesUnavailable));
    for (method, params) in [
        ("issue.slot", open_page(&issue)),
        ("issue.slotCall", call_page()),
    ] {
        assert_eq!(
            fixture.call(method, params).await,
            Err(("issues_unavailable", "unknown")),
            "{method}"
        );
    }
}

#[tokio::test]
async fn spec_workarea_042_a_board_taken_away_ends_its_page() {
    let fixture = Fixture::new();
    fixture.shut(Asked::Open, IssueErrorCode::IssuesUnavailable);
    assert_eq!(
        fixture.call("issue.slotCall", call_page()).await,
        no("issues_unavailable")
    );
    assert_eq!(fixture.trackers.went(), []);
    fixture.shut(Asked::Open, IssueErrorCode::IssueNotPermitted);
    assert_eq!(
        fixture.call("issue.slotCall", call_page()).await,
        no("issue_not_permitted")
    );
    assert_eq!(fixture.trackers.went(), [Went::EndPage("page".to_owned())]);
}

#[tokio::test]
async fn spec_workarea_043_a_provider_is_tried_and_told_to_close() {
    let fixture = Fixture::new();
    let tried = fixture.call("providers.probe", json!({})).await.unwrap();
    assert_eq!(tried, json!({"readable": true}));
    let closed = fixture
        .call("providers.closeIssue", close_issue())
        .await
        .unwrap();
    assert_eq!(closed, json!({"outcome": "conflict"}));
    let went = fixture.trackers.went();
    assert_eq!(went, [Went::Probe, Went::Close("theirs".to_owned())]);
    for (refusal, told) in [
        (
            ProbeRefused::NotAsked(SharedRefusal::Unavailable),
            ("temporarily_unavailable", "no"),
        ),
        (
            ProbeRefused::Asked(SharedRefusal::Unavailable),
            ("temporarily_unavailable", "unknown"),
        ),
        (
            ProbeRefused::NotRecorded { asked: true },
            ("audit_unavailable", "unknown"),
        ),
        (
            ProbeRefused::NotRecorded { asked: false },
            ("audit_unavailable", "no"),
        ),
    ] {
        *fixture.trackers.probe_refuses.lock().unwrap() = Some(refusal);
        assert_eq!(fixture.call("providers.probe", json!({})).await, Err(told));
    }
    for (refusal, told) in [
        (
            TrackerRefused::before(SharedRefusal::NotAllowed),
            ("forbidden", "no"),
        ),
        (
            TrackerRefused::during(IssueErrorCode::IssueSourceStale),
            ("issue_source_stale", "unknown"),
        ),
    ] {
        fixture.trackers.refuses(refusal);
        assert_eq!(
            fixture.call("providers.closeIssue", close_issue()).await,
            Err(told)
        );
    }
}

#[tokio::test]
async fn spec_workarea_043_plugins_and_visitors_reach_no_provider() {
    let fixture = Fixture::new();
    let issue = fixture.open("Task", None).await;
    for caller in nobody() {
        for (method, params, told) in [
            ("issue.slot", open_page(&issue), "issue_not_permitted"),
            ("issue.slotClose", json!({"page": "page"}), "forbidden"),
            ("providers.probe", json!({}), "forbidden"),
            ("providers.closeIssue", close_issue(), "forbidden"),
        ] {
            assert_eq!(
                call(&fixture.area, &caller, method, params).await,
                no(told),
                "{method}"
            );
        }
    }
    assert_eq!(fixture.trackers.went(), []);
}
