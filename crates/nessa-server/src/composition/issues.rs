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
) -> Option<Arc<IssuesService>> {
    let root = super::local_auth::conversation_root(namespace);
    let path = root.join("issues.sqlite3");
    let opened = nessa_local_storage::create_directory(&root)
        .map_err(|error| error.to_string())
        .and_then(|()| LocalIssueStore::open(&path).map_err(|error| format!("{error:?}")));
    let store = match opened {
        Ok(store) => Arc::new(store),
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
    let service = IssuesService::new(store, Arc::new(policy), clock).with_sources(sources.clone());
    let _ = feed.0.set(service.clone());
    if tokio::runtime::Handle::try_current().is_ok() {
        tokio::spawn(timer(sources));
    }
    Some(Arc::new(service))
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

        /// Issues `per_page` at a time, page `page`. An answer too large to
        /// take is read again as smaller pages that cover exactly the same
        /// entries, down to the smallest page, so one large body never fails
        /// the sync.
        fn page<'a>(
            &'a self,
            repository: &'a GithubRepository,
            since: Option<i64>,
            page: u32,
            per_page: u32,
        ) -> std::pin::Pin<
            Box<dyn std::future::Future<Output = Result<Vec<Value>, SourceError>> + Send + 'a>,
        > {
            Box::pin(async move {
                let kind = GithubReadKind::IssuesSince {
                    since,
                    page,
                    per_page,
                };
                match self.read(repository, kind).await {
                    Ok(Value::Array(entries)) => Ok(entries),
                    Ok(_) => Err(SourceError::Unreachable),
                    Err(GithubReadError::Api(GithubReadFailure::TooLarge)) => {
                        let Some((first, count, size)) = split(page, per_page) else {
                            return Err(SourceError::Unreachable);
                        };
                        let mut entries = Vec::new();
                        for smaller in first..first + count {
                            let part = self.page(repository, since, smaller, size).await?;
                            let short = part.len() < size as usize;
                            entries.extend(part);
                            if short {
                                break;
                            }
                        }
                        Ok(entries)
                    }
                    Err(error) => Err(source_error(error)),
                }
            })
        }
    }

    /// The smaller pages that hold exactly what page `page` of `per_page`
    /// holds: the first of them, how many, and their size. The size divides
    /// `per_page`, so they start and end where the larger page does; `None`
    /// once no smaller page of at least the smallest size fits.
    pub(super) fn split(page: u32, per_page: u32) -> Option<(u32, u32, u32)> {
        let size = (GithubReadKind::MIN_PER_PAGE..per_page)
            .rev()
            .find(|size| per_page.is_multiple_of(*size))?;
        let count = per_page / size;
        Some(((page - 1) * count + 1, count, size))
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

    /// One page of GitHub's answer as issues, pull requests left out, and
    /// whether it was full (counting the pull requests GitHub lists too).
    pub(super) fn changed_page(
        entries: &[Value],
        per_page: usize,
    ) -> Result<ChangedPage, SourceError> {
        let mut issues = Vec::with_capacity(entries.len());
        let mut listed_through = None;
        for entry in entries {
            let text = |key: &str| entry.get(key).and_then(Value::as_str);
            if entry.get("pull_request").is_some() {
                // Left out, but the read has been past it.
                if let Some(at) = text("updated_at").and_then(parse_rfc3339) {
                    listed_through = Some(listed_through.map_or(at, |was: i64| was.max(at)));
                }
                continue;
            }
            let number = entry
                .get("number")
                .and_then(Value::as_u64)
                .filter(|number| *number > 0)
                .ok_or(SourceError::Unreachable)?;
            issues.push(OutsideIssue {
                number,
                title: text("title").ok_or(SourceError::Unreachable)?.to_owned(),
                body: text("body").unwrap_or("").to_owned(),
                state: state(entry)?,
                updated_at: text("updated_at")
                    .and_then(parse_rfc3339)
                    .ok_or(SourceError::Unreachable)?,
                url: text("html_url").unwrap_or("").to_owned(),
            });
        }
        let latest = issues.iter().map(|issue| issue.updated_at).max();
        Ok(ChangedPage {
            listed_through: listed_through.max(latest),
            issues,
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

        fn changed(&self, id: u64, since: Option<i64>, page: u32) -> SourceFuture<'_, ChangedPage> {
            Box::pin(async move {
                let repository = GithubRepository::by_id(id).map_err(|_| SourceError::NotFound)?;
                let per_page = GithubReadKind::ISSUES_PER_PAGE;
                let entries = self.page(&repository, since, page, per_page).await?;
                changed_page(&entries, per_page as usize)
            })
        }

        fn issue(&self, id: u64, number: u64) -> SourceFuture<'_, Look> {
            Box::pin(async move {
                let repository = GithubRepository::by_id(id).map_err(|_| SourceError::NotFound)?;
                match self.read(&repository, GithubReadKind::Issue(number)).await {
                    Ok(answer) => Ok(Look::Found(state(&answer)?)),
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
    use super::github_source::{changed_page, identity, split, state};
    use nessa_issues::application::{OutsideState, SourceError};
    use serde_json::json;

    #[test]
    fn a_split_page_covers_exactly_the_entries_of_the_larger_one() {
        fn entries(page: u32, per_page: u32) -> std::ops::Range<u32> {
            (page - 1) * per_page..page * per_page
        }
        for page in 1..=10 {
            let mut pages = vec![(page, 50)];
            // Split down as far as it goes, every time.
            while let Some(&(at, size)) = pages.first() {
                let Some((first, count, smaller)) = split(at, size) else {
                    break;
                };
                assert_eq!(count * smaller, size);
                pages = pages
                    .iter()
                    .flat_map(|&(at, size)| {
                        let (first, count, smaller) = split(at, size).unwrap();
                        (first..first + count).map(move |part| (part, smaller))
                    })
                    .collect();
                assert_eq!(pages[0].0, first);
            }
            let covered: Vec<u32> = pages
                .iter()
                .flat_map(|&(at, size)| entries(at, size))
                .collect();
            assert_eq!(covered, entries(page, 50).collect::<Vec<_>>());
            assert!(pages.iter().all(|&(at, size)| size == 5 && at <= 100));
        }
        assert_eq!(split(1, 5), None, "five is the smallest page");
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
        assert_eq!(
            page.listed_through,
            Some(1_795_990_291),
            "the latest listed, the pull request's time counted too"
        );
        let only_pulls = json!([
            {"number": 4, "pull_request": {}, "updated_at": "2026-11-29T22:11:30Z"},
        ]);
        let page = changed_page(only_pulls.as_array().unwrap(), 1).unwrap();
        assert!(page.issues.is_empty());
        assert_eq!(page.listed_through, Some(1_795_990_290));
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
