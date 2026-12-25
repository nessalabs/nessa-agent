use super::*;
use crate::application::environment::AgentEnd;
use crate::application::mcp_apps::McpAppInitiator;
use crate::application::{
    SettingsChange, SettingsOutcome, StartableAgents, StepAgentStore, SubmissionMode,
    SubmittedMessage,
};
use crate::domain::{StartableAgent, StartableModel, StepAgents, StepPick, StepPicks};
use nessa_agent_domain::agent_execution::executions::ExecutionId;
use nessa_agent_domain::agent_execution::leases::LeaseEndCause;
use nessa_agent_domain::model_metadata::value_objects::EffortLevel;
use nessa_agent_ports::agent_execution::agents::AgentError;
use nessa_agent_ports::agent_execution::sessions::NoteState;
use nessa_conversation_core::step_agents::Step;
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

struct Found(Mutex<Option<Vec<StartableAgent>>>);

impl StartableAgents for Found {
    fn startable(&self) -> ConversationFuture<'_, Option<Vec<StartableAgent>>> {
        let found = self.0.lock().unwrap().clone();
        Box::pin(async move { Ok(found) })
    }

    fn known(&self) -> Option<Vec<StartableAgent>> {
        self.0.lock().unwrap().clone()
    }
}

#[derive(Default)]
struct Picks {
    kept: Mutex<HashMap<ChannelId, StepPicks>>,
    unreadable: AtomicBool,
    unwritable: AtomicBool,
}

fn unless(broken: &AtomicBool) -> Result<(), ConversationError> {
    if broken.load(Ordering::SeqCst) {
        return Err(ConversationError::Unavailable);
    }
    Ok(())
}

impl StepAgentStore for Picks {
    fn picks(&self, channel: &ChannelId) -> ConversationFuture<'_, StepPicks> {
        let kept = self.kept.lock().unwrap().get(channel).cloned();
        Box::pin(async move { unless(&self.unreadable).map(|()| kept.unwrap_or_default()) })
    }

    fn set_picks(
        &self,
        channel: &ChannelId,
        steps: &[Step],
        pick: Option<&StepPick>,
    ) -> ConversationFuture<'_, ()> {
        let written = unless(&self.unwritable).map(|()| {
            let mut kept = self.kept.lock().unwrap();
            let picks = kept.entry(channel.clone()).or_default();
            *picks = picks.with(steps, pick);
        });
        Box::pin(async move { written })
    }
}

fn model(id: &str) -> StartableModel {
    StartableModel {
        model: ConversationModelId::new(id).unwrap(),
        name: id.to_owned(),
        modes: vec![
            ConversationApprovalMode::Ask,
            ConversationApprovalMode::Auto,
            ConversationApprovalMode::Full,
        ],
        efforts: vec![
            EffortLevel::new("low".to_owned()).unwrap(),
            EffortLevel::new("medium".to_owned()).unwrap(),
            EffortLevel::new("high".to_owned()).unwrap(),
        ],
    }
}

fn agents() -> Vec<StartableAgent> {
    [
        (AgentId::CLAUDE, "claude-opus-5-5"),
        (AgentId::CODEX, "gpt-6.1-sol"),
    ]
    .into_iter()
    .map(|(agent, id)| StartableAgent {
        agent,
        default_model: ConversationModelId::new(id).unwrap(),
        models: vec![model(id)],
    })
    .collect()
}

fn sol(effort: &str) -> StepPick {
    StepPick {
        agent: AgentId::CODEX,
        model: ConversationModelId::new("gpt-6.1-sol").unwrap(),
        effort: Some(EffortLevel::new(effort.to_owned()).unwrap()),
    }
}

struct Setup {
    fixture: Fixture,
    store: Arc<Picks>,
    found: Arc<Found>,
    channel: Channel,
}

impl Setup {
    async fn new(looked: bool) -> Self {
        let fixture = Fixture::new();
        let store = Arc::new(Picks::default());
        fixture.service.bind_step_agents(store.clone());
        let found = Arc::new(Found(Mutex::new(looked.then(agents))));
        fixture.service.bind_startable_agents(found.clone());
        let channel = fixture.channel("make", None).await;
        fixture.settings.records.lock().unwrap().clear();
        Self {
            fixture,
            store,
            found,
            channel,
        }
    }

    fn lead(&self) -> ConversationId {
        self.channel.coordinator_id()
    }

    async fn open(&self, id: &ConversationId) {
        self.fixture
            .service
            .create(
                id.clone(),
                caller("person", "open"),
                in_channel(&self.channel),
            )
            .await
            .unwrap();
    }

    async fn set(
        &self,
        steps: &[Step],
        pick: Option<StepPick>,
    ) -> Result<StepAgents, ConversationError> {
        self.fixture
            .service
            .set_step_agents(
                &caller("person", "set"),
                self.channel.id(),
                steps.to_vec(),
                pick,
            )
            .await
    }

    async fn say(&self, id: &ConversationId, action: &str) -> Vec<String> {
        self.fixture
            .service
            .submit(
                id.clone(),
                caller("person", action),
                action.to_owned(),
                SubmittedMessage {
                    text: action.to_owned(),
                    ..Default::default()
                },
                SubmissionMode::Queue,
            )
            .await
            .unwrap();
        let turn = ExecutionId::new(action).unwrap();
        let live = self
            .fixture
            .service
            .resolve(id, &caller("person", action))
            .await
            .unwrap();
        tokio::time::timeout(Duration::from_secs(20), async {
            loop {
                let snapshot = live.agent.session().snapshot().await.unwrap();
                if snapshot
                    .invocations
                    .iter()
                    .any(|turned| turned.request.execution_id == turn && turned.result.is_some())
                {
                    return snapshot
                        .notes
                        .iter()
                        .zip(snapshot.note_states())
                        .filter(|(_, state)| *state == NoteState::Assigned(turn.clone()))
                        .map(|(note, _)| note.text.as_str().to_owned())
                        .collect();
                }
                tokio::time::sleep(Duration::from_millis(5)).await;
            }
        })
        .await
        .expect("the turn ends")
    }

    async fn told_now(&self) -> String {
        self.fixture
            .service
            .told_steps(&self.channel)
            .await
            .unwrap()
    }
}

#[tokio::test]
async fn spec_whodoes_003_kept_and_taken_back() {
    let setup = Setup::new(true).await;
    let read = || async {
        setup
            .fixture
            .service
            .step_agents(&caller("person", "read"), setup.channel.id())
            .await
            .unwrap()
    };
    let fresh = read().await;
    let kept = setup
        .set(&[Step::Work, Step::Docs], Some(sol("high")))
        .await
        .unwrap();
    assert_eq!(kept, read().await);
    assert_eq!(kept.steps()[2].used, Some(sol("high")));
    assert_eq!(kept.steps()[4].picked, Some(sol("high")));
    assert_eq!(kept.steps()[0], fresh.steps()[0]);
    assert_eq!(setup.set(&Step::ALL, None).await.unwrap(), fresh);
    assert_eq!(read().await, fresh);
}

#[tokio::test]
async fn spec_whodoes_003_refused_picks() {
    let setup = Setup::new(true).await;
    for (steps, pick) in [
        (vec![], Some(sol("high"))),
        (vec![Step::Work], Some(sol("xhigh"))),
    ] {
        assert!(matches!(
            setup.set(&steps, pick).await,
            Err(ConversationError::InvalidInput)
        ));
    }
    assert!(setup.fixture.settings.outcomes().is_empty());

    let looking = Setup::new(false).await;
    assert!(matches!(
        looking.set(&[Step::Work], Some(sol("high"))).await,
        Err(ConversationError::Unavailable)
    ));
}

#[tokio::test]
async fn spec_whodoes_004_not_theirs() {
    let setup = Setup::new(true).await;
    let other = caller("other", "set");
    let default = ChannelId::new(ChannelId::DEFAULT).unwrap();
    for (by, channel) in [
        (&other, setup.channel.id()),
        (&caller("person", "set"), &default),
    ] {
        assert!(matches!(
            setup.fixture.service.step_agents(by, channel).await,
            Err(ConversationError::ChannelNotFound)
        ));
        assert!(matches!(
            setup
                .fixture
                .service
                .set_step_agents(by, channel, vec![Step::Work], Some(sol("high")))
                .await,
            Err(ConversationError::ChannelNotFound)
        ));
    }
    assert!(setup.fixture.settings.outcomes().is_empty());
}

#[tokio::test]
async fn spec_whodoes_004_recorded() {
    let setup = Setup::new(true).await;
    for _ in 0..2 {
        setup.set(&[Step::Work], Some(sol("high"))).await.unwrap();
    }
    setup.set(&[Step::Work], None).await.unwrap();
    let applied = SettingsOutcome::Applied {
        changed: true,
        coordinator: Some(setup.lead()),
    };
    assert_eq!(
        setup.fixture.settings.outcomes(),
        [
            SettingsOutcome::Requested,
            applied.clone(),
            SettingsOutcome::Requested,
            applied
        ]
    );
    {
        let records = setup.fixture.settings.records.lock().unwrap();
        assert_eq!(records[0].operation_id, records[1].operation_id);
        assert_ne!(records[1].operation_id, records[2].operation_id);
        assert_eq!(records[0].caller, caller("person", "set"));
        let picked = StepPicks::default().with(&[Step::Work], Some(&sol("high")));
        assert_eq!(
            records[0].change,
            SettingsChange::StepAgents {
                channel: setup.channel.id().clone(),
                steps: vec![Step::Work],
                before: Box::default(),
                requested: Some(sol("high")),
            }
        );
        assert_eq!(
            records[2].change,
            SettingsChange::StepAgents {
                channel: setup.channel.id().clone(),
                steps: vec![Step::Work],
                before: Box::new(picked),
                requested: None,
            }
        );
    }

    setup.fixture.settings.failing.store(true, Ordering::SeqCst);
    assert!(matches!(
        setup.set(&[Step::Work], Some(sol("high"))).await,
        Err(ConversationError::Audit)
    ));
    let kept = setup.store.picks(setup.channel.id()).await.unwrap();
    assert_eq!(kept, StepPicks::default());
}

#[tokio::test]
async fn spec_whodoes_004_a_failed_write_is_recorded() {
    let setup = Setup::new(true).await;
    setup.store.unwritable.store(true, Ordering::SeqCst);
    let failed = setup.set(&[Step::Work], Some(sol("high"))).await;
    assert!(matches!(failed, Err(ConversationError::Unavailable)));
    assert_eq!(
        setup.fixture.settings.outcomes(),
        [SettingsOutcome::Requested, SettingsOutcome::Failed]
    );
}

#[tokio::test]
async fn spec_whodoes_007_told_once_after_a_change() {
    let setup = Setup::new(true).await;
    let lead = setup.lead();
    setup.open(&lead).await;
    let first = setup.told_now().await;
    assert_eq!(
        setup.fixture.service.pinned_steps(&lead).await.unwrap(),
        Some(first.clone())
    );
    assert!(setup.say(&lead, "before").await.is_empty());

    setup.set(&[Step::Work], Some(sol("medium"))).await.unwrap();
    setup.set(&[Step::Work], Some(sol("high"))).await.unwrap();
    let changed = setup.told_now().await;
    assert_ne!(changed, first);
    assert_eq!(setup.say(&lead, "after").await, [changed]);
    assert!(setup.say(&lead, "later").await.is_empty());

    setup.set(&[Step::Work], None).await.unwrap();
    assert_eq!(setup.say(&lead, "taken-back").await, [first]);

    let thread = new_id();
    setup.open(&thread).await;
    setup.set(&[Step::Work], Some(sol("high"))).await.unwrap();
    assert!(setup.say(&thread, "thread").await.is_empty());
    assert_eq!(
        setup.fixture.service.pinned_steps(&thread).await.unwrap(),
        None
    );
}

#[tokio::test]
async fn spec_whodoes_007_changed_back_says_nothing() {
    let setup = Setup::new(true).await;
    let lead = setup.lead();
    setup.open(&lead).await;
    setup.set(&[Step::Work], Some(sol("high"))).await.unwrap();
    let live = setup
        .fixture
        .service
        .resolve(&lead, &caller("person", "look"))
        .await
        .unwrap();
    let left = setup.fixture.service.note_candidates(&lead, &live).await;
    assert_eq!((left.authorized.len(), left.revoked.len()), (1, 0));
    let again = setup.fixture.service.note_candidates(&lead, &live).await;
    assert_eq!(again.authorized, left.authorized);

    setup.set(&[Step::Work], Some(sol("low"))).await.unwrap();
    let replaced = setup.fixture.service.note_candidates(&lead, &live).await;
    assert_eq!(replaced.revoked, left.authorized);
    assert_eq!(replaced.authorized.len(), 1);
    assert_ne!(replaced.authorized, left.authorized);
    drop(live);

    setup.set(&[Step::Work], None).await.unwrap();
    assert!(setup.say(&lead, "same").await.is_empty());
}

#[tokio::test]
async fn spec_whodoes_007_a_list_that_cannot_be_read() {
    let setup = Setup::new(true).await;
    let lead = setup.lead();
    setup.open(&lead).await;
    setup.set(&[Step::Work], Some(sol("high"))).await.unwrap();
    let changed = setup.told_now().await;

    setup.store.unreadable.store(true, Ordering::SeqCst);
    assert!(setup.say(&lead, "broken").await.is_empty());
    setup.store.unreadable.store(false, Ordering::SeqCst);
    let agents = setup.found.0.lock().unwrap().take();
    assert!(setup.say(&lead, "looking").await.is_empty());
    *setup.found.0.lock().unwrap() = agents;
    assert_eq!(setup.say(&lead, "found").await, [changed]);
}

#[tokio::test]
async fn spec_whodoes_007_an_older_main_agent() {
    let setup = Setup::new(false).await;
    let lead = setup.lead();
    setup.open(&lead).await;
    assert_eq!(
        setup.fixture.service.pinned_steps(&lead).await.unwrap(),
        None
    );
    *setup.found.0.lock().unwrap() = Some(agents());
    let current = setup.told_now().await;
    assert_eq!(setup.say(&lead, "first").await, [current]);
    assert!(setup.say(&lead, "second").await.is_empty());
}

#[tokio::test]
async fn spec_whodoes_007_an_agent_that_takes_no_instructions() {
    let setup = Setup::new(true).await;
    let agent = &setup.fixture.source.factory;
    agent.uninstructed.store(true, Ordering::SeqCst);
    let lead = setup.lead();
    setup.open(&lead).await;
    let current = setup.told_now().await;
    assert_eq!(setup.say(&lead, "first").await, [current]);
    assert!(setup.say(&lead, "second").await.is_empty());
}

#[tokio::test]
async fn spec_whodoes_007_a_session_opened_anew() {
    let setup = Setup::new(true).await;
    let lead = setup.lead();
    setup.open(&lead).await;
    setup.set(&[Step::Work], Some(sol("high"))).await.unwrap();
    let changed = setup.told_now().await;
    assert_eq!(
        setup.say(&lead, "changed").await,
        std::slice::from_ref(&changed)
    );

    let service = &setup.fixture.service;
    let slot = service
        .inner
        .conversations
        .lock()
        .await
        .get(&lead)
        .cloned()
        .unwrap();
    service
        .stop_and_release(
            &lead,
            slot,
            &caller("person", "stop").actor().unwrap(),
            &McpAppInitiator::System,
            LeaseEndCause::Stopped,
            AgentEnd::Suspend,
        )
        .await
        .unwrap();
    *setup.fixture.source.factory.open_failure.lock().unwrap() =
        Some(AgentError::ContextNotRestored { diagnostic: None });
    assert_eq!(setup.say(&lead, "anew").await, [changed]);
    assert!(setup.say(&lead, "later").await.is_empty());
}
