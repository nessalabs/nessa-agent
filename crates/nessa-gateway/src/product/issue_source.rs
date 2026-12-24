use super::socket::{failure, success};
use super::state::ProductRouteState;
use nessa_auth::application::owner_moves::OwnersSteady;
use nessa_auth::application::ports::AccessHold;
use nessa_auth::application::session::AuthenticatedSession;
use nessa_auth::domain::Owner;
use nessa_issues::application::{
    IssueSources, RunnerState, SourceError, SourceKind, SourceRefused, SourceState, SourceView,
};
use nessa_issues::domain::{GithubRepo, ProjectId};

use nessa_contract_work::shapes::IssueErrorCode as Code;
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
            nessa_contract_work::shapes::IssueErrorCode::IssuesUnavailable.as_str(),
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
    sources: &'a Arc<IssueSources>,
    owner: &'a Owner,
    frame: &'a RequestFrame,
}

type Answer = Result<serde_json::Value, nessa_contract_work::shapes::IssueErrorCode>;

fn json<T: serde::Serialize>(value: &T) -> Answer {
    serde_json::to_value(value)
        .map_err(|_| nessa_contract_work::shapes::IssueErrorCode::IssuesUnavailable)
}

impl Call<'_> {
    fn params<T: serde::de::DeserializeOwned>(
        &self,
    ) -> Result<T, nessa_contract_work::shapes::IssueErrorCode> {
        serde_json::from_value(self.frame.params.clone())
            .map_err(|_| nessa_contract_work::shapes::IssueErrorCode::InvalidRequest)
    }

    async fn admitted(
        &self,
        project: &ProjectId,
    ) -> Result<bool, nessa_contract_work::shapes::IssueErrorCode> {
        super::issue_access::project_allowed(
            self.state,
            self.session,
            &self.frame.id,
            self.owner,
            super::issue_access::BoardAccess::Owner,
            project,
        )
        .await
    }

    async fn project(
        &self,
        id: &str,
    ) -> Result<ProjectId, nessa_contract_work::shapes::IssueErrorCode> {
        let project = ProjectId::new(id)
            .map_err(|_| nessa_contract_work::shapes::IssueErrorCode::InvalidRequest)?;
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
            Ok(false) => Err(nessa_contract_work::shapes::IssueErrorCode::IssueNotPermitted),
            Err(error) => Err(refused(error)),
        }
    }

    async fn read(&self) -> Answer {
        let params: nessa_contract_work::shapes::IssueReadSourceParams = self.params()?;
        let project = self.project(&params.project_id).await?;
        let view = self
            .sources
            .view(self.owner.clone(), project.clone())
            .await
            .map_err(refused)?;
        let mut result = source_result(&project, &view);
        if params.owner.is_none()
            && super::issue_access::requested_owner(self.session, None).as_ref() == Some(self.owner)
        {
            result.available_provider = super::provider_probe::available(
                self.state,
                self.session,
                &self.frame.id,
                &project,
                &view,
            )
            .await
            .unwrap_or_default();
        }
        json(&result)
    }

    async fn provider_change(
        &self,
        project: ProjectId,
        registration: Option<uuid::Uuid>,
        version: u64,
        guards: (AccessHold, OwnersSteady),
    ) -> Answer {
        let sources = Arc::clone(self.sources);
        let owner = self.owner.clone();
        let target = project.clone();
        let view = tokio::spawn(async move {
            let (_held, steady) = guards;
            let _turn = sources.making(owner.clone(), target.clone()).await;
            match registration {
                Some(id) => {
                    sources
                        .select_provider(owner, target, id, version, &steady)
                        .await
                }
                None => {
                    sources
                        .set(owner, target, None, Some(version), &steady)
                        .await
                }
            }
        })
        .await
        .map_err(|_| Code::IssuesUnavailable)?
        .map_err(refused)?;
        json(&source_result(&project, &view))
    }

    async fn set(&self) -> Answer {
        let params: nessa_contract_work::shapes::IssueSetSourceParams = self.params()?;
        if params.source.kind == "provider" {
            if params.source.repository.is_some()
                || serde_json::to_value(&params).ok().as_ref() != Some(&self.frame.params)
            {
                return Err(Code::InvalidRequest);
            }
            let version = params.source_version.ok_or(Code::InvalidRequest)?;
            let provider = params.source.provider_id.ok_or(Code::InvalidRequest)?;
            let probe = self
                .state
                .probe_for(self.session)
                .ok_or(Code::IssueNotPermitted)?;
            let binding = probe
                .binding
                .as_ref()
                .filter(|b| b.provider_id == provider && b.project.as_str() == params.project_id)
                .ok_or(Code::IssueNotPermitted)?;
            if super::issue_access::requested_owner(self.session, None).as_ref() != Some(self.owner)
            {
                return Err(Code::IssueNotPermitted);
            }
            let guards = super::provider_probe::check(
                self.state,
                self.session,
                &self.frame.id,
                probe.clone(),
                Some(version),
            )
            .await
            .map_err(provider_error)?
            .ok_or(Code::IssuesUnavailable)?;
            return self
                .provider_change(
                    binding.project.clone(),
                    Some(binding.registration),
                    version,
                    guards,
                )
                .await;
        }
        let repository = repository(&params.source)?;
        let steady = self.state.owner_moves().steady().await;
        let project = self.project(&params.project_id).await?;
        let current = self
            .sources
            .view(self.owner.clone(), project.clone())
            .await
            .map_err(refused)?;
        if params
            .source_version
            .is_some_and(|v| v != current.row.as_ref().map_or(0, |r| r.version))
        {
            return Err(Code::IssueSourceStale);
        }
        if matches!(current.kind, SourceKind::Provider(_)) {
            if repository.is_some()
                || super::issue_access::requested_owner(self.session, None).as_ref()
                    != Some(self.owner)
            {
                return Err(Code::IssueNotPermitted);
            }
            let version = params.source_version.ok_or(Code::IssueSourceStale)?;
            drop(steady);
            let guards = super::provider_probe::guarded(
                self.state,
                self.session,
                &self.frame.id,
                &project,
                super::provider_probe::Purpose::Release(version),
                None,
            )
            .await
            .map_err(provider_error)?;
            return self.provider_change(project, None, version, guards).await;
        }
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
        let params: nessa_contract_work::shapes::IssueSyncParams = self.params()?;
        if self.frame.params.get("providerSourceVersion").is_some() {
            let status = super::provider_board::sync(self.state, self.session, self.frame)
                .await
                .map_err(provider_error)?;
            return json(&nessa_contract_work::shapes::IssueSyncResult { status });
        }
        let _steady = self.state.owner_moves().steady().await;
        let project = self.project(&params.project_id).await?;
        let view = self
            .sources
            .sync(self.owner.clone(), project)
            .await
            .map_err(refused)?;
        json(&nessa_contract_work::shapes::IssueSyncResult {
            status: sync_status(&view),
        })
    }
}

fn provider_error(code: &str) -> Code {
    match code {
        "issue_source_stale" => Code::IssueSourceStale,
        "forbidden" | "unauthorized" => Code::IssueNotPermitted,
        _ => Code::IssuesUnavailable,
    }
}

pub(super) fn repository(
    source: &nessa_product_values::shapes::IssueSource,
) -> Result<Option<GithubRepo>, nessa_contract_work::shapes::IssueErrorCode> {
    if source.provider_id.is_some() {
        return Err(nessa_contract_work::shapes::IssueErrorCode::InvalidRequest);
    }
    match (source.kind.as_str(), source.repository.as_deref()) {
        ("nessa", None) => Ok(None),
        ("github", Some(repository)) => GithubRepo::parse(repository)
            .map(Some)
            .map_err(|_| nessa_contract_work::shapes::IssueErrorCode::InvalidRequest),
        _ => Err(nessa_contract_work::shapes::IssueErrorCode::InvalidRequest),
    }
}

pub(super) fn refused(refusal: SourceRefused) -> nessa_contract_work::shapes::IssueErrorCode {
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

pub(super) fn source_view(view: &SourceView) -> nessa_product_values::shapes::IssueSourceView {
    let (kind, repository, repository_id) = match &view.kind {
        SourceKind::Nessa => ("nessa", None, None),
        SourceKind::Provider(_) => ("provider", None, None),
        SourceKind::Github(github) => (
            "github",
            Some(github.name.to_string()),
            Some(github.repo_id),
        ),
    };
    nessa_product_values::shapes::IssueSourceView {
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

pub(super) fn sync_status(view: &SourceView) -> nessa_contract_work::shapes::IssueSyncStatus {
    let row = view.row.as_ref();
    nessa_contract_work::shapes::IssueSyncStatus {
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
    }
}

pub(super) fn source_result(
    project: &ProjectId,
    view: &SourceView,
) -> nessa_contract_work::shapes::IssueSourceResult {
    nessa_contract_work::shapes::IssueSourceResult {
        available_provider: None,
        project_id: project.as_str().to_owned(),
        source: source_view(view),
        sync: sync_status(view),
    }
}

pub(super) enum CreateRefused {
    Invalid,
    Source(nessa_product_values::shapes::ChannelErrorCode),
    Channel(crate::conversation::application::ChannelError),
}

pub(super) async fn create_channel(
    state: &ProductRouteState,
    caller: crate::conversation::application::ConversationCaller,
    owner: Owner,
    request_id: String,
    request: crate::conversation::domain::ChannelRequest,
    issues: Option<&nessa_product_values::shapes::IssueSource>,
) -> Result<
    (
        crate::conversation::domain::Channel,
        Option<nessa_product_values::shapes::IssueSourceView>,
    ),
    CreateRefused,
> {
    use crate::conversation::application::ConversationService;
    use nessa_product_values::shapes::ChannelErrorCode as Code;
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

fn channel_code(refusal: SourceRefused) -> nessa_product_values::shapes::ChannelErrorCode {
    use nessa_product_values::shapes::ChannelErrorCode as Code;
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
