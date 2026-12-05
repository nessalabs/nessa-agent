use super::socket::{failure, success};
use super::state::ProductRouteState;
use nessa_auth::application::session::AuthenticatedSession;
use nessa_auth::domain::Owner;
use nessa_issues::application::{
    IssueSources, RunnerState, SourceError, SourceKind, SourceRefused, SourceState, SourceView,
};
use nessa_issues::domain::{GithubRepo, ProjectId};
use nessa_protocol::product::generated as wire;
use nessa_protocol::protocol::{OutgoingMessage, RequestFrame};
use std::sync::Arc;

pub(super) async fn dispatch(
    state: &ProductRouteState,
    session: &AuthenticatedSession,
    sources: Option<Arc<IssueSources>>,
    owner: &Owner,
    frame: &RequestFrame,
) -> Option<OutgoingMessage> {
    if !matches!(
        frame.method.as_str(),
        "issue.readSource" | "issue.setSource" | "issue.sync"
    ) {
        return None;
    }
    let Some(sources) = sources else {
        return Some(failure(
            &frame.id,
            wire::IssueErrorCode::IssuesUnavailable.as_str(),
        ));
    };
    let call = Call {
        state,
        session,
        sources: &sources,
        owner,
        frame,
    };
    let answer = match frame.method.as_str() {
        "issue.readSource" => call.read().await,
        "issue.setSource" => call.set().await,
        _ => call.sync().await,
    };
    Some(match answer {
        Ok(value) => success(&frame.id, &value),
        Err(code) => failure(&frame.id, code.as_str()),
    })
}

struct Call<'a> {
    state: &'a ProductRouteState,
    session: &'a AuthenticatedSession,
    sources: &'a IssueSources,
    owner: &'a Owner,
    frame: &'a RequestFrame,
}

type Answer = Result<serde_json::Value, wire::IssueErrorCode>;

fn json<T: serde::Serialize>(value: &T) -> Answer {
    serde_json::to_value(value).map_err(|_| wire::IssueErrorCode::IssuesUnavailable)
}

impl Call<'_> {
    fn params<T: serde::de::DeserializeOwned>(&self) -> Result<T, wire::IssueErrorCode> {
        serde_json::from_value(self.frame.params.clone())
            .map_err(|_| wire::IssueErrorCode::InvalidRequest)
    }

    async fn admitted(&self, project: &ProjectId) -> Result<bool, wire::IssueErrorCode> {
        super::issues::project_allowed(
            self.state,
            self.session,
            &self.frame.id,
            self.owner,
            super::issues::BoardAccess::Owner,
            project,
        )
        .await
    }

    async fn project(&self, id: &str) -> Result<ProjectId, wire::IssueErrorCode> {
        let project = ProjectId::new(id).map_err(|_| wire::IssueErrorCode::InvalidRequest)?;
        if self.admitted(&project).await? {
            self.sources
                .arm(self.owner.clone(), project.clone())
                .await
                .map_err(refused)?;
            return Ok(project);
        }
        match self
            .sources
            .pending(self.owner.clone(), project.clone())
            .await
        {
            Ok(true) => Ok(project),
            Ok(false) => Err(wire::IssueErrorCode::IssueNotPermitted),
            Err(error) => Err(refused(error)),
        }
    }

    async fn read(&self) -> Answer {
        let params: wire::IssueReadSourceParams = self.params()?;
        let project = self.project(&params.project_id).await?;
        let view = self
            .sources
            .view(self.owner.clone(), project.clone())
            .await
            .map_err(refused)?;
        json(&source_result(&project, &view))
    }

    async fn set(&self) -> Answer {
        let params: wire::IssueSetSourceParams = self.params()?;
        let repository = repository(&params.source)?;
        let steady = self.state.owner_moves().steady().await;
        let project = self.project(&params.project_id).await?;
        let view = self
            .sources
            .set(
                self.owner.clone(),
                project.clone(),
                repository,
                params.source_version,
                &steady,
            )
            .await
            .map_err(refused)?;
        json(&source_result(&project, &view))
    }

    async fn sync(&self) -> Answer {
        let params: wire::IssueSyncParams = self.params()?;
        let _steady = self.state.owner_moves().steady().await;
        let project = self.project(&params.project_id).await?;
        let view = self
            .sources
            .sync(self.owner.clone(), project)
            .await
            .map_err(refused)?;
        json(&wire::IssueSyncResult {
            status: sync_status(&view),
        })
    }
}

pub(super) fn repository(
    source: &wire::IssueSource,
) -> Result<Option<GithubRepo>, wire::IssueErrorCode> {
    match (source.kind.as_str(), source.repository.as_deref()) {
        ("nessa", None) => Ok(None),
        ("github", Some(repository)) => GithubRepo::parse(repository)
            .map(Some)
            .map_err(|_| wire::IssueErrorCode::InvalidRequest),
        _ => Err(wire::IssueErrorCode::InvalidRequest),
    }
}

pub(super) fn refused(refusal: SourceRefused) -> wire::IssueErrorCode {
    use wire::IssueErrorCode as Code;
    match refusal {
        SourceRefused::NotExternal => Code::IssueProjectNotExternal,
        SourceRefused::Pending => Code::IssueSourcePending,
        SourceRefused::Stale => Code::IssueSourceStale,
        SourceRefused::Source(SourceError::NotConnected) => Code::IssueSourceNotConnected,
        SourceRefused::Source(SourceError::NotFound) => Code::IssueSourceNotFound,
        SourceRefused::Source(SourceError::Unauthorized) => Code::IssueSourceUnauthorized,
        SourceRefused::Source(SourceError::Unreachable | SourceError::RateLimited) => {
            Code::IssueSourceUnreachable
        }
        SourceRefused::Unavailable => Code::IssuesUnavailable,
    }
}

fn millis(value: i64) -> u64 {
    u64::try_from(value).unwrap_or(0)
}

pub(super) fn source_view(view: &SourceView) -> wire::IssueSourceView {
    let (kind, repository, repository_id) = match &view.kind {
        SourceKind::Nessa => ("nessa", None, None),
        SourceKind::Github(github) => (
            "github",
            Some(github.name.to_string()),
            Some(github.repo_id),
        ),
    };
    wire::IssueSourceView {
        kind: kind.to_owned(),
        repository,
        repository_id,
        state: match view.state {
            SourceState::Pending => "pending",
            SourceState::Armed => "armed",
        }
        .to_owned(),
    }
}

pub(super) fn sync_status(view: &SourceView) -> wire::IssueSyncStatus {
    let row = view.row.as_ref();
    wire::IssueSyncStatus {
        state: match view.runner {
            RunnerState::Off => "off",
            RunnerState::Idle => "idle",
            RunnerState::Syncing => "syncing",
        }
        .to_owned(),
        source_version: row.map_or(0, |row| row.version),
        last_synced_at: row.and_then(|row| row.synced_at).map(millis),
        last_outcome: row
            .and_then(|row| row.outcome)
            .map(|outcome| outcome.as_str().to_owned()),
        last_attempt_at: row.and_then(|row| row.attempted_at).map(millis),
        read_so_far: row.filter(|row| row.read > 0).map(|row| row.read),
    }
}

pub(super) fn source_result(project: &ProjectId, view: &SourceView) -> wire::IssueSourceResult {
    wire::IssueSourceResult {
        project_id: project.as_str().to_owned(),
        source: source_view(view),
        sync: sync_status(view),
    }
}

pub(super) enum CreateRefused {
    Invalid,
    Source(wire::ChannelErrorCode),
    Channel(crate::conversation::application::ChannelError),
}

pub(super) async fn create_channel(
    state: &ProductRouteState,
    caller: crate::conversation::application::ConversationCaller,
    owner: Owner,
    request_id: String,
    request: crate::conversation::domain::ChannelRequest,
    issues: Option<&wire::IssueSource>,
) -> Result<
    (
        crate::conversation::domain::Channel,
        Option<wire::IssueSourceView>,
    ),
    CreateRefused,
> {
    use crate::conversation::application::ConversationService;
    use wire::ChannelErrorCode as Code;
    let conversations = state
        .conversation
        .service
        .as_ref()
        .ok_or(CreateRefused::Source(Code::ConversationsNotConfigured))?;
    let repository = issues
        .map(repository)
        .transpose()
        .map_err(|_| CreateRefused::Invalid)?
        .flatten();
    let sources = state
        .issues
        .as_ref()
        .and_then(|service| service.sources().cloned());
    let id = ConversationService::channel_id(&owner, &request_id);
    let project = ProjectId::new(id.as_str()).map_err(|_| CreateRefused::Invalid)?;
    let _making = match &sources {
        Some(sources) => Some(sources.making(owner.clone(), project.clone()).await),
        None => None,
    };
    let retry = conversations
        .channel_by_request(&owner, &request_id)
        .await
        .map_err(CreateRefused::Channel)?
        .is_some();
    let pending = match (&repository, retry) {
        (Some(repository), false) => {
            let sources = sources
                .as_ref()
                .ok_or(CreateRefused::Source(Code::ChannelIssuesSourceUnreachable))?;
            let view = sources
                .put_pending(owner.clone(), project.clone(), repository)
                .await
                .map_err(|refusal| CreateRefused::Source(channel_code(refusal)))?;
            Some(view.kind)
        }
        _ => None,
    };
    let channel = match conversations
        .create_channel(caller, owner.clone(), request_id, request)
        .await
    {
        Ok(channel) => channel,
        Err(error) => {
            if pending.is_some() {
                if let Some(sources) = &sources {
                    let _ = sources.drop_pending(owner, project).await;
                }
            }
            return Err(CreateRefused::Channel(error));
        }
    };
    let view = match (&sources, pending) {
        (Some(sources), Some(kind)) => sources.arm_made(owner, project, kind).await.ok(),
        (Some(sources), None) => sources.view(owner, project).await.ok(),
        (None, _) => None,
    };
    let view = view.filter(|view| !matches!(view.kind, SourceKind::Nessa));
    Ok((channel, view.as_ref().map(source_view)))
}

fn channel_code(refusal: SourceRefused) -> wire::ChannelErrorCode {
    use wire::ChannelErrorCode as Code;
    match refusal {
        SourceRefused::Source(SourceError::NotFound) => Code::ChannelIssuesSourceNotFound,
        SourceRefused::Source(SourceError::NotConnected) => Code::ChannelIssuesSourceNotConnected,
        SourceRefused::Source(SourceError::Unauthorized) => Code::ChannelIssuesSourceUnauthorized,
        SourceRefused::Source(SourceError::Unreachable | SourceError::RateLimited) => {
            Code::ChannelIssuesSourceUnreachable
        }
        SourceRefused::NotExternal
        | SourceRefused::Pending
        | SourceRefused::Stale
        | SourceRefused::Unavailable => Code::ChannelStorageUnavailable,
    }
}

#[cfg(test)]
#[path = "../../tests/product/issue_source.rs"]
mod tests;
