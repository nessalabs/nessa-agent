use nessa_auth::domain::Owner;
use nessa_issues::application::{
    ExternalIssues, IssueSources, IssuesService, LinkedWorkNotifier, LinkedWorkReads,
    LinkedWorkSource, SourceNotifier,
};
use nessa_issues::domain::ProjectId;
use nessa_issues::infrastructure::{
    cedar::CedarIssuePolicyEvaluator, LocalIssueStore, SystemWallClock,
};
use std::{
    path::Path,
    sync::{Arc, OnceLock},
};

#[derive(Clone)]
pub(super) struct ComposedIssues {
    pub(super) service: Arc<IssuesService>,
    pub(super) store: Arc<LocalIssueStore>,
    #[cfg(unix)]
    pub(super) outbox: Arc<dyn nessa_issues::application::NoteOutbox>,
    #[cfg(unix)]
    pub(super) briefs: Arc<dyn nessa_issues::application::LeadBriefs>,
}

#[derive(Default)]
struct FeedWake(OnceLock<IssuesService>);

impl SourceNotifier for FeedWake {
    fn source_changed(&self, owner: &Owner, project: &ProjectId) {
        if let Some(service) = self.0.get() {
            service.wake(owner, project);
        }
    }
}

impl LinkedWorkNotifier for FeedWake {
    fn changed(&self, owner: &Owner, project: &ProjectId) {
        if let Some(service) = self.0.get() {
            service.wake(owner, project);
        }
    }
}

pub(super) fn compose(
    namespace: &Path,
    external: Option<Arc<dyn ExternalIssues>>,
    linked: Option<Arc<dyn LinkedWorkSource>>,
    groups: Arc<dyn nessa_auth::application::group_admin::GroupClosureReader>,
    shares: Arc<dyn nessa_auth::application::resource_shares::ShareRows>,
) -> Option<ComposedIssues> {
    let root = super::local_auth::conversation_root(namespace);
    let path = root.join("issues.sqlite3");
    let opened = nessa_local_storage::create_directory(&root)
        .map_err(|error| error.to_string())
        .and_then(|()| LocalIssueStore::open_or_reset(&path).map_err(|error| format!("{error:?}")));
    let store = match opened {
        Ok((store, reset)) => {
            if reset {
                tracing::warn!("the issue store was from an older version and was started again");
            }
            Arc::new(store)
        }
        Err(reason) => {
            tracing::error!(%reason, "issues unavailable: the issue store did not open");
            return None;
        }
    };
    let policy = match CedarIssuePolicyEvaluator::new() {
        Ok(policy) => policy.with_groups(groups).with_shares(shares),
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
    let mut service = IssuesService::new(store.clone(), Arc::new(policy), clock.clone())
        .with_sources(sources.clone());
    if let Some(linked) = linked {
        service = service.with_linked(Arc::new(LinkedWorkReads::new(linked, clock, feed.clone())));
    }
    let _ = feed.0.set(service.clone());
    if tokio::runtime::Handle::try_current().is_ok() {
        tokio::spawn(timer(sources));
    }
    Some(ComposedIssues {
        service: Arc::new(service),
        store: store.clone(),
        #[cfg(unix)]
        outbox: store.clone(),
        #[cfg(unix)]
        briefs: store,
    })
}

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
            let (_running, stop) = watch::channel(false);
            self.connections
                .read_repository(repository, kind, stop)
                .await
        }

        async fn page_at(
            &self,
            repository: &GithubRepository,
            since: Option<i64>,
            offset: u32,
        ) -> Result<(Vec<Value>, u32, Option<i64>), SourceError> {
            for per_page in sizes_at(offset) {
                let kind = GithubReadKind::IssuesSince {
                    since,
                    page: offset / per_page + 1,
                    per_page,
                };
                let (_running, stop) = watch::channel(false);
                let read = self
                    .connections
                    .read_dated(repository, kind, stop)
                    .await
                    .map(|read| (read.value, read.date));
                match read {
                    Ok((Value::Array(entries), date)) => return Ok((entries, per_page, date)),
                    Ok(_) => return Err(SourceError::Unreachable),
                    Err(GithubReadError::Api(GithubReadFailure::TooLarge)) => continue,
                    Err(error) => return Err(source_error(error)),
                }
            }
            Err(SourceError::Unreachable)
        }
    }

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
            GithubReadError::Api(
                GithubReadFailure::Unauthorized | GithubReadFailure::Forbidden,
            ) => SourceError::Unauthorized,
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

    pub(super) fn changed_page(
        entries: &[Value],
        per_page: usize,
        server_time: Option<i64>,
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
            server_time,
        })
    }

    impl ExternalIssues for GithubIssueSource {
        fn resolve(&self, name: &GithubRepo) -> SourceFuture<'_, RepoIdentity> {
            let repository = GithubRepository::new(name.owner(), name.repository());
            Box::pin(async move {
                let repository = repository.map_err(|_| SourceError::NotFound)?;
                match self.read(&repository, GithubReadKind::Repository).await {
                    Ok(answer) => identity(&answer),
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
                let (entries, per_page, date) = self.page_at(&repository, since, offset).await?;
                changed_page(&entries, per_page as usize, date)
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
                let kind = GithubReadKind::IssuesSince {
                    since,
                    page: offset / per_page,
                    per_page,
                };
                match self.read(&repository, kind).await {
                    Ok(Value::Array(entries)) if entries.len() == per_page as usize => {
                        entries.last().map(number).transpose()
                    }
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
        let page = changed_page(answer.as_array().unwrap(), 3, Some(7)).unwrap();
        assert!(page.full, "the pull request counts toward a full page");
        let numbers: Vec<_> = page.issues.iter().map(|issue| issue.number).collect();
        assert_eq!(numbers, [3, 5]);
        assert_eq!(page.issues[1].body, "");
        assert_eq!(page.issues[1].state, OutsideState::NotPlanned);
        assert_eq!(page.issues[0].updated_at, 1_795_990_289);
        assert_eq!(page.listed, 3, "the pull request counts toward the offset");
        assert_eq!(page.last, Some(5));
        assert_eq!(page.server_time, Some(7));
        let only_pulls = json!([
            {"number": 4, "pull_request": {}, "updated_at": "2026-11-29T22:11:30Z"},
        ]);
        let page = changed_page(only_pulls.as_array().unwrap(), 1, None).unwrap();
        assert!(page.issues.is_empty());
        assert_eq!((page.listed, page.full), (1, true));
        assert_eq!(page.last, Some(4), "a pull request can be the last entry");
        assert!(
            !changed_page(answer.as_array().unwrap(), 50, None)
                .unwrap()
                .full
        );
        for bad in [
            json!([{"number": 0, "title": "x", "state": "open", "updated_at": "2026-11-29T22:11:29Z"}]),
            json!([{"number": 1, "title": "x", "state": "open", "updated_at": "yesterday"}]),
            json!([{"number": 1, "title": "x", "state": "merged", "updated_at": "2026-11-29T22:11:29Z"}]),
        ] {
            assert_eq!(
                changed_page(bad.as_array().unwrap(), 50, None),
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

pub(super) struct IssueChannelWork(pub(super) Arc<LocalIssueStore>);

pub(super) struct IssueWebhookTargetResolver(pub(super) Arc<LocalIssueStore>);

#[async_trait::async_trait]
impl nessa_gateway::nessa_cloud::webhooks::application::WebhookTargetResolver
    for IssueWebhookTargetResolver
{
    async fn resolve_github_conversation(
        &self,
        creator: &nessa_gateway::nessa_cloud::webhooks::domain::HookCreator,
        refs: &[nessa_gateway::nessa_cloud::webhooks::application::GithubEventRef],
    ) -> Option<String> {
        let store = self.0.clone();
        let org = creator.organization_id.clone();
        let principal = creator.principal_id.clone();
        let owned_refs = refs.to_vec();
        tokio::task::spawn_blocking(move || {
            for item in &owned_refs {
                if let Ok(Some(thread)) = store.lead_thread_for_github_ref(
                    &org,
                    &principal,
                    &item.repository,
                    item.number,
                ) {
                    return Some(thread);
                }
            }
            None
        })
        .await
        .ok()
        .flatten()
    }
}

impl crate::conversation::application::ChannelWork for IssueChannelWork {
    fn holds(
        &self,
        owner: &Owner,
        channel: &crate::conversation::domain::ChannelId,
    ) -> Result<bool, crate::conversation::application::ConversationError> {
        self.0
            .holds_project(owner, channel.as_str())
            .map_err(|_| crate::conversation::application::ConversationError::Unavailable)
    }
}

pub(super) struct IssueShares(pub(super) Arc<IssuesService>);

impl crate::conversation::application::IssueShareAdmission for IssueShares {
    fn admit_issue_share<'a>(
        &'a self,
        organization: &'a nessa_auth::domain::OrganizationId,
        principal: &'a nessa_auth::domain::PrincipalId,
        issue: &'a str,
        grantee: Option<&'a nessa_auth::domain::OwnerRef>,
    ) -> crate::conversation::application::ConversationFuture<'a, ()> {
        use crate::conversation::application::ConversationError;
        Box::pin(async move {
            let id = nessa_issues::domain::IssueId::new(issue)
                .map_err(|_| ConversationError::NotFound)?;
            match self
                .0
                .sharing_owner(organization, principal, id, grantee)
                .await
            {
                Ok(_) => Ok(()),
                Err(nessa_issues::application::IssueError::NotFound) => {
                    Err(ConversationError::NotFound)
                }
                Err(_) => Err(ConversationError::Unavailable),
            }
        })
    }

    fn shared_issue<'a>(
        &'a self,
        organization: &'a nessa_auth::domain::OrganizationId,
        issue: &'a str,
    ) -> crate::conversation::application::ConversationFuture<'a, Option<(Owner, String)>> {
        Box::pin(async move {
            let Ok(id) = nessa_issues::domain::IssueId::new(issue) else {
                return Ok(None);
            };
            self.0
                .shared_issue(organization, id)
                .await
                .map_err(|_| crate::conversation::application::ConversationError::Unavailable)
        })
    }
}

#[cfg(all(test, unix))]
#[path = "../../tests/composition/github_provider.rs"]
mod github_provider;

#[cfg(all(unix, any(test, feature = "github-issue-provider")))]
pub(super) mod provider;
