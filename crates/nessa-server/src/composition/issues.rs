use nessa_auth::domain::Owner;
use nessa_deployment::application::each_run;
use nessa_issues::application::{
    GithubMirrors, GithubRepos, IssueSources, IssuesService, LinkedWorkNotifier, LinkedWorkReads,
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
    pub(super) github: Option<Arc<nessa_gateway::providers::github_host::BuiltInGithub>>,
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

pub(super) fn provider_connections() -> Option<nessa_gateway::providers::McpConnections> {
    let clock = Arc::new(nessa_sdk::clock::RuntimeClock::new());
    match nessa_sdk::mcp::McpServers::new(Vec::new(), clock.clone()) {
        Ok(servers) => Some(nessa_gateway::providers::McpConnections {
            over: Arc::new(servers),
            clock,
        }),
        Err(error) => {
            tracing::error!(%error, "issue providers are off this run: no MCP client could be made");
            None
        }
    }
}

pub(super) struct GithubProvider {
    pub(super) processes: Arc<dyn nessa_gateway::providers::github_host::ProviderProcesses>,
    pub(super) sign_ins: Arc<dyn nessa_gateway::providers::github_host::GithubSignIns>,
    pub(super) data: std::path::PathBuf,
}

pub(super) fn compose(
    namespace: &Path,
    repos: Option<Arc<dyn GithubRepos>>,
    github: Option<GithubProvider>,
    linked: Option<Arc<dyn LinkedWorkSource>>,
    groups: Arc<dyn nessa_auth::application::group_admin::GroupClosureReader>,
    shares: Arc<dyn nessa_auth::application::resource_shares::ShareRows>,
    scheduler: &dyn nessa_deployment::application::Scheduler,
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
    let github = github.and_then(|github| {
        Some(Arc::new(
            nessa_gateway::providers::github_host::BuiltInGithub::new(
                github.processes,
                github.sign_ins,
                github.data,
                store.clone(),
                store.clone(),
                provider_connections()?,
                clock.clone(),
            ),
        ))
    });
    let mirrors = github
        .clone()
        .map(|github| github as Arc<dyn GithubMirrors>);
    let sources = IssueSources::new(store.clone(), repos, mirrors, clock.clone(), feed.clone());
    let mut service = IssuesService::new(store.clone(), Arc::new(policy), clock.clone())
        .with_sources(sources.clone());
    if let Some(linked) = linked {
        service = service.with_linked(Arc::new(LinkedWorkReads::new(linked, clock, feed.clone())));
    }
    assert!(feed.0.set(service.clone()).is_ok(), "feed wired once");
    if tokio::runtime::Handle::try_current().is_ok() {
        scheduler.keep("issue_sync_timer", each_run(sources, timer));
    }
    Some(ComposedIssues {
        service: Arc::new(service),
        store: store.clone(),
        github,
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
pub(super) use github_source::GithubRepoNames;

#[cfg(unix)]
mod github_source {
    use nessa_github::application::GithubReadFailure;
    use nessa_github::domain::{GithubReadKind, GithubRepository};
    use nessa_github_access::{GithubConnections, GithubReadError};
    use nessa_issues::application::{GithubRepos, RepoIdentity, SourceError, SourceFuture};
    use nessa_issues::domain::GithubRepo;
    use serde_json::Value;
    use std::sync::Arc;
    use tokio::sync::watch;

    pub(in crate::composition) struct GithubRepoNames {
        connections: Arc<GithubConnections>,
    }

    impl GithubRepoNames {
        pub(in crate::composition) fn new(connections: Arc<GithubConnections>) -> Arc<Self> {
            Arc::new(Self { connections })
        }
    }

    fn source_error(error: GithubReadError) -> SourceError {
        match error {
            GithubReadError::NotConnected => SourceError::NotConnected,
            GithubReadError::Api(GithubReadFailure::NotFound | GithubReadFailure::Moved) => {
                SourceError::NotFound
            }
            GithubReadError::Api(
                GithubReadFailure::Unauthorized | GithubReadFailure::Forbidden,
            ) => SourceError::Unauthorized,
            GithubReadError::Api(GithubReadFailure::RateLimited) => SourceError::RateLimited,
            GithubReadError::Cancelled
            | GithubReadError::Api(
                GithubReadFailure::Unreachable
                | GithubReadFailure::TooLarge
                | GithubReadFailure::InvalidAnswer
                | GithubReadFailure::NotWritten(_),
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

    impl GithubRepos for GithubRepoNames {
        fn resolve(&self, name: &GithubRepo) -> SourceFuture<'_, RepoIdentity> {
            let repository = GithubRepository::new(name.owner(), name.repository());
            Box::pin(async move {
                let repository = repository.map_err(|_| SourceError::NotFound)?;
                let (_running, stop) = watch::channel(false);
                let answer = self
                    .connections
                    .read_repository(&repository, GithubReadKind::Repository, stop)
                    .await
                    .map_err(source_error)?;
                identity(&answer)
            })
        }
    }
}

#[cfg(all(test, unix))]
mod tests {
    use super::github_source::identity;
    use nessa_issues::application::SourceError;
    use serde_json::json;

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

#[cfg(unix)]
pub(super) struct IssueChannelWork(pub(super) Arc<LocalIssueStore>);

pub(super) struct IssueWebhookTargetResolver(pub(super) Arc<LocalIssueStore>);

#[async_trait::async_trait]
impl nessa_gateway_cloud::nessa_cloud::webhooks::application::WebhookTargetResolver
    for IssueWebhookTargetResolver
{
    async fn resolve_github_conversation(
        &self,
        creator: &nessa_gateway_cloud::nessa_cloud::webhooks::domain::HookCreator,
        refs: &[nessa_gateway_cloud::nessa_cloud::webhooks::application::GithubEventRef],
    ) -> Option<String> {
        let store = self.0.clone();
        let org = creator.organization_id.clone();
        let principal = creator.principal_id.clone();
        let owned_refs = refs.to_vec();
        nessa_telemetry::blocking(move || {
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

#[cfg(unix)]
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

#[cfg(unix)]
pub(super) struct IssueShares(pub(super) Arc<IssuesService>);

#[cfg(unix)]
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
