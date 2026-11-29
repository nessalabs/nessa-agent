//! Issues (nessa-agent#1540), composed: one store beside the conversations,
//! the issue Cedar policies, and the wall clock. The gateway's `issue.*`
//! methods and the `IssueTools` built-in server share the one service.
//!
//! Issues are a feature of their own: when their store cannot open, the
//! gateway still starts and the methods answer `issues_unavailable`.
//!
//! A project may take its issues from a GitHub repository. Its issues are
//! read through the gateway's GitHub sign-in, which only ever reads
//! ([`GithubIssueSource`]).
use nessa_issues::application::IssuesService;
use nessa_issues::infrastructure::{
    cedar::CedarIssuePolicyEvaluator, LocalIssueStore, SystemWallClock,
};
use std::{path::Path, sync::Arc};

/// The issues service, and the outbox its comments' notes wait in, over
/// one store.
#[derive(Clone)]
pub(super) struct ComposedIssues {
    pub(super) service: Arc<IssuesService>,
    /// Only the Unix composition runs the relay that reads it.
    #[cfg(unix)]
    pub(super) outbox: Arc<dyn nessa_issues::application::NoteOutbox>,
}

/// The issues service over `namespace`'s store, or `None` when it cannot open.
pub(super) fn compose(
    namespace: &Path,
    external: Option<Arc<dyn nessa_issues::application::ExternalIssues>>,
) -> Option<ComposedIssues> {
    let root = super::local_auth::conversation_root(namespace);
    let path = root.join("issues.sqlite3");
    let opened = nessa_local_storage::create_directory(&root)
        .map_err(|error| error.to_string())
        .and_then(|()| LocalIssueStore::open(&path).map_err(|error| format!("{error:?}")));
    let store = match opened {
        Ok(store) => store,
        Err(reason) => {
            tracing::error!(%reason, "issues unavailable: the issue store did not open");
            return None;
        }
    };
    let policy = match CedarIssuePolicyEvaluator::new() {
        Ok(policy) => policy,
        Err(_) => {
            tracing::error!("issues unavailable: the issue policies did not load");
            return None;
        }
    };
    let store = Arc::new(store);
    let service = IssuesService::new(store.clone(), Arc::new(policy), Arc::new(SystemWallClock));
    Some(ComposedIssues {
        service: Arc::new(match external {
            Some(external) => service.with_external(external),
            None => service,
        }),
        #[cfg(unix)]
        outbox: store,
    })
}

#[cfg(unix)]
pub(super) use github_source::GithubIssueSource;

#[cfg(unix)]
mod github_source {
    use crate::github::application::{GithubConnections, GithubReadError, GithubReadFailure};
    use crate::github::domain::{GithubReadKind, GithubRepository};
    use nessa_issues::application::{
        ExternalIssues, OpenIssues, OutsideIssue, SourceError, SourceFuture,
    };
    use nessa_issues::domain::{ExternalIssue, ExternalProject};
    use serde_json::Value;
    use std::sync::Arc;
    use tokio::sync::watch;

    /// A GitHub repository's open issues, read a page at a time through the
    /// gateway's GitHub sign-in. Pull requests, which GitHub lists among
    /// issues, are left out.
    pub(in crate::composition) struct GithubIssueSource {
        connections: Arc<GithubConnections>,
    }

    impl GithubIssueSource {
        pub(in crate::composition) fn new(connections: Arc<GithubConnections>) -> Arc<Self> {
            Arc::new(Self { connections })
        }
    }

    fn source_error(error: GithubReadError) -> SourceError {
        match error {
            GithubReadError::NotConnected => SourceError::NotConnected,
            GithubReadError::Api(GithubReadFailure::NotFound) => SourceError::NotFound,
            GithubReadError::Api(GithubReadFailure::Unauthorized) => SourceError::Unauthorized,
            GithubReadError::Cancelled
            | GithubReadError::Api(GithubReadFailure::Unreachable)
            | GithubReadError::Api(GithubReadFailure::InvalidAnswer) => SourceError::Unreachable,
        }
    }

    /// One page of GitHub's answer: its issues, and how many entries it held.
    pub(super) fn page(
        repo: &nessa_issues::domain::GithubRepo,
        answer: &Value,
    ) -> Result<(Vec<OutsideIssue>, usize), SourceError> {
        let entries = answer.as_array().ok_or(SourceError::Unreachable)?;
        let mut issues = Vec::with_capacity(entries.len());
        for entry in entries {
            if entry.get("pull_request").is_some() {
                continue;
            }
            let number = entry
                .get("number")
                .and_then(Value::as_u64)
                .ok_or(SourceError::Unreachable)?;
            let title = entry
                .get("title")
                .and_then(Value::as_str)
                .ok_or(SourceError::Unreachable)?;
            let body = entry.get("body").and_then(Value::as_str).unwrap_or("");
            let reference = repo.issue(number).map_err(|_| SourceError::Unreachable)?;
            issues.push(OutsideIssue {
                issue: ExternalIssue::Github(reference),
                title: title.to_owned(),
                body: body.to_owned(),
            });
        }
        Ok((issues, entries.len()))
    }

    impl ExternalIssues for GithubIssueSource {
        fn open_issues(&self, project: &ExternalProject) -> SourceFuture<'_> {
            let ExternalProject::Github(repo) = project.clone();
            Box::pin(async move {
                let repository = GithubRepository::new(repo.owner(), repo.repository())
                    .map_err(|_| SourceError::NotFound)?;
                // A person's read: nothing cancels it but the gateway going away.
                let (_running, stop) = watch::channel(false);
                let mut issues = Vec::new();
                for number in 1..=GithubReadKind::MAX_ISSUE_PAGES {
                    let answer = self
                        .connections
                        .read_repository(
                            &repository,
                            GithubReadKind::OpenIssues(number),
                            stop.clone(),
                        )
                        .await
                        .map_err(source_error)?;
                    let (found, entries) = page(&repo, &answer)?;
                    issues.extend(found);
                    if entries < GithubReadKind::ISSUES_PER_PAGE {
                        return Ok(OpenIssues {
                            issues,
                            complete: true,
                        });
                    }
                }
                Ok(OpenIssues {
                    issues,
                    complete: false,
                })
            })
        }
    }
}

#[cfg(all(test, unix))]
mod tests {
    use super::github_source::page;
    use nessa_issues::application::SourceError;
    use nessa_issues::domain::GithubRepo;
    use serde_json::json;

    #[test]
    fn a_page_keeps_issues_and_leaves_pull_requests_out() {
        let repo = GithubRepo::parse("nessalabs/nessa-agent").unwrap();
        let answer = json!([
            {"number": 3, "title": "Fix export", "body": "Safari"},
            {"number": 4, "title": "A pull request", "pull_request": {}},
            {"number": 5, "title": "No body", "body": null},
        ]);
        let (issues, entries) = page(&repo, &answer).unwrap();
        assert_eq!(entries, 3);
        let references: Vec<_> = issues.iter().map(|i| i.issue.reference()).collect();
        assert_eq!(
            references,
            ["nessalabs/nessa-agent#3", "nessalabs/nessa-agent#5"]
        );
        assert_eq!(issues[1].body, "");
        assert_eq!(
            page(&repo, &json!({"message": "x"})),
            Err(SourceError::Unreachable)
        );
        assert_eq!(
            page(&repo, &json!([{"number": 0, "title": "x"}])),
            Err(SourceError::Unreachable)
        );
    }
}
