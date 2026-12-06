use nessa_sdk::application::agent_execution::providers::{
    ContextFirst, ProviderSessionDeleter, ProviderSessionDeletion, ProviderSessionDeletionFuture,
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
    let deleter = ContextFirst::new(homes.clone(), team_home());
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
    assert_eq!(asked, vec![Some(team_home())]);
}

#[tokio::test]
async fn spec_ttoken_011_a_persons_session_not_in_the_team_home_is_deleted_from_its_own() {
    let (answer, asked) = delete(
        ProviderSessionDeletion::NotListed,
        ProviderSessionDeletion::Deleted,
    )
    .await;
    assert_eq!(answer, ProviderSessionDeletion::Deleted);
    assert_eq!(asked, vec![Some(team_home()), None]);
    let (answer, asked) = delete(
        ProviderSessionDeletion::NotSupported,
        ProviderSessionDeletion::Archived,
    )
    .await;
    assert_eq!(answer, ProviderSessionDeletion::Archived);
    assert_eq!(asked, vec![Some(team_home()), None]);
}
