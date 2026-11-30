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
use nessa_issues::application::{ExternalIssues, IssueSources, IssuesService, SourceNotifier};
use nessa_issues::domain::{Owner, ProjectId};
use nessa_issues::infrastructure::{
    cedar::CedarIssuePolicyEvaluator, LocalIssueStore, SystemWallClock,
};
use std::{
    path::Path,
    sync::{Arc, OnceLock},
};

/// The issues service, and the outbox its comments' notes wait in, over
/// one store.
#[derive(Clone)]
pub(super) struct ComposedIssues {
    pub(super) service: Arc<IssuesService>,
    /// Only the Unix composition runs the relay that reads it.
    #[cfg(unix)]
    pub(super) outbox: Arc<dyn nessa_issues::application::NoteOutbox>,
}

/// Tells the issue feed of a project whose source or sync changed: wakes
/// the service's followers of it.
#[derive(Default)]
struct FeedWake(OnceLock<IssuesService>);

impl SourceNotifier for FeedWake {
    fn source_changed(&self, owner: &Owner, project: &ProjectId) {
        if let Some(service) = self.0.get() {
            service.wake(owner, project);
        }
    }
}

/// The issues service over `namespace`'s store, or `None` when it cannot
/// open. Projects may take their issues from GitHub through `external`;
/// their syncs are woken every minute by the timer this starts.
pub(super) fn compose(
    namespace: &Path,
    external: Option<Arc<dyn ExternalIssues>>,
) -> Option<ComposedIssues> {
    let root = super::local_auth::conversation_root(namespace);
    let path = root.join("issues.sqlite3");
    let opened = nessa_local_storage::create_directory(&root)
        .map_err(|error| error.to_string())
        .and_then(|()| {
            LocalIssueStore::open_or_set_aside(&path).map_err(|error| format!("{error:?}"))
        });
    let store = match opened {
        Ok((store, aside)) => {
            if let Some(aside) = aside {
                tracing::warn!(
                    kept = %aside.display(),
                    "the issue store was from an older version; it was kept aside and a new one opened"
                );
            }
            Arc::new(store)
        }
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
    let feed = Arc::new(FeedWake::default());
    let clock = Arc::new(SystemWallClock);
    let sources = IssueSources::new(
        store.clone(),
        store.clone(),
        external,
        clock.clone(),
        feed.clone(),
    );
    let service =
        IssuesService::new(store.clone(), Arc::new(policy), clock).with_sources(sources.clone());
    let _ = feed.0.set(service.clone());
    if tokio::runtime::Handle::try_current().is_ok() {
        tokio::spawn(timer(sources));
    }
    Some(ComposedIssues {
        service: Arc::new(service),
        #[cfg(unix)]
        outbox: store,
    })
}

/// Wake GitHub projects' syncs on their turns, a minute at a time, for the
/// gateway's life.
async fn timer(sources: Arc<IssueSources>) {
    let mut minute = 0;
    loop {
        if let Err(error) = sources.tick(minute).await {
            tracing::warn!(?error, "the issue sync timer could not read the sources");
        }
        nessa_timer::clock::sleep(std::time::Duration::from_secs(60)).await;
        minute += 1;
    }
}

#[cfg(unix)]
pub(super) use github_source::GithubIssueSource;

#[cfg(unix)]
mod github_source {
    use crate::github::application::{GithubConnections, GithubReadError, GithubReadFailure};
    use crate::github::domain::{parse_rfc3339, GithubReadKind, GithubRepository};
    use nessa_issues::application::{
        ChangedPage, ExternalIssues, Look, OutsideIssue, OutsideState, RepoIdentity, SourceError,
        SourceFuture,
    };
    use nessa_issues::domain::GithubRepo;
    use serde_json::Value;
    use std::sync::Arc;
    use tokio::sync::watch;

    /// A GitHub repository's issues, read through the gateway's GitHub
    /// sign-in, which only ever reads. Every read but the first names the
    /// repository by its id.
    pub(in crate::composition) struct GithubIssueSource {
        connections: Arc<GithubConnections>,
    }

    impl GithubIssueSource {
        pub(in crate::composition) fn new(connections: Arc<GithubConnections>) -> Arc<Self> {
            Arc::new(Self { connections })
        }

        async fn read(
            &self,
            repository: &GithubRepository,
            kind: GithubReadKind,
        ) -> Result<Value, GithubReadError> {
            // The sync's own read: nothing cancels it but the gateway going away.
            let (_running, stop) = watch::channel(false);
            self.connections
                .read_repository(repository, kind, stop)
                .await
        }

        /// One page of the issues changed since `since`, oldest created
        /// first, from entry `offset` on, and the page size it was read
        /// at. The largest size that starts a page at `offset` is asked
        /// first; an answer too large to take is asked again at the next
        /// smaller one, so one large body never fails the sync.
        async fn page_at(
            &self,
            repository: &GithubRepository,
            since: Option<i64>,
            offset: u32,
        ) -> Result<(Vec<Value>, u32), SourceError> {
            for per_page in sizes_at(offset) {
                let kind = GithubReadKind::IssuesSince {
                    since,
                    page: offset / per_page + 1,
                    per_page,
                };
                match self.read(repository, kind).await {
                    Ok(Value::Array(entries)) => return Ok((entries, per_page)),
                    Ok(_) => return Err(SourceError::Unreachable),
                    Err(GithubReadError::Api(GithubReadFailure::TooLarge)) => continue,
                    Err(error) => return Err(source_error(error)),
                }
            }
            Err(SourceError::Unreachable)
        }
    }

    /// The page sizes a page starting at entry `offset` can be read at,
    /// largest first: each one `offset` is a whole number of pages of.
    pub(super) fn sizes_at(offset: u32) -> impl Iterator<Item = u32> {
        [
            GithubReadKind::ISSUES_PER_PAGE,
            25,
            10,
            GithubReadKind::MIN_PER_PAGE,
        ]
        .into_iter()
        .filter(move |size| offset.is_multiple_of(*size))
    }

    fn source_error(error: GithubReadError) -> SourceError {
        match error {
            GithubReadError::NotConnected => SourceError::NotConnected,
            GithubReadError::Api(GithubReadFailure::NotFound) => SourceError::NotFound,
            GithubReadError::Api(GithubReadFailure::Unauthorized) => SourceError::Unauthorized,
            GithubReadError::Api(GithubReadFailure::RateLimited) => SourceError::RateLimited,
            GithubReadError::Cancelled
            | GithubReadError::Api(
                GithubReadFailure::Unreachable
                | GithubReadFailure::Moved
                | GithubReadFailure::TooLarge
                | GithubReadFailure::InvalidAnswer,
            ) => SourceError::Unreachable,
        }
    }

    /// A repository as GitHub describes it: its id and `owner/name`.
    pub(super) fn identity(answer: &Value) -> Result<RepoIdentity, SourceError> {
        let id = answer
            .get("id")
            .and_then(Value::as_u64)
            .filter(|id| *id > 0)
            .ok_or(SourceError::Unreachable)?;
        let name = answer
            .get("full_name")
            .and_then(Value::as_str)
            .and_then(|name| GithubRepo::parse(name).ok())
            .ok_or(SourceError::Unreachable)?;
        Ok(RepoIdentity { id, name })
    }

    pub(super) fn state(entry: &Value) -> Result<OutsideState, SourceError> {
        match (
            entry.get("state").and_then(Value::as_str),
            entry.get("state_reason").and_then(Value::as_str),
        ) {
            (Some("open"), _) => Ok(OutsideState::Open),
            (Some("closed"), Some("not_planned")) => Ok(OutsideState::NotPlanned),
            (Some("closed"), _) => Ok(OutsideState::Closed),
            _ => Err(SourceError::Unreachable),
        }
    }

    /// One issue as GitHub describes it.
    /// The number GitHub gives a listed entry, issue or pull request.
    fn number(entry: &Value) -> Result<u64, SourceError> {
        entry
            .get("number")
            .and_then(Value::as_u64)
            .filter(|number| *number > 0)
            .ok_or(SourceError::Unreachable)
    }

    pub(super) fn outside(entry: &Value) -> Result<OutsideIssue, SourceError> {
        let text = |key: &str| entry.get(key).and_then(Value::as_str);
        Ok(OutsideIssue {
            number: number(entry)?,
            title: text("title").ok_or(SourceError::Unreachable)?.to_owned(),
            body: text("body").unwrap_or("").to_owned(),
            state: state(entry)?,
            updated_at: text("updated_at")
                .and_then(parse_rfc3339)
                .ok_or(SourceError::Unreachable)?,
            url: text("html_url").unwrap_or("").to_owned(),
        })
    }

    /// One page of GitHub's answer as issues, pull requests left out, how
    /// many entries it listed with them, and whether it was full.
    pub(super) fn changed_page(
        entries: &[Value],
        per_page: usize,
    ) -> Result<ChangedPage, SourceError> {
        let issues = entries
            .iter()
            .filter(|entry| entry.get("pull_request").is_none())
            .map(outside)
            .collect::<Result<Vec<_>, _>>()?;
        Ok(ChangedPage {
            issues,
            listed: u32::try_from(entries.len()).map_err(|_| SourceError::Unreachable)?,
            last: entries.last().map(number).transpose()?,
            full: entries.len() >= per_page,
        })
    }

    impl ExternalIssues for GithubIssueSource {
        fn resolve(&self, name: &GithubRepo) -> SourceFuture<'_, RepoIdentity> {
            let repository = GithubRepository::new(name.owner(), name.repository());
            Box::pin(async move {
                let repository = repository.map_err(|_| SourceError::NotFound)?;
                match self.read(&repository, GithubReadKind::Repository).await {
                    Ok(answer) => identity(&answer),
                    // A renamed repository answers its old name with a
                    // redirect: the person picks it by its name now.
                    Err(GithubReadError::Api(GithubReadFailure::Moved)) => {
                        Err(SourceError::NotFound)
                    }
                    Err(error) => Err(source_error(error)),
                }
            })
        }

        fn repository(&self, id: u64) -> SourceFuture<'_, RepoIdentity> {
            Box::pin(async move {
                let repository = GithubRepository::by_id(id).map_err(|_| SourceError::NotFound)?;
                let answer = self
                    .read(&repository, GithubReadKind::Repository)
                    .await
                    .map_err(source_error)?;
                identity(&answer)
            })
        }

        fn changed(
            &self,
            id: u64,
            since: Option<i64>,
            offset: u32,
        ) -> SourceFuture<'_, ChangedPage> {
            Box::pin(async move {
                let repository = GithubRepository::by_id(id).map_err(|_| SourceError::NotFound)?;
                let (entries, per_page) = self.page_at(&repository, since, offset).await?;
                changed_page(&entries, per_page as usize)
            })
        }

        fn number_before(
            &self,
            id: u64,
            since: Option<i64>,
            offset: u32,
        ) -> SourceFuture<'_, Option<u64>> {
            Box::pin(async move {
                let Some(per_page) = sizes_at(offset).last().filter(|_| offset > 0) else {
                    return Ok(None);
                };
                let repository = GithubRepository::by_id(id).map_err(|_| SourceError::NotFound)?;
                // The smallest page that ends just before `offset`.
                let kind = GithubReadKind::IssuesSince {
                    since,
                    page: offset / per_page,
                    per_page,
                };
                match self.read(&repository, kind).await {
                    Ok(Value::Array(entries)) if entries.len() == per_page as usize => {
                        entries.last().map(number).transpose()
                    }
                    // Fewer than a page: entries went, and the one before
                    // `offset` is not there.
                    Ok(Value::Array(_)) => Ok(None),
                    Ok(_) => Err(SourceError::Unreachable),
                    Err(error) => Err(source_error(error)),
                }
            })
        }

        fn issue(&self, id: u64, number: u64) -> SourceFuture<'_, Look> {
            Box::pin(async move {
                let repository = GithubRepository::by_id(id).map_err(|_| SourceError::NotFound)?;
                match self.read(&repository, GithubReadKind::Issue(number)).await {
                    Ok(answer) => Ok(Look::Found(outside(&answer)?)),
                    Err(GithubReadError::Api(GithubReadFailure::NotFound)) => Ok(Look::Missing),
                    Err(GithubReadError::Api(GithubReadFailure::Moved)) => Ok(Look::Moved),
                    Err(error) => Err(source_error(error)),
                }
            })
        }
    }
}

#[cfg(all(test, unix))]
mod tests {
    use super::github_source::{changed_page, identity, sizes_at, state};
    use nessa_issues::application::{OutsideState, SourceError};
    use serde_json::json;

    #[test]
    fn a_page_is_read_at_a_size_it_starts_a_whole_page_of() {
        assert_eq!(sizes_at(0).collect::<Vec<_>>(), [50, 25, 10, 5]);
        assert_eq!(sizes_at(75).collect::<Vec<_>>(), [25, 5]);
        assert_eq!(sizes_at(30).collect::<Vec<_>>(), [10, 5]);
        assert_eq!(sizes_at(5).collect::<Vec<_>>(), [5]);
        // Each size starts its page exactly at the offset.
        for offset in (0..500).step_by(5) {
            for size in sizes_at(offset) {
                assert_eq!((offset / size) * size, offset);
            }
        }
    }

    #[test]
    fn a_page_keeps_issues_and_leaves_pull_requests_out() {
        let answer = json!([
            {"number": 3, "title": "Fix export", "body": "Safari", "state": "open",
             "updated_at": "2026-11-29T22:11:29Z", "html_url": "https://github.com/a/b/issues/3"},
            {"number": 4, "title": "A pull request", "pull_request": {}, "state": "open",
             "updated_at": "2026-11-29T22:11:30Z"},
            {"number": 5, "title": "No body", "body": null, "state": "closed",
             "state_reason": "not_planned", "updated_at": "2026-11-29T22:11:31Z"},
        ]);
        let page = changed_page(answer.as_array().unwrap(), 3).unwrap();
        assert!(page.full, "the pull request counts toward a full page");
        let numbers: Vec<_> = page.issues.iter().map(|issue| issue.number).collect();
        assert_eq!(numbers, [3, 5]);
        assert_eq!(page.issues[1].body, "");
        assert_eq!(page.issues[1].state, OutsideState::NotPlanned);
        assert_eq!(page.issues[0].updated_at, 1_795_990_289);
        assert_eq!(page.listed, 3, "the pull request counts toward the offset");
        assert_eq!(page.last, Some(5));
        let only_pulls = json!([
            {"number": 4, "pull_request": {}, "updated_at": "2026-11-29T22:11:30Z"},
        ]);
        let page = changed_page(only_pulls.as_array().unwrap(), 1).unwrap();
        assert!(page.issues.is_empty());
        assert_eq!((page.listed, page.full), (1, true));
        assert_eq!(page.last, Some(4), "a pull request can be the last entry");
        assert!(!changed_page(answer.as_array().unwrap(), 50).unwrap().full);
        for bad in [
            json!([{"number": 0, "title": "x", "state": "open", "updated_at": "2026-11-29T22:11:29Z"}]),
            json!([{"number": 1, "title": "x", "state": "open", "updated_at": "yesterday"}]),
            json!([{"number": 1, "title": "x", "state": "merged", "updated_at": "2026-11-29T22:11:29Z"}]),
        ] {
            assert_eq!(
                changed_page(bad.as_array().unwrap(), 50),
                Err(SourceError::Unreachable)
            );
        }
        assert_eq!(state(&json!({"state": "closed"})), Ok(OutsideState::Closed));
    }

    #[test]
    fn a_repository_is_its_id_and_full_name() {
        let read = identity(&json!({"id": 9, "full_name": "nessalabs/nessa-agent"})).unwrap();
        assert_eq!(
            (read.id, read.name.to_string()),
            (9, "nessalabs/nessa-agent".to_owned())
        );
        assert_eq!(
            identity(&json!({"id": 0, "full_name": "a/b"})),
            Err(SourceError::Unreachable)
        );
    }
}
