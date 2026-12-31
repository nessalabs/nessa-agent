mod artifact;
mod issues;
mod kept_pages;
mod records;
mod workflows;

use std::sync::Arc;

use nessa_agent_ports::agent_execution::sessions::ArtifactId;
use nessa_app_package::RecordPrefix;
use nessa_chat_artifacts::ChatArtifacts;
use nessa_contract_work::methods::names::{
    ARTIFACTS_FOLLOW, ISSUES_FOLLOW, KEPT_PAGES_FOLLOW, RECORDS_FOLLOW, WORKFLOWS_FOLLOW_LIST,
    WORKFLOW_RUNS_FOLLOW_LIST, WORKFLOW_RUNS_FOLLOW_VIEW,
};
use nessa_contract_work::shapes::{
    ArtifactsFollowParams, IssuesFollowParams, KeptPagesFollowParams, RecordsFollowParams,
    WorkflowRunsFollowListParams, WorkflowRunsFollowViewParams, WorkflowsFollowListParams,
};
use nessa_gateway_frame::{none_is_null, FollowAsk, OpensFollows, ReadyFollow};
use nessa_issues::application::IssuesService;
use nessa_product_values::{ErrorCode, SharedRefusal};
use nessa_session_view::domain::ConversationId;
use nessa_workflows::domain::Owner;
use serde::de::DeserializeOwned;
use serde_json::Value;

pub use artifact::{ArtifactFollowCheck, ArtifactFollowDoor, OneArtifact};
pub use issues::{
    IssueBoardAccess, IssueFollowUnavailable, Issues, IssuesFollowBoard, IssuesFollowDoor,
    ProviderNotKnown,
};
pub use kept_pages::{KeptPages, KeptPagesCheck};
pub use records::{Records, RecordsFollowDoor};
pub use workflows::{Workflows, WorkflowsOwner, WorkflowsPicture, WorkflowsView};

const METHODS: &[&str] = &[
    ARTIFACTS_FOLLOW,
    ISSUES_FOLLOW,
    KEPT_PAGES_FOLLOW,
    RECORDS_FOLLOW,
    WORKFLOWS_FOLLOW_LIST,
    WORKFLOW_RUNS_FOLLOW_LIST,
    WORKFLOW_RUNS_FOLLOW_VIEW,
];

pub struct WorkFollows {
    pub artifacts: Option<Arc<ChatArtifacts>>,
    pub artifact_door: Arc<dyn ArtifactFollowDoor>,
    pub issues: Option<Arc<IssuesService>>,
    pub issues_door: Arc<dyn IssuesFollowDoor>,
    pub records: Option<Arc<dyn RecordsFollowDoor>>,
    pub workflows: Option<Arc<dyn WorkflowsView>>,
}

impl OpensFollows for WorkFollows {
    fn methods(&self) -> &'static [&'static str] {
        METHODS
    }

    fn open(&self, ask: FollowAsk) -> Result<ReadyFollow, &'static str> {
        match ask.method {
            ARTIFACTS_FOLLOW => {
                none_is_null(&ask.params, &["sessionId"])?;
                let follow: ArtifactsFollowParams = params(&ask.params)?;
                let artifact = ArtifactId::parse(&follow.artifact_id)
                    .map_err(|_| SharedRefusal::InvalidRequest.code())?;
                let chat = follow
                    .session_id
                    .as_deref()
                    .map(ConversationId::new)
                    .transpose()
                    .map_err(|_| SharedRefusal::InvalidRequest.code())?;
                if chat.is_none() && ask.app.is_some() {
                    return Err(SharedRefusal::InvalidRequest.code());
                }
                let source = OneArtifact::new(self.artifacts.clone(), artifact);
                let check = ArtifactFollowCheck::new(self.artifact_door.clone(), chat);
                Ok(ReadyFollow::guarded(follow.follow_id, None, source, check))
            }
            ISSUES_FOLLOW => {
                none_is_null(&ask.params, &["projectId", "owner", "after", "closedSince"])?;
                let follow: IssuesFollowParams = params(&ask.params)?;
                let (source, check) = Issues::open(
                    self.issues_door.clone(),
                    self.issues.clone(),
                    &ask.session,
                    ask.app.is_some(),
                    &follow,
                )
                .ok_or_else(|| SharedRefusal::InvalidRequest.code())?;
                Ok(ReadyFollow::guarded(
                    follow.follow_id,
                    follow.after,
                    source,
                    check,
                ))
            }
            KEPT_PAGES_FOLLOW => {
                let follow: KeptPagesFollowParams = params(&ask.params)?;
                if ask.app.is_some() {
                    return Err(SharedRefusal::NotAllowed.code());
                }
                let artifacts = self.artifacts.clone();
                let source = artifacts
                    .and_then(KeptPages::new)
                    .ok_or_else(|| SharedRefusal::NotSupported.code())?;
                let check = KeptPagesCheck(self.artifact_door.clone());
                Ok(ReadyFollow::guarded(follow.follow_id, None, source, check))
            }
            RECORDS_FOLLOW => {
                none_is_null(&ask.params, &["after", "prefix"])?;
                let follow: RecordsFollowParams = params(&ask.params)?;
                let Some(app) = ask.app else {
                    return Err(SharedRefusal::NotAllowed.code());
                };
                let prefix = RecordPrefix::new(follow.prefix.unwrap_or_default())
                    .map_err(|_| SharedRefusal::InvalidRequest.code())?;
                let source = Records::new(self.records.clone(), app, prefix);
                Ok(ReadyFollow::new(follow.follow_id, follow.after, source))
            }
            WORKFLOWS_FOLLOW_LIST => {
                let follow: WorkflowsFollowListParams = params(&ask.params)?;
                let source = Workflows::new(
                    self.workflows.clone(),
                    workflow_owner(&ask),
                    WorkflowsPicture::List,
                );
                Ok(ReadyFollow::new(follow.follow_id, None, source))
            }
            WORKFLOW_RUNS_FOLLOW_LIST => {
                let follow: WorkflowRunsFollowListParams = params(&ask.params)?;
                let source = Workflows::new(
                    self.workflows.clone(),
                    workflow_owner(&ask),
                    WorkflowsPicture::RunsOf(follow.workflow_id),
                );
                Ok(ReadyFollow::new(follow.follow_id, None, source))
            }
            WORKFLOW_RUNS_FOLLOW_VIEW => {
                let follow: WorkflowRunsFollowViewParams = params(&ask.params)?;
                let source = Workflows::new(
                    self.workflows.clone(),
                    workflow_owner(&ask),
                    WorkflowsPicture::Run(follow.run_id),
                );
                Ok(ReadyFollow::new(follow.follow_id, None, source))
            }
            _ => Err(SharedRefusal::NotSupported.code()),
        }
    }
}

fn workflow_owner(ask: &FollowAsk) -> Owner {
    Owner {
        organization: ask.session.context().organization_id().as_str().into(),
        person: ask.person.as_str().into(),
    }
}

fn params<T: DeserializeOwned>(value: &Value) -> Result<T, &'static str> {
    serde_json::from_value(value.clone()).map_err(|_| SharedRefusal::InvalidRequest.code())
}
