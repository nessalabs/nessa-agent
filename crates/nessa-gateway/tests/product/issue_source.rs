//! How a project's issue source and its syncs read on the wire, and how
//! each refusal is told.
use super::*;
use nessa_issues::application::{GithubSource, SourceRow, SyncOutcome};
use serde_json::json;

fn row(kind: SourceKind, state: SourceState) -> SourceRow {
    SourceRow {
        kind,
        state,
        version: 3,
        watermark: Some(1_795_990_289),
        scan: None,
        read: 120,
        synced_at: None,
        outcome: Some(SyncOutcome::Paging),
        attempted_at: Some(1_795_990_289_000),
        swept_at: None,
        sweep_after: 0,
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
                "lastAttemptAt": 1_795_990_289_000u64,
                "readSoFar": 120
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
    let source = |kind: &str, repository: Option<&str>| wire::IssueSource {
        kind: kind.to_owned(),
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
        assert_eq!(repository(&bad), Err(wire::IssueErrorCode::InvalidRequest));
    }
}

#[test]
fn each_source_refusal_has_its_code_on_issue_methods_and_on_channel_create() {
    for (refusal, issue, channel) in [
        (
            SourceRefused::NotExternal,
            "issue_project_not_external",
            "channel_storage_unavailable",
        ),
        (
            SourceRefused::Pending,
            "issue_source_pending",
            "channel_storage_unavailable",
        ),
        (
            SourceRefused::Stale,
            "issue_source_stale",
            "channel_storage_unavailable",
        ),
        (
            SourceRefused::Source(SourceError::NotConnected),
            "issue_source_not_connected",
            "channel_issues_source_not_connected",
        ),
        (
            SourceRefused::Source(SourceError::NotFound),
            "issue_source_not_found",
            "channel_issues_source_not_found",
        ),
        (
            SourceRefused::Source(SourceError::Unauthorized),
            "issue_source_unauthorized",
            "channel_issues_source_unauthorized",
        ),
        (
            SourceRefused::Source(SourceError::Unreachable),
            "issue_source_unreachable",
            "channel_issues_source_unreachable",
        ),
        (
            SourceRefused::Source(SourceError::RateLimited),
            "issue_source_unreachable",
            "channel_issues_source_unreachable",
        ),
        (
            SourceRefused::Unavailable,
            "issues_unavailable",
            "channel_storage_unavailable",
        ),
    ] {
        assert_eq!(refused(refusal).as_str(), issue, "{refusal:?}");
        assert_eq!(channel_code(refusal).as_str(), channel, "{refusal:?}");
    }
}
