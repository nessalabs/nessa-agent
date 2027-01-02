use async_trait::async_trait;
use nessa_agent_domain::agent_execution::executions::Initiation;
use nessa_conversation::application::{ConversationCaller, ConversationModelSelection};
use nessa_product_values::shapes::SessionErrorCode as Code;
use nessa_product_values::Applied;
use nessa_session_view::domain::{ConversationApprovalMode, ConversationId, ConversationModelId};
use nessa_session_view::view::{ConversationModelChangeEffect, ConversationReorderOutcome};
use nessa_types::agents::AgentId;

use crate::stand_ins::offered_agent;

use crate::door::Opened;
use crate::refusals::NotRun;
use crate::running::{HowItRuns, Pressed, WaitingTurns};

#[async_trait]
pub trait RunningHarness: Sync {
    fn person(&self, principal: &str, request_id: &str) -> ConversationCaller;

    fn runs(&self) -> &dyn HowItRuns;

    fn turns(&self) -> &dyn WaitingTurns;

    async fn chat(&self, owner: &ConversationCaller) -> ConversationId;

    async fn ask(&self, owner: &ConversationCaller, chat: &ConversationId, turns: &[&str]);

    async fn chosen(&self, owner: &ConversationCaller, chat: &ConversationId) -> Chosen;

    async fn delete(&self, owner: &ConversationCaller, chat: &ConversationId);
}

pub type Chosen = (AgentId, String, ConversationApprovalMode);

pub const FIRST_MODEL: &str = "test";
pub const OTHER_MODEL: &str = "second-model";

fn model(name: &str) -> ConversationModelId {
    ConversationModelId::new(name).expect("a model")
}

fn refused<T>(code: Code) -> Result<T, NotRun> {
    Err(NotRun {
        code,
        applied: Applied::No,
        beside: None,
    })
}

fn unknown<T>(code: Code) -> Result<T, NotRun> {
    Err(NotRun {
        code,
        applied: Applied::Unknown,
        beside: None,
    })
}

struct Asking<'a> {
    harness: &'a dyn RunningHarness,
    principal: &'a str,
    chat: ConversationId,
}

impl<'a> Asking<'a> {
    async fn new(harness: &'a dyn RunningHarness, principal: &'a str) -> Asking<'a> {
        let chat = harness.chat(&harness.person(principal, "make")).await;
        Asking {
            harness,
            principal,
            chat,
        }
    }

    fn by(&self, request_id: &str) -> Opened {
        Opened {
            chat: self.chat.clone(),
            acting: self.harness.person(self.principal, request_id),
        }
    }

    async fn has(&self, model: &str, mode: ConversationApprovalMode) {
        let owner = self.harness.person(self.principal, "look");
        let chosen = self.harness.chosen(&owner, &self.chat).await;
        assert_eq!(chosen, (offered_agent(), model.to_owned(), mode));
    }

    async fn ask(&self, turns: &[&str]) {
        let owner = self.harness.person(self.principal, "ask");
        self.harness.ask(&owner, &self.chat, turns).await;
    }
}

pub async fn running_contract(harness: &dyn RunningHarness) {
    a_model_is_changed_once(harness).await;
    a_model_is_changed_only_on_the_agent_it_was_chosen_for(harness).await;
    the_agent_a_chat_has_does_not_take_it_over(harness).await;
    a_chat_may_do_more_unasked_only_when_told(harness).await;
    a_chat_whose_agent_runs_is_not_started_afresh(harness).await;
    a_chat_without_a_sandbox_gets_no_new_one(harness).await;
    waiting_turns_change_places_and_leave(harness).await;
    a_turn_that_missed_nothing_is_not_asked_again(harness).await;
    a_closed_chat_can_be_closed_again(harness).await;
    nobody_runs_a_chat_that_is_not_theirs(harness).await;
    a_request_without_an_id_runs_nothing(harness).await;
    a_deleted_chat_says_it_is_deleted(harness).await;
}

async fn a_model_is_changed_once(harness: &dyn RunningHarness) {
    let asking = Asking::new(harness, "models").await;
    let runs = harness.runs();
    let to = |request, name| runs.set_model(asking.by(request), None, model(name));
    let changed = Ok(ConversationModelSelection {
        model: model(OTHER_MODEL),
        approval_mode: ConversationApprovalMode::Ask,
        effect: ConversationModelChangeEffect::NextTurn,
    });

    assert_eq!(to("one", OTHER_MODEL).await, changed);
    assert_eq!(to("one", OTHER_MODEL).await, changed);
    assert_eq!(to("one", FIRST_MODEL).await, unknown(Code::RequestReused));
    assert_eq!(
        to("two", OTHER_MODEL).await,
        refused(Code::ModelChangeNotApplied)
    );
    asking.has(OTHER_MODEL, ConversationApprovalMode::Ask).await;
}

async fn a_model_is_changed_only_on_the_agent_it_was_chosen_for(harness: &dyn RunningHarness) {
    let asking = Asking::new(harness, "agents").await;
    let runs = harness.runs();
    let another = AgentId::parse("another").expect("a name");
    let on = |agent| runs.set_model(asking.by("on"), Some(agent), model(OTHER_MODEL));

    assert_eq!(on(another).await, refused(Code::SelectionChanged));
    asking.has(FIRST_MODEL, ConversationApprovalMode::Ask).await;
    assert!(on(offered_agent()).await.is_ok());
}

async fn the_agent_a_chat_has_does_not_take_it_over(harness: &dyn RunningHarness) {
    let asking = Asking::new(harness, "switch").await;

    assert_eq!(
        harness
            .runs()
            .switch_agent(asking.by("switch"), offered_agent(), model(OTHER_MODEL))
            .await,
        refused(Code::InvalidRequest)
    );
    asking.has(FIRST_MODEL, ConversationApprovalMode::Ask).await;
}

async fn a_chat_may_do_more_unasked_only_when_told(harness: &dyn RunningHarness) {
    let asking = Asking::new(harness, "modes").await;
    let runs = harness.runs();
    let to = |request, mode| runs.set_approval_mode(asking.by(request), mode);

    assert_eq!(
        to("one", ConversationApprovalMode::Full).await,
        Ok(ConversationApprovalMode::Full)
    );
    assert_eq!(
        to("one", ConversationApprovalMode::Full).await,
        Ok(ConversationApprovalMode::Full)
    );
    assert_eq!(
        to("one", ConversationApprovalMode::Ask).await,
        unknown(Code::RequestReused)
    );
    asking
        .has(FIRST_MODEL, ConversationApprovalMode::Full)
        .await;
    assert_eq!(
        to("two", ConversationApprovalMode::Ask).await,
        Ok(ConversationApprovalMode::Ask)
    );
}

async fn a_chat_whose_agent_runs_is_not_started_afresh(harness: &dyn RunningHarness) {
    let asking = Asking::new(harness, "afresh").await;

    assert_eq!(
        harness.runs().start_fresh(asking.by("fresh")).await,
        refused(Code::InvalidRequest)
    );
}

async fn a_chat_without_a_sandbox_gets_no_new_one(harness: &dyn RunningHarness) {
    let asking = Asking::new(harness, "sandbox").await;

    assert_eq!(
        harness.runs().reset_sandbox(asking.by("reset"), None).await,
        refused(Code::EnvironmentNotConfigured)
    );
}

async fn waiting_turns_change_places_and_leave(harness: &dyn RunningHarness) {
    let asking = Asking::new(harness, "queue").await;
    asking.ask(&["now", "next", "last"]).await;
    let turns = harness.turns();
    let order = |ids: &[&str]| {
        let ids = ids.iter().map(|id| (*id).to_owned()).collect();
        turns.reorder(asking.by("order"), ids)
    };

    assert_eq!(
        order(&["last", "next"]).await,
        Ok(ConversationReorderOutcome::Applied)
    );
    assert_eq!(
        order(&["last", "next"]).await,
        Ok(ConversationReorderOutcome::Unchanged)
    );
    assert_eq!(
        order(&["next"]).await,
        Ok(ConversationReorderOutcome::QueueChanged)
    );
    assert_eq!(order(&[" "]).await, refused(Code::InvalidRequest));

    let leave = |id: &str| turns.remove(asking.by("leave"), id.to_owned());
    assert_eq!(leave("next").await, Ok(true));
    assert_eq!(leave("next").await, Ok(false));
    assert_eq!(leave("now").await, Ok(false));
    assert_eq!(leave(" ").await, refused(Code::InvalidRequest));
    assert_eq!(
        order(&["last"]).await,
        Ok(ConversationReorderOutcome::Unchanged)
    );
}

fn pressed(chat: Opened) -> Pressed {
    Pressed {
        chat,
        started: Initiation::owner(),
        offers_remember: true,
    }
}

async fn a_turn_that_missed_nothing_is_not_asked_again(harness: &dyn RunningHarness) {
    let asking = Asking::new(harness, "missed").await;
    asking.ask(&["now"]).await;
    for turn in ["now", "never"] {
        let asked = harness
            .turns()
            .ask_again(pressed(asking.by("again")), turn.to_owned());
        assert_eq!(asked.await, refused(Code::InvalidRequest));
    }
}

async fn a_closed_chat_can_be_closed_again(harness: &dyn RunningHarness) {
    let asking = Asking::new(harness, "close").await;
    let turns = harness.turns();

    assert_eq!(turns.close(asking.by("one")).await, Ok(()));
    assert_eq!(turns.close(asking.by("two")).await, Ok(()));
}

async fn every_answer(harness: &dyn RunningHarness, by: impl Fn() -> Opened) -> Vec<NotRun> {
    let (runs, turns) = (harness.runs(), harness.turns());
    let other = || model(OTHER_MODEL);
    vec![
        runs.set_model(by(), None, other()).await.unwrap_err(),
        runs.switch_agent(by(), offered_agent(), other())
            .await
            .unwrap_err(),
        runs.set_approval_mode(by(), ConversationApprovalMode::Full)
            .await
            .unwrap_err(),
        runs.start_fresh(by()).await.unwrap_err(),
        turns.reorder(by(), Vec::new()).await.unwrap_err(),
        turns
            .ask_again(pressed(by()), "turn".to_owned())
            .await
            .unwrap_err(),
        turns.remove(by(), "turn".to_owned()).await.unwrap_err(),
        turns.close(by()).await.unwrap_err(),
    ]
}

async fn nobody_runs_a_chat_that_is_not_theirs(harness: &dyn RunningHarness) {
    let asking = Asking::new(harness, "own").await;
    let nowhere = ConversationId::new("6ba7b810-9dad-41d1-80b4-00c04fd430c8").expect("an id");
    let unseen = refused::<()>(Code::SessionNotFound).unwrap_err();

    for (chat, principal) in [(asking.chat.clone(), "other"), (nowhere, "own")] {
        let by = || Opened {
            chat: chat.clone(),
            acting: harness.person(principal, "take"),
        };
        assert_eq!(every_answer(harness, by).await, vec![unseen.clone(); 8]);
        assert_eq!(
            harness.runs().reset_sandbox(by(), None).await,
            Err(unseen.clone())
        );
    }
}

async fn a_request_without_an_id_runs_nothing(harness: &dyn RunningHarness) {
    let asking = Asking::new(harness, "unnamed").await;
    let invalid = refused::<()>(Code::InvalidRequest).unwrap_err();

    let answers = every_answer(harness, || asking.by(" ")).await;
    assert_eq!(answers, vec![invalid; 8]);
}

async fn a_deleted_chat_says_it_is_deleted(harness: &dyn RunningHarness) {
    let asking = Asking::new(harness, "deleted").await;
    let deleted = refused::<()>(Code::SessionDeleted).unwrap_err();
    let owner = harness.person("deleted", "delete");
    harness.delete(&owner, &asking.chat).await;

    let answers = every_answer(harness, || asking.by("late")).await;
    assert_eq!(answers, vec![deleted.clone(); 8]);
    assert_eq!(
        harness.runs().reset_sandbox(asking.by("late"), None).await,
        Err(deleted)
    );
}
