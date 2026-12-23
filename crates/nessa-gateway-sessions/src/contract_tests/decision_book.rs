use async_trait::async_trait;
use nessa_conversation::application::{
    ConversationCaller, EasyChoices, HelperSettingsChange, HelperSettingsKey,
};
use nessa_product_values::Applied;
use nessa_protocol::product_contract::generated::ConversationErrorCode as Code;
use nessa_session_view::domain::ConversationId;
use nessa_session_view::view::{
    OwnerAsk, OwnerDecisionOutcome, MAX_AUTO_PICK_SECONDS, MIN_AUTO_PICK_SECONDS,
};

use super::an_ask;
use crate::decisions::{ChatDecisions, DecisionHelper, DecisionHistory, Explanation, LogPage};
use crate::door::Opened;
use crate::failed::Failed;
use crate::stand_ins::Came;

#[async_trait]
pub trait DecisionBookHarness: Sync {
    fn person(&self, principal: &str, request_id: &str) -> ConversationCaller;

    fn chats(&self) -> &dyn ChatDecisions;

    fn history(&self) -> &dyn DecisionHistory;

    fn helper(&self) -> &dyn DecisionHelper;

    async fn put(&self, owner: &ConversationCaller, ask: OwnerAsk, came: Came) -> ConversationId;

    async fn ask_again(&self, owner: &ConversationCaller, chat: &ConversationId, ask: OwnerAsk);

    async fn put_note(&self, owner: &ConversationCaller, note: &str);
}

const fn refused(code: Code) -> Failed {
    Failed {
        code,
        applied: Applied::No,
    }
}

fn opened(chat: &ConversationId, by: &ConversationCaller) -> Opened {
    Opened {
        chat: chat.clone(),
        acting: by.clone(),
    }
}

pub async fn decision_book_contract(harness: &dyn DecisionBookHarness) {
    a_pause_holds_until_it_is_taken_back(harness).await;
    a_pause_needs_a_waiting_decision_of_theirs(harness).await;
    the_log_goes_back_page_by_page(harness).await;
    a_page_that_makes_no_sense_is_refused(harness).await;
    the_overview_counts_what_was_decided(harness).await;
    a_reason_is_kept_for_a_settled_decision_only(harness).await;
    a_returned_decision_is_shown_again_once(harness).await;
    a_returned_decision_waits_its_turn(harness).await;
    a_note_is_forgotten_once_by_its_owner(harness).await;
}

async fn a_pause_holds_until_it_is_taken_back(harness: &dyn DecisionBookHarness) {
    let owner = harness.person("pauser", "pause");
    let ask = an_ask(&owner, '1', true);
    let chat = harness.put(&owner, ask.clone(), Came::Waiting).await;
    let chats = harness.chats();
    for (paused, applied) in [(true, true), (true, false), (false, true), (false, false)] {
        let told = chats
            .pause_pick(opened(&chat, &owner), &ask.ask_id, paused)
            .await;
        assert_eq!(told, Ok(applied));
        let read = chats.asked_in(opened(&chat, &owner)).await.expect("reads");
        assert!(read.complete);
        assert_eq!(read.decisions.len(), 1);
        assert_eq!(read.decisions[0].ask.ask_id, ask.ask_id);
        assert_eq!(read.decisions[0].outcome, None);
        assert_eq!(read.decisions[0].auto_pick_paused, paused);
    }
}

async fn a_pause_needs_a_waiting_decision_of_theirs(harness: &dyn DecisionBookHarness) {
    let owner = harness.person("settler", "pause");
    let ask = an_ask(&owner, '2', true);
    let chat = harness.put(&owner, ask.clone(), Came::Answered).await;
    let chats = harness.chats();
    for id in [ask.ask_id.as_str(), &"f".repeat(32)] {
        let told = chats.pause_pick(opened(&chat, &owner), id, true).await;
        assert_eq!(told, Ok(false));
    }
    let read = chats.asked_in(opened(&chat, &owner)).await.expect("reads");
    assert!(matches!(
        read.decisions[0].outcome,
        Some(OwnerDecisionOutcome::Decided { .. })
    ));
}

async fn the_log_goes_back_page_by_page(harness: &dyn DecisionBookHarness) {
    let owner = harness.person("reader", "log");
    let asks = ['3', '4', '5'].map(|key| an_ask(&owner, key, true));
    for (ask, came) in asks
        .iter()
        .zip([Came::Waiting, Came::Answered, Came::Answered])
    {
        harness.put(&owner, ask.clone(), came).await;
    }
    let mut cursor = None;
    let mut read = Vec::new();
    for pages_left in (0..3).rev() {
        let page = LogPage {
            project: Some("default".to_owned()),
            cursor,
            limit: Some(1),
        };
        let told = harness.history().log(owner.clone(), page).await;
        let told = told.expect("reads");
        assert_eq!(told.rows.len(), 1);
        assert!(!told.rows[0].against_recommendation);
        assert_eq!(told.rows[0].row.outcome.is_some(), pages_left > 0);
        read.push(told.rows[0].row.ask.ask_id.clone());
        assert_eq!(told.next_cursor.is_some(), pages_left > 0);
        cursor = told.next_cursor;
    }
    let newest_first: Vec<_> = asks.iter().rev().map(|ask| ask.ask_id.clone()).collect();
    assert_eq!(read, newest_first);

    let whole = harness.history().log(owner, LogPage::default()).await;
    assert_eq!(whole.expect("reads").rows.len(), 3);
    let stranger = harness.person("passer", "log");
    let theirs = harness.history().log(stranger, LogPage::default()).await;
    assert!(theirs.expect("reads").rows.is_empty());
}

async fn a_page_that_makes_no_sense_is_refused(harness: &dyn DecisionBookHarness) {
    let owner = harness.person("reader", "log");
    let cursors = ["", "0", "01", "-1", "+1", "two"];
    let cursors = cursors.map(|cursor| (Some(cursor.to_owned()), None));
    let limits = [(None, Some(0)), (None, Some(100_000))];
    for (cursor, limit) in cursors.into_iter().chain(limits) {
        let page = LogPage {
            project: None,
            cursor,
            limit,
        };
        let told = harness.history().log(owner.clone(), page.clone()).await;
        assert_eq!(told, Err(refused(Code::InvalidRequest)), "{page:?}");
    }
}

async fn the_overview_counts_what_was_decided(harness: &dyn DecisionBookHarness) {
    let owner = harness.person("counter", "overview");
    let none = harness.history().overview(owner.clone(), None).await;
    assert_eq!(none.expect("reads").totals.decided, 0);
    let (answered, waiting) = (an_ask(&owner, '6', true), an_ask(&owner, '7', true));
    harness.put(&owner, answered, Came::Answered).await;
    harness.put(&owner, waiting, Came::Waiting).await;
    for (project, decided) in [(None, 1), (Some("default"), 1), (Some("ch_aaaaaaaaaa"), 0)] {
        let project = project.map(str::to_owned);
        let told = harness.history().overview(owner.clone(), project.clone());
        let told = told.await.expect("reads");
        assert_eq!(told.project_id, project);
        let totals = told.totals;
        assert_eq!((totals.decided, totals.by_you), (decided, decided));
    }
}

async fn a_reason_is_kept_for_a_settled_decision_only(harness: &dyn DecisionBookHarness) {
    let owner = harness.person("explainer", "why");
    let stranger = harness.person("passer", "why");
    let (settled, waiting) = (an_ask(&owner, '8', true), an_ask(&owner, '9', true));
    let chat = harness.put(&owner, settled.clone(), Came::Answered).await;
    let other = harness.put(&owner, waiting.clone(), Came::Waiting).await;
    let why = |chat: Option<&ConversationId>, ask: &str| Explanation {
        chat: chat.cloned(),
        ask: ask.to_owned(),
        reason: "Somebody still calls it.".to_owned(),
    };
    let missing = refused(Code::ConversationNotFound);
    let history = harness.history();
    for (by, asked, no) in [
        (&owner, why(None, &"e".repeat(32)), missing),
        (&owner, why(Some(&other), &settled.ask_id), missing),
        (&stranger, why(None, &settled.ask_id), missing),
        (&owner, why(None, "short"), refused(Code::InvalidRequest)),
        (
            &owner,
            why(None, &waiting.ask_id),
            refused(Code::AskNotSettled),
        ),
    ] {
        assert_eq!(history.explain(by.clone(), asked).await, Err(no));
    }
    let blank = Explanation {
        reason: " ".to_owned(),
        ..why(None, &settled.ask_id)
    };
    let told = history.explain(owner.clone(), blank).await;
    assert_eq!(told, Err(refused(Code::InvalidRequest)));
    for at in [None, Some(&chat)] {
        let kept = history.explain(owner.clone(), why(at, &settled.ask_id));
        let kept = kept.await.expect("keeps");
        assert_eq!(kept.ask_id, settled.ask_id);
        assert_eq!(kept.reason, "Somebody still calls it.");
    }
    let log = history.log(owner, LogPage::default()).await.expect("reads");
    let row = log
        .rows
        .iter()
        .find(|row| row.row.ask.ask_id == settled.ask_id);
    let reason = row.and_then(|row| row.row.reason.as_deref());
    assert_eq!(reason, Some("Somebody still calls it."));
}

async fn a_returned_decision_is_shown_again_once(harness: &dyn DecisionBookHarness) {
    let owner = harness.person("returned", "show");
    let stranger = harness.person("passer", "show");
    let sent_back = an_ask(&owner, 'a', true);
    let answered = an_ask(&owner, 'b', true);
    let chat = harness
        .put(&owner, sent_back.clone(), Came::SentBackByHelper)
        .await;
    let other = harness.put(&owner, answered.clone(), Came::Answered).await;
    let helper = harness.helper();
    let queue = helper.queue(owner.clone(), None).await.expect("reads");
    let waiting: Vec<_> = queue.returned.iter().map(|row| &row.ask.ask_id).collect();
    assert_eq!(waiting, [&sent_back.ask_id]);

    let show = |by: &ConversationCaller, chat: &ConversationId, ask: &OwnerAsk| {
        helper.show_anyway(by.clone(), chat.clone(), ask.ask_id.clone())
    };
    let missing = Err(refused(Code::ConversationNotFound));
    assert_eq!(show(&stranger, &chat, &sent_back).await, missing);
    assert_eq!(show(&owner, &other, &sent_back).await, missing);
    let not_returned = Err(refused(Code::AskNotReturned));
    assert_eq!(show(&owner, &other, &answered).await, not_returned);

    let again = show(&owner, &chat, &sent_back).await.expect("shows");
    assert_ne!(again.ask_id, sent_back.ask_id);
    assert_eq!(again.question, sent_back.question);
    assert_eq!(show(&owner, &chat, &sent_back).await, not_returned);
    let queue = helper.queue(owner.clone(), None).await.expect("reads");
    assert!(queue.returned.is_empty());
    let read = harness.chats().asked_in(opened(&chat, &owner)).await;
    let read = read.expect("reads").decisions;
    assert!(read
        .iter()
        .any(|told| told.ask.ask_id == again.ask_id && told.outcome.is_none()));
}

async fn a_returned_decision_waits_its_turn(harness: &dyn DecisionBookHarness) {
    let owner = harness.person("busy", "show");
    let (sent_back, newer) = (an_ask(&owner, 'c', true), an_ask(&owner, 'd', true));
    let chat = harness
        .put(&owner, sent_back.clone(), Came::SentBackByHelper)
        .await;
    harness.ask_again(&owner, &chat, newer).await;
    let shown = harness
        .helper()
        .show_anyway(owner, chat, sent_back.ask_id)
        .await;
    assert_eq!(shown, Err(refused(Code::StalePermission)));
}

async fn a_note_is_forgotten_once_by_its_owner(harness: &dyn DecisionBookHarness) {
    let owner = harness.person("noted", "forget");
    let stranger = harness.person("passer", "forget");
    let note = "d".repeat(32);
    harness.put_note(&owner, &note).await;
    let helper = harness.helper();
    for (by, forgot) in [(&stranger, false), (&owner, true), (&owner, false)] {
        let told = helper.forget_note(by.clone(), note.clone()).await;
        assert_eq!(told, Ok(forgot));
    }
    for bad in [String::new(), "n".repeat(65)] {
        let told = helper.forget_note(owner.clone(), bad).await;
        assert_eq!(told, Err(refused(Code::InvalidRequest)));
    }
}

pub async fn helper_settings_contract(harness: &dyn DecisionBookHarness) {
    let owner = harness.person("tuner", "set");
    let neighbour = harness.person("neighbour", "set");
    let helper = harness.helper();
    let default = || Some("default".to_owned());
    let screen = |value| HelperSettingsChange::Set {
        key: HelperSettingsKey::Screen,
        value,
    };
    let first = helper.settings(owner.clone(), None).await.expect("reads");
    assert_eq!(first.rev, 1);
    let was = first.defaults.screen;

    for (base, code) in [(0, Code::InvalidRequest), (2, Code::RuleStale)] {
        let set = helper.set(owner.clone(), None, screen(!was), base).await;
        assert_eq!(set, Err(refused(code)));
    }
    let easy = |after_seconds| HelperSettingsChange::SetEasyChoices {
        level: EasyChoices::Wait,
        after_seconds,
    };
    let nobody = HelperSettingsChange::SetModel {
        agent: "nobody".to_owned(),
        model: "test-model".to_owned(),
    };
    for (change, code) in [
        (easy(MIN_AUTO_PICK_SECONDS - 1), Code::InvalidRequest),
        (easy(MAX_AUTO_PICK_SECONDS + 1), Code::InvalidRequest),
        (nobody, Code::AgentNotConfigured),
    ] {
        let set = helper.set(owner.clone(), None, change, 2).await;
        assert_eq!(set, Err(refused(code)));
    }
    let nowhere = Some("ch_aaaaaaaaaa".to_owned());
    let missing = Err(refused(Code::ChannelNotFound));
    assert_eq!(
        helper.settings(owner.clone(), nowhere.clone()).await,
        missing
    );
    let set = helper.set(owner.clone(), nowhere.clone(), screen(!was), 1);
    assert_eq!(set.await, missing);
    let queue = helper.queue(owner.clone(), nowhere).await;
    assert_eq!(queue, Err(refused(Code::ChannelNotFound)));

    let set = helper.set(owner.clone(), None, screen(!was), 1).await;
    let set = set.expect("sets");
    assert_eq!((set.rev, set.defaults.screen), (2, !was));
    let stale = helper.set(owner.clone(), None, screen(was), 1).await;
    assert_eq!(stale, Err(refused(Code::RuleStale)));
    let theirs = helper.settings(neighbour, None).await.expect("reads");
    assert_eq!((theirs.rev, theirs.defaults.screen), (1, was));

    let here = helper.settings(owner.clone(), default()).await;
    let here = here.expect("reads");
    assert_eq!((here.rev, here.own.is_none()), (2, true));
    let own = helper.set(owner.clone(), default(), HelperSettingsChange::Own, 2);
    let own = own.await.expect("sets");
    assert_eq!(own.own.as_ref().map(|flags| flags.screen), Some(!was));
    let alone = helper
        .set(owner.clone(), default(), screen(was), own.rev)
        .await
        .expect("sets");
    assert_eq!(alone.own.as_ref().map(|flags| flags.screen), Some(was));
    assert_eq!(alone.defaults.screen, !was);
    let back = HelperSettingsChange::Inherit;
    let back = helper.set(owner, default(), back, alone.rev).await;
    assert_eq!(back.expect("sets").own, None);
}
