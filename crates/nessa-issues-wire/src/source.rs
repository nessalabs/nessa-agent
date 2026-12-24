use nessa_contract_work::shapes::{IssueErrorCode as Code, IssueSourceResult, IssueSyncStatus};
use nessa_issues::application::{
    RunnerState, SourceError, SourceKind, SourceRefused, SourceState, SourceView,
};
use nessa_issues::domain::{GithubRepo, ProjectId};
use nessa_product_values::shapes::{IssueSource, IssueSourceView};

use crate::{millis, Malformed};

pub fn repository(source: &IssueSource) -> Result<Option<GithubRepo>, Malformed> {
    if source.provider_id.is_some() {
        return Err(Malformed);
    }
    match (source.kind.as_str(), source.repository.as_deref()) {
        ("nessa", None) => Ok(None),
        ("github", Some(repository)) => GithubRepo::parse(repository)
            .map(Some)
            .map_err(|_| Malformed),
        _ => Err(Malformed),
    }
}

pub fn source_error_code(refusal: SourceRefused) -> Code {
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

pub fn source_view(view: &SourceView) -> IssueSourceView {
    let (kind, repository, repository_id) = match &view.kind {
        SourceKind::Nessa => ("nessa", None, None),
        SourceKind::Provider(_) => ("provider", None, None),
        SourceKind::Github(github) => (
            "github",
            Some(github.name.to_string()),
            Some(github.repo_id),
        ),
    };
    IssueSourceView {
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

pub fn sync_status(view: &SourceView) -> IssueSyncStatus {
    let row = view.row.as_ref();
    IssueSyncStatus {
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

pub fn source_result(project: &ProjectId, view: &SourceView) -> IssueSourceResult {
    IssueSourceResult {
        available_provider: None,
        project_id: project.as_str().to_owned(),
        source: source_view(view),
        sync: sync_status(view),
    }
}
