use nessa_sdk::application::agent_execution::providers::{
    BothContexts, ProviderSessionDeleter, ProviderSessionDeletion, ProviderSessionDeletionFuture,
};
use nessa_sdk::domain::agent_execution::sessions::ExecutionSessionId;
use std::ffi::OsString;
use std::future::Future;
use std::pin::Pin;
use std::sync::{Arc, Mutex};

type Context = Vec<(OsString, OsString)>;

struct Homes {
    team: ProviderSessionDeletion,
    own: ProviderSessionDeletion,
    asked: Mutex<Vec<Option<Context>>>,
}

impl ProviderSessionDeleter for Homes {
    fn delete_session(&self, _: ExecutionSessionId) -> ProviderSessionDeletionFuture<'_> {
        self.asked.lock().unwrap().push(None);
        let own = self.own;
        Box::pin(async move { Ok(own) })
    }

    fn delete_session_in(
        &self,
        _: ExecutionSessionId,
        environment: Vec<(OsString, OsString)>,
    ) -> ProviderSessionDeletionFuture<'_> {
        self.asked.lock().unwrap().push(Some(environment));
        let team = self.team;
        Box::pin(async move { Ok(team) })
    }

    fn settled(&self) -> Pin<Box<dyn Future<Output = ()> + Send + '_>> {
        Box::pin(async {})
    }

    fn cleanup_outstanding(&self) -> bool {
        false
    }
}

fn team_home() -> Vec<(OsString, OsString)> {
    vec![("CLAUDE_CONFIG_DIR".into(), "/ns/agents/team/claude".into())]
}

async fn delete(
    team: ProviderSessionDeletion,
    own: ProviderSessionDeletion,
) -> (ProviderSessionDeletion, Vec<Option<Context>>) {
    let homes = Arc::new(Homes {
        team,
        own,
        asked: Mutex::default(),
    });
    let deleter = BothContexts::new(homes.clone(), team_home());
    let answer = deleter
        .delete_session(ExecutionSessionId::new("chat").unwrap())
        .await
        .unwrap();
    let asked = homes.asked.lock().unwrap().clone();
    (answer, asked)
}

#[tokio::test]
async fn spec_ttoken_011_a_team_chats_session_is_deleted_from_the_team_home() {
    let (answer, asked) = delete(
        ProviderSessionDeletion::Deleted,
        ProviderSessionDeletion::NotListed,
    )
    .await;
    assert_eq!(answer, ProviderSessionDeletion::Deleted);
    assert_eq!(asked.len(), 2);
    assert!(asked.contains(&Some(team_home())) && asked.contains(&None));
}

#[tokio::test]
async fn spec_ttoken_011_a_persons_session_not_in_the_team_home_is_deleted_from_its_own() {
    let (answer, _) = delete(
        ProviderSessionDeletion::NotListed,
        ProviderSessionDeletion::Deleted,
    )
    .await;
    assert_eq!(answer, ProviderSessionDeletion::Deleted);
    let (answer, _) = delete(
        ProviderSessionDeletion::NotListed,
        ProviderSessionDeletion::Archived,
    )
    .await;
    assert_eq!(answer, ProviderSessionDeletion::Archived);
}

#[tokio::test]
async fn spec_ttoken_011_a_session_in_neither_home_is_not_listed() {
    let (answer, _) = delete(
        ProviderSessionDeletion::NotListed,
        ProviderSessionDeletion::NotListed,
    )
    .await;
    assert_eq!(answer, ProviderSessionDeletion::NotListed);
    let (answer, _) = delete(
        ProviderSessionDeletion::NotSupported,
        ProviderSessionDeletion::NotSupported,
    )
    .await;
    assert_eq!(answer, ProviderSessionDeletion::NotSupported);
}

#[tokio::test(start_paused = true)]
async fn spec_ttoken_011_both_homes_are_asked_at_once_within_one_exchanges_budget() {
    let homes = Arc::new(Slow);
    let deleter = BothContexts::new(homes, team_home());
    let started = tokio::time::Instant::now();
    let answer = deleter
        .delete_session(ExecutionSessionId::new("chat").unwrap())
        .await
        .unwrap();
    assert_eq!(answer, ProviderSessionDeletion::Deleted);
    assert_eq!(started.elapsed(), EXCHANGE);
}

const EXCHANGE: std::time::Duration = std::time::Duration::from_secs(200);

struct Slow;

impl ProviderSessionDeleter for Slow {
    fn delete_session(&self, _: ExecutionSessionId) -> ProviderSessionDeletionFuture<'_> {
        Box::pin(async {
            tokio::time::sleep(EXCHANGE).await;
            Ok(ProviderSessionDeletion::NotListed)
        })
    }

    fn delete_session_in(
        &self,
        _: ExecutionSessionId,
        _: Vec<(OsString, OsString)>,
    ) -> ProviderSessionDeletionFuture<'_> {
        Box::pin(async {
            tokio::time::sleep(EXCHANGE).await;
            Ok(ProviderSessionDeletion::Deleted)
        })
    }

    fn settled(&self) -> Pin<Box<dyn Future<Output = ()> + Send + '_>> {
        Box::pin(async {})
    }

    fn cleanup_outstanding(&self) -> bool {
        false
    }
}
