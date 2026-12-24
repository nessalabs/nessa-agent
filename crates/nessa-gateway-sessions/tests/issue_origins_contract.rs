use std::sync::Arc;

use nessa_gateway_sessions::contract_tests::issue_origins_contract;
use nessa_gateway_sessions::stand_ins::KeptIssueOrigins;
use nessa_gateway_sessions::SourcesOfIssues;
use nessa_issues::application::{
    GithubRepos, IssueSources, Quiet, RepoIdentity, SourceFuture, WallClock,
};
use nessa_issues::domain::GithubRepo;
use nessa_issues::infrastructure::LocalIssueStore;

struct Repositories;

impl GithubRepos for Repositories {
    fn resolve(&self, name: &GithubRepo) -> SourceFuture<'_, RepoIdentity> {
        let id = name.to_string().len() as u64;
        let name = name.clone();
        Box::pin(async move { Ok(RepoIdentity { id, name }) })
    }
}

struct OneMoment;

impl WallClock for OneMoment {
    fn now_millis(&self) -> i64 {
        1
    }
}

#[tokio::test]
async fn spec_sessarea_061_issue_origins_are_kept_the_same_by_the_real_sources() {
    let directory = tempfile::tempdir().unwrap();
    let root = directory.path().join("issues");
    nessa_local_storage::create_directory(&root).unwrap();
    let store = LocalIssueStore::open(&root.join("issues.sqlite3")).unwrap();
    let sources = IssueSources::new(
        Arc::new(store),
        Some(Arc::new(Repositories)),
        None,
        Arc::new(OneMoment),
        Arc::new(Quiet),
    );
    sources.set_autorun(false);
    issue_origins_contract(&SourcesOfIssues(sources)).await;
}

#[tokio::test]
async fn spec_sessarea_061_issue_origins_are_kept_the_same_by_the_stand_in() {
    issue_origins_contract(&KeptIssueOrigins::default()).await;
}
