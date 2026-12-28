use super::*;
use crate::application::{
    Arrival, ConversationPlaces, EnvironmentFuture, NotLeft, PlaceRefused, PlacementError,
    SettledChoice,
};
use nessa_session_view::domain::{ConversationApprovalMode, ConversationModelId};
use nessa_types::agents::AgentId;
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
    let fixture = Fixture::build_in(
        None,
        false,
        ConversationLimits::default().max_conversations,
        None,
        in_this_process().with_moved_chats(moved.clone()),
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
async fn spec_handover_003_a_chat_that_is_someone_elses_is_stopped_at_work() {
    let (fixture, moved) = fixture().await;
    let (release, gate) = oneshot::channel();
    *fixture.provider.execution_gate.lock().unwrap() = Some(gate);
    let sent = fixture.send("long");
    tokio::time::timeout(BOUND, fixture.provider.execution_started.notified())
        .await
        .expect("the turn reaches the provider");
    moved.moves(&fixture.id);
    sent.await.unwrap().unwrap();
    let slot = fixture.slot().await.unwrap();
    let live = fixture.service.wait_for_slot(&fixture.id, slot).await;
    let live = live.unwrap();
    let who = caller("halt");
    let halted = fixture.service.halt(&fixture.id, &who);
    let ends_the_turn = async {
        while live.agent.state().phase() == Phase::Ready {
            tokio::time::sleep(std::time::Duration::from_millis(1)).await;
        }
        release.send(()).unwrap();
    };
    let both = async { tokio::join!(halted, ends_the_turn).0 };
    let halted = tokio::time::timeout(BOUND, both).await;
    halted.expect("it tells the agent to stop").unwrap();
    drop(live);
    assert!(fixture.slot().await.is_none(), "its agent stopped");
    let halted = fixture.service.halt(&fixture.id, &who).await;
    halted.expect("a second time does nothing");
    let late = fixture.send("while away").await.unwrap();
    assert!(is_refused(&late), "{late:?}");
    fixture.service.shutdown().await.unwrap();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn spec_handover_003_an_agent_still_starting_is_stopped_too() {
    let (fixture, moved) = fixture().await;
    let (open, gate) = oneshot::channel();
    *fixture.provider.open_gate.lock().unwrap() = Some(gate);
    let opening = fixture.send("first");
    let starts = async {
        while fixture.provider.open_calls.load(Ordering::SeqCst) == 0 {
            tokio::time::sleep(std::time::Duration::from_millis(1)).await;
        }
    };
    tokio::time::timeout(BOUND, starts).await.unwrap();
    moved.moves(&fixture.id);
    let who = caller("halt");
    let halted = fixture.service.halt(&fixture.id, &who);
    let opens = async {
        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
        open.send(()).unwrap();
    };
    let both = async { tokio::join!(halted, opens).0 };
    let halted = tokio::time::timeout(BOUND, both).await;
    halted
        .expect("it waits for the start and stops it")
        .unwrap();
    let _ = tokio::time::timeout(BOUND, opening).await.unwrap();
    assert!(fixture.slot().await.is_none(), "its agent stopped");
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

fn settled(model: &str, approval_mode: ConversationApprovalMode) -> Arrival {
    Arrival {
        choice: SettledChoice {
            agent: AgentId::CLAUDE,
            model: ConversationModelId::new(model).unwrap(),
            approval_mode,
        },
        channel: None,
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn spec_chatmove_008_the_agent_there_knows_the_earlier_turns() {
    let (fixture, _moved) = fixture().await;
    fixture.turn("first").await;
    fixture
        .service
        .leave(&fixture.id, async { Ok(()) })
        .await
        .unwrap();
    let left = fixture
        .repository
        .records
        .lock()
        .unwrap()
        .remove(&fixture.id)
        .unwrap();
    let arrival = settled(left.model().as_str(), left.approval_mode());
    fixture
        .service
        .arrives(fixture.id.clone(), caller("arrive"), arrival)
        .await
        .unwrap();
    *fixture.provider.open_failure.lock().unwrap() =
        Some(AgentError::ContextNotRestored { diagnostic: None });
    fixture.turn("second").await;
    let given = fixture
        .provider
        .messages
        .lock()
        .unwrap()
        .last()
        .cloned()
        .unwrap();
    assert_eq!(given.history().unwrap().turns().len(), 1);
    let view = fixture
        .service
        .read(fixture.id.clone(), caller("read"))
        .await
        .unwrap();
    let said: Vec<_> = view
        .messages
        .iter()
        .map(|message| message.execution_id.as_str())
        .collect();
    assert_eq!(said, ["first", "second"]);
    fixture.service.shutdown().await.unwrap();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_chat_that_comes_back_goes_on_with_what_was_chosen_there() {
    let (fixture, moved) = fixture().await;
    fixture.turn("first").await;
    fixture
        .service
        .leave(&fixture.id, async {
            moved.moves(&fixture.id);
            Ok(())
        })
        .await
        .unwrap();
    let chosen = fixture
        .service
        .set_approval_mode(
            fixture.id.clone(),
            caller("raise"),
            ConversationApprovalMode::Full,
        )
        .await;
    assert!(
        matches!(chosen, Err(ConversationError::PlaceRefused(_))),
        "{chosen:?}"
    );
    let other = ConversationModelId::new("another-model").unwrap();
    let chosen = fixture
        .service
        .set_model(fixture.id.clone(), caller("choose"), None, other)
        .await;
    assert!(matches!(chosen, Err(ConversationError::PlaceRefused(_))));
    fixture
        .service
        .arrives(
            fixture.id.clone(),
            caller("home"),
            settled("chosen-there", ConversationApprovalMode::Auto),
        )
        .await
        .unwrap();
    let record = fixture.repository.records.lock().unwrap()[&fixture.id].clone();
    assert_eq!(record.model().as_str(), "chosen-there");
    assert_eq!(record.approval_mode(), ConversationApprovalMode::Auto);
    assert_eq!(record.creation().action(), "create");
    fixture.service.shutdown().await.unwrap();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn an_open_chat_is_not_settled_under_its_agent() {
    let (fixture, _moved) = fixture().await;
    fixture.turn("first").await;
    let arrived = fixture
        .service
        .arrives(
            fixture.id.clone(),
            caller("arrive"),
            settled("chosen-there", ConversationApprovalMode::Auto),
        )
        .await;
    assert!(matches!(arrived, Err(ConversationError::TurnRunning)));
    fixture.turn("second").await;
    fixture.service.shutdown().await.unwrap();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn spec_chatmove_010_only_the_owner_moves_a_chat() {
    let (fixture, _moved) = fixture().await;
    fixture
        .service
        .may_move(&fixture.id, &caller("move"))
        .await
        .unwrap();
    let mut other = caller("move");
    other.principal_id = PrincipalId::new("somebody-else").unwrap();
    let asked = fixture.service.may_move(&fixture.id, &other).await;
    assert!(
        matches!(asked, Err(NotLeft::Failed(ConversationError::NotFound))),
        "{asked:?}"
    );
    let sender = caller("move");
    let owner = Owner::person(sender.organization_id.clone(), sender.principal_id.clone());
    let mut elsewhere = caller("move");
    elsewhere.organization_id = OrganizationId::new("another-organization").unwrap();
    for (who, may) in [(&sender, true), (&other, false), (&elsewhere, false)] {
        let asked = fixture.service.may_move_unarrived(&fixture.id, &owner, who);
        assert_eq!(asked.unwrap(), may, "{who:?}");
    }
    fixture.service.may_leave(&fixture.id).await.unwrap();
    fixture.service.shutdown().await.unwrap();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn spec_chatmove_005_an_apps_chat_stays_and_only_its_owner_hears_why() {
    let (fixture, _moved) = fixture().await;
    let app = PrincipalId::new("app:lab").unwrap();
    {
        let mut records = fixture.repository.records.lock().unwrap();
        let record = records.remove(&fixture.id).unwrap();
        let of_an_app = record.in_project_made_for(Some(app));
        records.insert(fixture.id.clone(), of_an_app);
    }
    let asked = fixture.service.may_move(&fixture.id, &caller("move")).await;
    assert!(matches!(asked, Err(NotLeft::OfAnApp)), "{asked:?}");
    let mut other = caller("move");
    other.principal_id = PrincipalId::new("somebody-else").unwrap();
    let asked = fixture.service.may_move(&fixture.id, &other).await;
    assert!(
        matches!(asked, Err(NotLeft::Failed(ConversationError::NotFound))),
        "{asked:?}"
    );
    fixture.service.shutdown().await.unwrap();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn spec_chatmove_012_a_deleted_chat_does_not_leave() {
    let (fixture, moved) = fixture().await;
    fixture.turn("first").await;
    fixture
        .service
        .delete(fixture.id.clone(), caller("delete"))
        .await
        .unwrap();
    let left = fixture
        .service
        .leave(&fixture.id, async {
            moved.moves(&fixture.id);
            Ok(())
        })
        .await;
    assert!(
        matches!(left, Err(NotLeft::Failed(ConversationError::Deleted))),
        "{left:?}"
    );
    assert!(moved.0.lock().unwrap().is_empty(), "nothing was saved");
    fixture.service.shutdown().await.unwrap();
}
