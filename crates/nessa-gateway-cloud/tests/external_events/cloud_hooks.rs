use super::*;
use crate::nessa_cloud::webhooks::{
    application::{CannotTake, HooksTurnAdmitter, NoTurn, TurnRequest},
    domain::{HookCreator, HookId},
    infrastructure::EventBindingTurnAdmitter,
};

struct CloudHook {
    admitter: EventBindingTurnAdmitter,
    hook: HookId,
    creator: HookCreator,
}

impl CloudHook {
    fn over(fixture: &Fixture) -> Self {
        fixture.service.bind_commands(fixture.commands.clone());
        let admitter = EventBindingTurnAdmitter::new(
            AudienceId::new("gateway").unwrap(),
            resource(),
            fixture.authority.clone(),
            Arc::new(CedarPolicyEvaluator::new().unwrap()),
            fixture.authority.clone(),
        );
        admitter.set_conversations(Arc::new(fixture.service.clone()));
        Self {
            admitter,
            hook: HookId::new(format!("hook_{}", "ab".repeat(16))).unwrap(),
            creator: HookCreator {
                organization_id: "org".into(),
                principal_id: "person".into(),
                credential_id: "credential".into(),
            },
        }
    }

    async fn turn(&self, chat: &ConversationId, text: &str) -> Result<String, NoTurn> {
        self.admitter
            .admit_turn(TurnRequest {
                hook_id: &self.hook,
                creator: &self.creator,
                conversation_id: &chat.to_string(),
                event_id: "event-1",
                text,
            })
            .await
    }
}

fn started(fixture: &Fixture) -> usize {
    fixture.provider.executions.lock().unwrap().len()
}

#[tokio::test]
async fn spec_nchook_010_a_webhook_tried_again_after_a_restart_starts_no_second_turn() {
    let root = tempfile::tempdir().unwrap();
    let chat = id();
    let fixture = Fixture::new(root.path(), chat.clone()).await;
    let hook = CloudHook::over(&fixture);
    let turn = hook.turn(&chat, "a webhook").await.unwrap();
    fixture.completed(&turn).await;
    assert_eq!(hook.turn(&chat, "a webhook").await, Ok(turn.clone()));
    assert_eq!(started(&fixture), 1);
    drop(hook);
    fixture.shutdown().await;

    let fixture = Fixture::new(root.path(), chat.clone()).await;
    let hook = CloudHook::over(&fixture);
    assert_eq!(hook.turn(&chat, "a webhook").await, Ok(turn));
    let other = hook.turn(&chat, "another webhook").await;
    assert_eq!(other, Err(NoTurn::EventIdReused));
    assert_eq!(started(&fixture), 0);
    drop(hook);
    fixture.shutdown().await;
}

#[tokio::test]
async fn spec_nchook_010_a_stop_while_the_turn_starts_says_it_may_have_started() {
    let root = tempfile::tempdir().unwrap();
    let chat = id();
    let fixture = Fixture::new(root.path(), chat.clone()).await;
    let hook = CloudHook::over(&fixture);
    let stops = &fixture.commands.fail_terminal;
    stops.store(true, Ordering::SeqCst);
    assert_eq!(hook.turn(&chat, "a webhook").await, Err(NoTurn::Later));
    drop(hook);
    let turn = tokio::time::timeout(Duration::from_secs(15), async {
        loop {
            let first = fixture.provider.executions.lock().unwrap().first().cloned();
            if let Some(turn) = first {
                break turn;
            }
            tokio::task::yield_now().await;
        }
    })
    .await
    .unwrap();
    fixture.completed(&turn).await;
    fixture.shutdown().await;

    let fixture = Fixture::new(root.path(), chat.clone()).await;
    let hook = CloudHook::over(&fixture);
    let again = hook.turn(&chat, "a webhook").await;
    assert_eq!(again, Err(NoTurn::Unconfirmed));
    assert_eq!(started(&fixture), 0);
    drop(hook);
    fixture.shutdown().await;
}

#[tokio::test]
async fn spec_nchook_010_only_what_can_pass_makes_a_webhook_wait() {
    let root = tempfile::tempdir().unwrap();
    let chat = id();
    let fixture = Fixture::new(root.path(), chat.clone()).await;
    let hook = CloudHook::over(&fixture);

    fixture.commands.fail.store(true, Ordering::SeqCst);
    assert_eq!(hook.turn(&chat, "a webhook").await, Err(NoTurn::Later));
    fixture.commands.fail.store(false, Ordering::SeqCst);

    fixture.commands.damaged.store(true, Ordering::SeqCst);
    let unreadable = hook.turn(&chat, "a webhook").await;
    assert_eq!(unreadable, Err(NoTurn::Unconfirmed));
    fixture.commands.damaged.store(false, Ordering::SeqCst);

    fixture.authority.unavailable.store(true, Ordering::SeqCst);
    assert_eq!(hook.turn(&chat, "a webhook").await, Err(NoTurn::Later));
    fixture.authority.unavailable.store(false, Ordering::SeqCst);

    let chats = &hook.admitter;
    let can_take = chats.can_take(&hook.creator, &chat.to_string()).await;
    assert_eq!(can_take, Ok(()));
    let gone = id();
    let can_take = chats.can_take(&hook.creator, &gone.to_string()).await;
    assert_eq!(can_take, Err(CannotTake::ConversationUnavailable));
    let gone = hook.turn(&gone, "a webhook").await;
    assert_eq!(gone, Err(NoTurn::Unconfirmed));

    fixture.authority.now.store(10_000_000, Ordering::SeqCst);
    let expired = hook.turn(&chat, "a webhook").await;
    assert_eq!(expired, Err(NoTurn::UnauthorizedCreator));
    assert_eq!(started(&fixture), 0);
    drop(hook);
    fixture.shutdown().await;
}
