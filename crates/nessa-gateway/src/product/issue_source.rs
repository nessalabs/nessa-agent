//! Where a project takes its issues from, on the wire: `issue.readSource`,
//! `issue.setSource` and `issue.sync`, and the `issues` a `channel.create`
//! names (nessa-agent#1540, phase B). What a source change and a sync do is
//! `nessa_issues::application::IssueSources`'; this file checks the caller
//! may use the project and turns values into the wire's and back.
//!
//! The statechart is `docs/state/services/gateway/issue-source-sync.md`.
//!
//! ```text
//! readSource ──▶ project the caller may use? ── arm it if pending ──▶ view
//!            └─ no, but an own pending row ──▶ view   └─ neither ──▶ issue_not_permitted
//! setSource  ──▶ the same check ──▶ IssueSources::set (resolves the repo first) ──▶ view
//! sync       ──▶ the same check ──▶ arm if pending ──▶ IssueSources::sync ──▶ status, at once
//! ```
use super::socket::{failure, success};
use super::state::ProductRouteState;
use nessa_auth::application::session::AuthenticatedSession;
use nessa_issues::application::{
    IssueSources, RunnerState, SourceError, SourceKind, SourceRefused, SourceState, SourceView,
};
use nessa_issues::domain::{GithubRepo, Owner, ProjectId};
use nessa_protocol::product::generated as wire;
use nessa_protocol::protocol::{OutgoingMessage, RequestFrame};
use std::sync::Arc;

/// The source methods' answer, or `None` for any other method.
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

    /// Whether the project is a channel the caller may use, asked as every
    /// other `issue.*` method asks it.
    async fn admitted(&self, project: &ProjectId) -> Result<bool, wire::IssueErrorCode> {
        super::issues::project_allowed(self.state, self.session, &self.frame.id, project).await
    }

    /// The project named, once the caller may use it or has its own pending
    /// row for it. A project that exists has a pending row of its armed.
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
        let project = self.project(&params.project_id).await?;
        let view = self
            .sources
            .set(
                self.owner.clone(),
                project.clone(),
                repository,
                params.source_version,
            )
            .await
            .map_err(refused)?;
        json(&source_result(&project, &view))
    }

    async fn sync(&self) -> Answer {
        let params: wire::IssueSyncParams = self.params()?;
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

/// The repository a wire source names, or `None` for Nessa's own.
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

/// How each refusal of a source request is told.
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

/// The source as the wire shows it.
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

/// How the project's syncs stand, as the wire shows it.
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

/// Why a `channel.create` that names `issues` made nothing.
pub(super) enum CreateRefused {
    Invalid,
    Source(wire::ChannelErrorCode),
    Channel(crate::conversation::application::ChannelError),
}

/// `channel.create` with the project's issue source (contract-source §3):
/// a retry is answered from what was made and its `issues` ignored; a new
/// GitHub source is resolved and kept pending under the id the channel will
/// have, then armed once the channel is made, or dropped when it is not. A
/// gateway that stops between the two leaves it pending until a
/// `readSource` or `sync` arms it, or the day-old sweep removes it.
pub(super) async fn create_channel(
    state: &ProductRouteState,
    caller: crate::conversation::application::ConversationCaller,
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
    let owner = Owner::new(caller.organization_id.clone(), caller.principal_id.clone());
    let id = ConversationService::channel_id(&caller, &request_id);
    let project = ProjectId::new(id.as_str()).map_err(|_| CreateRefused::Invalid)?;
    // Creates under one request take turns from here to the end, Nessa's
    // own source included, so only the first chooses the source.
    let _making = match &sources {
        Some(sources) => Some(sources.making(owner.clone(), project.clone()).await),
        None => None,
    };
    let retry = conversations
        .channel_by_request(&caller, &request_id)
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
        .create_channel(caller, request_id, request)
        .await
    {
        Ok(channel) => channel,
        Err(error) => {
            if pending.is_some() {
                if let Some(sources) = &sources {
                    // The sweep removes it a day on if this fails too.
                    let _ = sources.drop_pending(owner, project).await;
                }
            }
            return Err(CreateRefused::Channel(error));
        }
    };
    let view = match (&sources, pending) {
        // Armed as the kind asked for even when another create under this
        // request, refused, dropped the pending row meanwhile.
        (Some(sources), Some(kind)) => sources.arm_made(owner, project, kind).await.ok(),
        (Some(sources), None) => sources.view(owner, project).await.ok(),
        (None, _) => None,
    };
    // Told only for a source other than Nessa's own, as the wire says.
    let view = view.filter(|view| !matches!(view.kind, SourceKind::Nessa));
    Ok((channel, view.as_ref().map(source_view)))
}

/// How a refused source is told on `channel.create`.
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
