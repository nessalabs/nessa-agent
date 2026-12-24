use nessa_issues::application::{
    GithubSource, RunnerState, SourceError, SourceKind, SourceRefused, SourceRow, SourceState,
    SourceView, SyncOutcome,
};
use nessa_issues::domain::{GithubRepo, ProjectId};
use nessa_issues_wire::{repository, source_error_code, source_result, source_view, Malformed};
use serde_json::json;

fn row(kind: SourceKind, state: SourceState) -> SourceRow {
    SourceRow {
        provider_revision: None,
        kind,
        state,
        version: 3,
        synced_at: None,
        outcome: Some(SyncOutcome::Paging),
        attempted_at: Some(1_795_990_289_000),
        pending_since: None,
    }
}

fn github() -> SourceKind {
    SourceKind::Github(GithubSource {
        repo_id: 9001,
        name: GithubRepo::parse("nessalabs/nessa-agent").unwrap(),
    })
}

#[test]
fn a_project_without_a_source_row_reads_as_nessa_armed_and_off_at_version_zero() {
    let view = SourceView {
        kind: SourceKind::Nessa,
        state: SourceState::Armed,
        runner: RunnerState::Off,
        row: None,
    };
    let project = ProjectId::new("default").unwrap();
    assert_eq!(
        serde_json::to_value(source_result(&project, &view)).unwrap(),
        json!({
            "projectId": "default",
            "source": {"kind": "nessa", "state": "armed"},
            "sync": {"state": "off", "sourceVersion": 0}
        })
    );
}

#[test]
fn a_github_source_paging_its_first_read_names_its_repo_id_and_how_far_it_read() {
    let view = SourceView {
        kind: github(),
        state: SourceState::Armed,
        runner: RunnerState::Syncing,
        row: Some(row(github(), SourceState::Armed)),
    };
    let project = ProjectId::new("default").unwrap();
    assert_eq!(
        serde_json::to_value(source_result(&project, &view)).unwrap(),
        json!({
            "projectId": "default",
            "source": {
                "kind": "github",
                "repository": "nessalabs/nessa-agent",
                "repositoryId": 9001,
                "state": "armed"
            },
            "sync": {
                "state": "syncing",
                "sourceVersion": 3,
                "lastOutcome": "paging",
                "lastAttemptAt": 1_795_990_289_000u64
            }
        })
    );
    let pending = SourceView {
        kind: github(),
        state: SourceState::Pending,
        runner: RunnerState::Off,
        row: Some(row(github(), SourceState::Pending)),
    };
    assert_eq!(source_view(&pending).state, "pending");
}

#[test]
fn a_wire_source_names_nessa_alone_or_github_with_its_repository() {
    let source = |kind: &str, repository: Option<&str>| nessa_product_values::shapes::IssueSource {
        kind: kind.to_owned(),
        provider_id: None,
        repository: repository.map(str::to_owned),
    };
    assert_eq!(repository(&source("nessa", None)), Ok(None));
    assert_eq!(
        repository(&source("github", Some("nessalabs/nessa-agent"))),
        Ok(Some(GithubRepo::parse("nessalabs/nessa-agent").unwrap()))
    );
    for bad in [
        source("nessa", Some("nessalabs/nessa-agent")),
        source("github", None),
        source("github", Some("not a repo")),
        source("linear", Some("a/b")),
    ] {
        assert_eq!(repository(&bad), Err(Malformed));
    }
}

#[test]
fn each_source_refusal_has_its_code_on_the_issue_methods() {
    for (refusal, code) in [
        (SourceRefused::NotExternal, "issue_project_not_external"),
        (SourceRefused::Pending, "issue_source_pending"),
        (SourceRefused::Stale, "issue_source_stale"),
        (
            SourceRefused::Source(SourceError::NotConnected),
            "issue_source_not_connected",
        ),
        (
            SourceRefused::Source(SourceError::NotFound),
            "issue_source_not_found",
        ),
        (
            SourceRefused::Source(SourceError::Unauthorized),
            "issue_source_unauthorized",
        ),
        (
            SourceRefused::Source(SourceError::Unreachable),
            "issue_source_unreachable",
        ),
        (
            SourceRefused::Source(SourceError::RateLimited),
            "issue_source_unreachable",
        ),
        (SourceRefused::Unavailable, "issues_unavailable"),
    ] {
        assert_eq!(source_error_code(refusal).as_str(), code, "{refusal:?}");
    }
}
