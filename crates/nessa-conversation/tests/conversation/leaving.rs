use super::*;
use crate::application::{
    ConversationPlaces, EnvironmentFuture, Environments, NotLeft, PlaceRefused, PlacementError,
};
use std::collections::HashSet;

#[derive(Default)]
struct MovedChats(StdMutex<HashSet<ConversationId>>);

impl MovedChats {
    fn moves(&self, id: &ConversationId) {
        self.0.lock().unwrap().insert(id.clone());
    }

    fn comes_home(&self, id: &ConversationId) {
        self.0.lock().unwrap().remove(id);
    }
}

impl ConversationPlaces for MovedChats {
    fn read<'a>(
        &'a self,
        conversation: &'a ConversationId,
    ) -> EnvironmentFuture<'a, Result<(), PlacementError>> {
        Box::pin(async move {
            if self.0.lock().unwrap().contains(conversation) {
                return Err(PlacementError::Moved);
            }
            Ok(())
        })
    }

    fn erase<'a>(
        &'a self,
        conversation: &'a ConversationId,
    ) -> EnvironmentFuture<'a, Result<(), PlacementError>> {
        self.comes_home(conversation);
        Box::pin(async { Ok(()) })
    }
}

async fn fixture() -> (Fixture, Arc<MovedChats>) {
    let moved = Arc::new(MovedChats::default());
    let here: Environments = crate::infrastructure::in_process_environment().into();
    let fixture = Fixture::build_in(
        None,
        false,
        ConversationLimits::default().max_conversations,
        None,
        here.with_moved_chats(moved.clone()),
    )
    .await;
    (fixture, moved)
}

fn is_refused(sent: &Result<SubmissionReceipt, ConversationError>) -> bool {
    matches!(sent, Err(ConversationError::PlaceRefused(PlaceRefused(_))))
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn spec_chatmove_001_a_chat_that_left_runs_nothing_here_until_it_is_back() {
    let (fixture, moved) = fixture().await;
    fixture.turn("first").await;
    let window = fixture.service.live_changes(&fixture.id);
    fixture
        .service
        .leave(&fixture.id, async {
            moved.moves(&fixture.id);
            Ok(())
        })
        .await
        .unwrap();
    drop(window);
    assert!(fixture.slot().await.is_none(), "its agent stopped");
    let sent = fixture.send("while away").await.unwrap();
    assert!(is_refused(&sent), "{sent:?}");
    let view = fixture
        .service
        .read(fixture.id.clone(), caller("read"))
        .await
        .expect("what was said stays readable");
    assert!(view
        .messages
        .iter()
        .all(|message| message.execution_id != "while away"));
    assert_eq!(fixture.opens().len(), 1);

    moved.comes_home(&fixture.id);
    fixture.turn("back").await;
    fixture.resumed_the_first_session();
    fixture.service.shutdown().await.unwrap();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn spec_chatmove_005_a_chat_at_work_stays() {
    let (fixture, moved) = fixture().await;
    let (release, gate) = oneshot::channel();
    *fixture.provider.execution_gate.lock().unwrap() = Some(gate);
    let sent = fixture.send("long");
    tokio::time::timeout(BOUND, fixture.provider.execution_started.notified())
        .await
        .expect("the turn reaches the provider");
    let left = fixture
        .service
        .leave(&fixture.id, async {
            moved.moves(&fixture.id);
            Ok(())
        })
        .await;
    assert!(matches!(left, Err(NotLeft::AtWork)), "{left:?}");
    assert!(moved.0.lock().unwrap().is_empty(), "nothing was saved");
    release.send(()).unwrap();
    sent.await.unwrap().unwrap();
    fixture.completed("long").await;
    fixture.wait_until_idle().await;
    fixture.turn("next").await;
    fixture.service.shutdown().await.unwrap();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_chat_whose_leaving_could_not_be_saved_goes_on_here() {
    let (fixture, _moved) = fixture().await;
    fixture.turn("first").await;
    let left = fixture
        .service
        .leave(&fixture.id, async {
            Err::<(), _>(ConversationError::Unavailable)
        })
        .await;
    assert!(
        matches!(left, Err(NotLeft::Failed(ConversationError::Unavailable))),
        "{left:?}"
    );
    fixture.turn("after").await;
    fixture.resumed_the_first_session();
    fixture.service.shutdown().await.unwrap();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn nothing_opens_a_chat_while_its_leaving_is_saved() {
    let (fixture, moved) = fixture().await;
    fixture.turn("first").await;
    let (saving, is_saving) = oneshot::channel();
    let (release, released) = oneshot::channel::<()>();
    let leaving = {
        let service = fixture.service.clone();
        let id = fixture.id.clone();
        let moved = moved.clone();
        tokio::spawn(async move {
            service
                .leave(&id, async {
                    saving.send(()).unwrap();
                    released.await.unwrap();
                    moved.moves(&id);
                    Ok(())
                })
                .await
        })
    };
    tokio::time::timeout(BOUND, is_saving)
        .await
        .unwrap()
        .unwrap();
    let opened = fixture
        .service
        .resolve_opening(&fixture.id, &caller("open"), true)
        .await
        .map_err(ConversationError::from);
    assert!(matches!(opened, Err(ConversationError::PlaceRefused(_))));
    let sent = fixture.send("during");
    tokio::time::sleep(Duration::from_millis(50)).await;
    assert!(!sent.is_finished(), "the message waits");
    release.send(()).unwrap();
    leaving.await.unwrap().unwrap();
    let sent = tokio::time::timeout(BOUND, sent).await.unwrap().unwrap();
    assert!(is_refused(&sent), "{sent:?}");
    assert_eq!(fixture.opens().len(), 1);
    fixture.service.shutdown().await.unwrap();
}
