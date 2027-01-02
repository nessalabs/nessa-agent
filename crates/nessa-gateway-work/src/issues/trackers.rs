use async_trait::async_trait;
use nessa_auth_ports::application::owner_moves::OwnersSteady;
use nessa_contract_work::methods::{
    IssueProvidersCheck, IssueProvidersCheckError, IssueProvidersCloseIssue,
    IssueProvidersCloseIssueError, IssuesCallSlot, IssuesCallSlotError, IssuesCloseSlot,
    IssuesCloseSlotError, IssuesOpenSlot, IssuesOpenSlotError,
};
use nessa_contract_work::shapes::{
    IssueErrorCode, IssueProvidersCheckParams, IssueProvidersCheckResult,
    IssueProvidersCloseIssueParams, IssueProvidersCloseIssueResult, IssueSlotName, IssueSyncStatus,
    IssuesCallSlotParams, IssuesCallSlotResult, IssuesCloseSlotParams, IssuesOpenSlotParams,
    IssuesOpenSlotResult, IssuesSyncSourceParams, ProviderCloseOutcome,
};
use nessa_gateway_frame::{AdmittedAs, Caller, Handle, Refused};
use nessa_issues::application::SourceView;
use nessa_issues::domain::{Issue, ProjectId};
use nessa_issues_wire::{ProbeRefused, TrackerCode, TrackerRefused};
use nessa_product_values::shapes::EmptyResult;
use nessa_product_values::{Method, SharedRefusal};
use uuid::Uuid;

use super::refusals::{refused, unsure, Told};
use super::{Board, Held, IssuesArea};

pub struct Standstill {
    pub access: Held,
    pub steady: OwnersSteady,
}

pub struct Selected {
    pub project: ProjectId,
    pub registration: Uuid,
    pub standstill: Standstill,
}

#[async_trait]
pub trait Trackers: Send + Sync {
    async fn on_offer(
        &self,
        caller: &Caller,
        project: &ProjectId,
        view: &SourceView,
    ) -> Option<String>;

    async fn select(
        &self,
        caller: &Caller,
        project: &str,
        provider: &str,
        version: u64,
    ) -> Result<Selected, TrackerRefused>;

    async fn release(
        &self,
        caller: &Caller,
        project: &ProjectId,
        version: u64,
    ) -> Result<Standstill, TrackerRefused>;

    async fn sync(
        &self,
        caller: &Caller,
        params: &IssuesSyncSourceParams,
    ) -> Result<IssueSyncStatus, TrackerRefused>;

    async fn open_page(
        &self,
        caller: &Caller,
        board: &Board,
        issue: &Issue,
        slot: IssueSlotName,
    ) -> Result<IssuesOpenSlotResult, TrackerRefused>;

    async fn call_page(
        &self,
        caller: &Caller,
        board: &Board,
        params: IssuesCallSlotParams,
    ) -> Result<IssuesCallSlotResult, TrackerRefused>;

    fn end_page(&self, caller: &Caller, page: &str);

    async fn probe(
        &self,
        caller: &Caller,
        params: IssueProvidersCheckParams,
    ) -> Result<(), ProbeRefused>;

    async fn close_issue(
        &self,
        caller: &Caller,
        params: IssueProvidersCloseIssueParams,
    ) -> Result<ProviderCloseOutcome, TrackerRefused>;
}

pub(super) fn turned_down<E: Told>(refusal: TrackerRefused) -> Refused<E> {
    let told = match refusal.code {
        TrackerCode::Issue(code) => refused(code),
        TrackerCode::Shared(shared) => Refused::Shared(shared),
    };
    if refusal.may_have_happened {
        unsure(told)
    } else {
        told
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct TrackerPolicyUnavailable;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum TrackerAction {
    CloseSlot,
    CheckProvider,
    CloseProviderIssue,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum TrackerCallerKind {
    Owner,
    Grant,
    Share,
    Visitor,
    App,
}

pub(crate) struct TrackerCallerFacts<'a> {
    pub(crate) principal: &'a str,
    pub(crate) admitted_as: TrackerCallerKind,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct TrackerDecision {
    pub(crate) allowed: bool,
    pub(crate) policies: Vec<String>,
}

pub(crate) trait TrackerPolicyEvaluator: Send + Sync {
    fn may_act(
        &self,
        facts: &TrackerCallerFacts<'_>,
        action: TrackerAction,
    ) -> Result<TrackerDecision, TrackerPolicyUnavailable>;
}

fn tracker_policy() -> Result<super::cedar::CedarTrackerPolicy, TrackerPolicyUnavailable> {
    super::cedar::CedarTrackerPolicy::new()
}

fn caller_kind(admitted_as: &AdmittedAs) -> TrackerCallerKind {
    match admitted_as {
        AdmittedAs::Owner => TrackerCallerKind::Owner,
        AdmittedAs::Grant { .. } => TrackerCallerKind::Grant,
        AdmittedAs::Share { .. } => TrackerCallerKind::Share,
        AdmittedAs::Visitor { .. } => TrackerCallerKind::Visitor,
        AdmittedAs::App { .. } => TrackerCallerKind::App,
    }
}

fn authorize_tracker_action<E>(caller: &Caller, action: TrackerAction) -> Result<(), Refused<E>> {
    let policy = tracker_policy().map_err(|_| Refused::Shared(SharedRefusal::Unavailable))?;
    let decision = policy
        .may_act(
            &TrackerCallerFacts {
                principal: caller.principal().as_str(),
                admitted_as: caller_kind(caller.admitted_as()),
            },
            action,
        )
        .map_err(|_| Refused::Shared(SharedRefusal::Unavailable))?;
    if decision.allowed {
        Ok(())
    } else {
        tracing::debug!(
            ?action,
            policies = ?decision.policies,
            "issue tracker action denied by Cedar policy"
        );
        Err(Refused::Shared(SharedRefusal::NotAllowed))
    }
}

#[async_trait]
impl Handle<IssuesOpenSlot> for IssuesArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: IssuesOpenSlotParams,
    ) -> Result<IssuesOpenSlotResult, Refused<IssuesOpenSlotError>> {
        let (opened, _held) = self
            .open(IssuesOpenSlot::NAME, caller, params.owner.as_ref())
            .await?;
        let issue = opened.issue(&params.issue_id).await?;
        self.trackers
            .open_page(caller, &opened.board, &issue, params.slot)
            .await
            .map_err(turned_down)
    }
}

#[async_trait]
impl Handle<IssuesCallSlot> for IssuesArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: IssuesCallSlotParams,
    ) -> Result<IssuesCallSlotResult, Refused<IssuesCallSlotError>> {
        let (opened, _held) = match self
            .open(IssuesCallSlot::NAME, caller, params.owner.as_ref())
            .await
        {
            Ok(opened) => opened,
            Err(shut) => {
                if shut == refused(IssueErrorCode::NotAllowed) {
                    self.trackers.end_page(caller, &params.page);
                }
                return Err(shut);
            }
        };
        self.trackers
            .call_page(caller, &opened.board, params)
            .await
            .map_err(turned_down)
    }
}

#[async_trait]
impl Handle<IssuesCloseSlot> for IssuesArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: IssuesCloseSlotParams,
    ) -> Result<EmptyResult, Refused<IssuesCloseSlotError>> {
        authorize_tracker_action(caller, TrackerAction::CloseSlot)?;
        self.trackers.end_page(caller, &params.page);
        Ok(EmptyResult {})
    }
}

#[async_trait]
impl Handle<IssueProvidersCheck> for IssuesArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: IssueProvidersCheckParams,
    ) -> Result<IssueProvidersCheckResult, Refused<IssueProvidersCheckError>> {
        authorize_tracker_action(caller, TrackerAction::CheckProvider)?;
        match self.trackers.probe(caller, params).await {
            Ok(()) => Ok(IssueProvidersCheckResult { readable: true }),
            Err(ProbeRefused::NotAsked(shared)) => Err(Refused::Shared(shared)),
            Err(ProbeRefused::Asked(shared)) => Err(Refused::UnknownShared(shared)),
            Err(ProbeRefused::NotRecorded { asked: true }) => {
                Err(Refused::Unknown(IssueProvidersCheckError::AuditUnavailable))
            }
            Err(ProbeRefused::NotRecorded { asked: false }) => {
                Err(Refused::Because(IssueProvidersCheckError::AuditUnavailable))
            }
        }
    }
}

#[async_trait]
impl Handle<IssueProvidersCloseIssue> for IssuesArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: IssueProvidersCloseIssueParams,
    ) -> Result<IssueProvidersCloseIssueResult, Refused<IssueProvidersCloseIssueError>> {
        authorize_tracker_action(caller, TrackerAction::CloseProviderIssue)?;
        match self.trackers.close_issue(caller, params).await {
            Ok(outcome) => Ok(IssueProvidersCloseIssueResult { outcome }),
            Err(refusal) => Err(turned_down(refusal)),
        }
    }
}
