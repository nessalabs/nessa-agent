use super::tests::{committed, completed_snapshot, projection, scheduled};
use crate::projection::{bound_view, earlier_turns, Projection, MAX_VIEW_BYTES};
use crate::reply_from;
use crate::tool_uis::NoMcpToolUis;
use nessa_agent_domain::agent_execution::executions::{
    AgentSource, ExecutionId, ExecutionOutcome, Initiation, InvocationStage, MessageChunk,
};
use nessa_agent_domain::agent_execution::prompts::{
    MessageSender, PersonWords, PromptText, UserMessage,
};
use nessa_agent_domain::agent_execution::questions::{
    AgentQuestion, AnswerOption, AnswerShape, Question, QuestionChoice, QuestionId,
};
use nessa_agent_domain::agent_execution::tools::{ToolCallId, ToolCallUpdate, ToolStatus};
use nessa_agent_ports::agent_execution::agents::AgentError;
use nessa_agent_ports::agent_execution::executions::{ExecutionEvent, ExecutionUpdate};
use nessa_agent_ports::agent_execution::sessions::{
    InvocationRecord, PostRecord, PostText, SessionSnapshot,
};
use nessa_session_view::view::{
    ConversationBound, ConversationMessage, ConversationMessageStatus, ConversationPoint,
    ConversationView,
};
use std::collections::HashSet;
use std::sync::Arc;

fn id(turn: &str) -> ExecutionId {
    ExecutionId::new(turn).unwrap()
}

fn turn(name: &str, sender: MessageSender) -> InvocationRecord {
    let said = |text: &str| {
        ExecutionEvent::new(id(name), ExecutionUpdate::Message(MessageChunk::text(text)))
    };
    let call = ToolCallUpdate::new(
        ToolCallId::new("call").unwrap(),
        Some("Run".into()),
        None,
        Some(ToolStatus::Completed),
        None,
        None,
    );
    let events = vec![
        said("looking"),
        ExecutionEvent::new(id(name), ExecutionUpdate::Tool(call)),
        said(&format!("reply {name}")),
    ];
    let mut record = completed_snapshot(name, events).invocations.remove(0);
    record.request.user_message =
        UserMessage::text_only(PromptText::new(format!("asked {name}")).unwrap()).sent_by(sender);
    record
}

fn source() -> MessageSender {
    MessageSender::Agent(
        AgentSource::new("00000000-0000-4000-8000-000000000009", id("their")).unwrap(),
    )
}

fn chat(turns: Vec<InvocationRecord>, posts: &[(&str, usize, &str)]) -> SessionSnapshot {
    let mut snapshot = completed_snapshot("turn", Vec::new());
    snapshot.invocations = turns;
    snapshot.posts = Some(
        posts
            .iter()
            .map(|(turn, after_events, text)| PostRecord {
                turn: id(turn),
                after_events: *after_events,
                after_message: None,
                text: PostText::new(*text).unwrap(),
            })
            .collect(),
    );
    snapshot
}

fn view_of(snapshot: &SessionSnapshot, live: &[&str]) -> ConversationView {
    bound_view(
        Projection::from_snapshot(
            "conversation".into(),
            projection().read().capabilities,
            Some(snapshot),
            live.iter().map(|id| (*id).to_owned()).collect(),
            None,
        )
        .read(),
    )
}

fn texts(message: &ConversationMessage) -> Vec<&str> {
    message
        .parts
        .iter()
        .map(|part| part.text.as_str())
        .collect()
}

fn in_order(message: &ConversationMessage) -> bool {
    message
        .parts
        .windows(2)
        .all(|pair| pair[0].offset < pair[1].offset)
}

#[test]
fn a_conversation_that_shows_everything_is_not_cut() {
    let mut snapshot = chat(vec![turn("a", MessageSender::Person)], &[]);
    snapshot.posts = None;
    let view = view_of(&snapshot, &[]);
    assert_eq!(view.posts_only, None);
    assert_eq!(view.tools.len(), 1);
    assert_eq!(view.messages[0].parts.len(), 3);
    assert_eq!(reply_from(&snapshot, "a"), Some(0));
}

#[test]
fn a_turn_the_person_wrote_shows_its_posts_or_else_its_reply() {
    let snapshot = chat(
        vec![
            turn("posted", MessageSender::Person),
            turn("silent", MessageSender::Person),
        ],
        &[("posted", 1, "first"), ("posted", 1, "second")],
    );
    let view = view_of(&snapshot, &[]);
    assert_eq!(view.posts_only, Some(true));
    assert!(view.tools.is_empty());
    assert_eq!(texts(&view.messages[0]), ["first", "second"]);
    assert_eq!(texts(&view.messages[1]), ["reply silent"]);
    assert_eq!(view.messages[1].user_text, "asked silent");
    assert!(view.messages.iter().all(in_order));
    assert_ne!(
        view.messages[0].parts[0].message_id,
        view.messages[0].parts[1].message_id
    );
    assert_eq!(reply_from(&snapshot, "posted"), None);
    assert_eq!(reply_from(&snapshot, "silent"), Some(0));
}

#[test]
fn a_turn_nobody_wrote_shows_only_what_it_posted() {
    let snapshot = chat(
        vec![turn("quiet", source()), turn("news", source())],
        &[("news", 2, "The build is red.")],
    );
    let view = view_of(&snapshot, &[]);
    for message in &view.messages {
        assert_eq!(message.user_text, "");
        assert_eq!(message.agent, None);
    }
    assert_eq!(texts(&view.messages[0]), Vec::<&str>::new());
    assert_eq!(texts(&view.messages[1]), ["The build is red."]);
    assert_eq!(reply_from(&snapshot, "quiet"), None);
}

#[test]
fn a_running_turn_shows_its_posts_and_nothing_else_of_its_work() {
    let mut running = turn("a", MessageSender::Person);
    running.result = None;
    let snapshot = chat(vec![running], &[("a", 1, "On it.")]);
    let view = view_of(&snapshot, &["a"]);
    assert_eq!(view.messages[0].status, ConversationMessageStatus::Running);
    assert_eq!(texts(&view.messages[0]), ["On it."]);
    assert!(view.tools.is_empty());
}

#[test]
fn a_message_the_person_steered_in_is_answered_only_by_a_later_post() {
    for (sender, posted, shown) in [
        (MessageSender::Person, 2, vec!["posted", "reply a"]),
        (MessageSender::Person, 3, vec!["posted"]),
        (source(), 2, vec!["posted"]),
    ] {
        let mut steered = scheduled("steer", InvocationStage::Injected, Some("a"));
        steered.scheduling.truncate(2);
        steered.target_event_offset = Some(2);
        steered.request.user_message = steered.request.user_message.clone().sent_by(sender);
        let snapshot = chat(
            vec![turn("a", MessageSender::Person), steered],
            &[("a", posted, "posted")],
        );
        let view = view_of(&snapshot, &[]);
        assert_eq!(texts(&view.messages[0]), shown, "posted at {posted}");
        assert!(in_order(&view.messages[0]));
    }
}

#[test]
fn a_message_the_person_wrote_in_shows_what_came_of_it() {
    let words = |text: &str| {
        ExecutionEvent::new(id("a"), ExecutionUpdate::Message(MessageChunk::text(text)))
    };
    let call = turn("a", MessageSender::Person).events.remove(1);
    let on_it = [("a", 1, "On it.")];
    for (events, wrote, posts, from, shown) in [
        (
            vec![words("Three."), call.clone()],
            1,
            &[][..],
            0,
            vec!["Three.", ""],
        ),
        (
            vec![words("Unseen"), call.clone()],
            1,
            &on_it,
            1,
            vec!["On it.", ""],
        ),
        (vec![words("Three.")], 1, &[], 0, vec!["Three."]),
        (
            vec![words("Look"), call.clone(), words("Done.")],
            1,
            &[],
            1,
            vec!["Done."],
        ),
        (
            vec![call, words("It is gr"), words("een.")],
            2,
            &[],
            1,
            vec!["It is gr", "een."],
        ),
    ] {
        let mut asked = turn("a", MessageSender::Person);
        asked.events = events;
        let mut steered = scheduled("steer", InvocationStage::Injected, Some("a"));
        steered.scheduling.truncate(2);
        steered.target_event_offset = Some(wrote);
        let snapshot = chat(vec![asked, steered], posts);
        assert_eq!(reply_from(&snapshot, "a"), Some(from), "{shown:?}");
        let view = view_of(&snapshot, &[]);
        assert_eq!(texts(&view.messages[0]), shown);
        assert!(in_order(&view.messages[0]));
        assert_eq!(
            view.tools.len(),
            shown.iter().filter(|text| text.is_empty()).count()
        );
    }
}

#[test]
fn a_message_stays_after_the_posts_made_before_it() {
    let sent = |name: &str, at: usize| {
        let mut steered = scheduled(name, InvocationStage::Injected, Some("a"));
        steered.scheduling.truncate(2);
        steered.target_event_offset = Some(at);
        steered
    };
    let mut snapshot = chat(
        vec![
            turn("a", MessageSender::Person),
            sent("one", 1),
            sent("two", 2),
        ],
        &[
            ("a", 1, "first"),
            ("a", 1, "second"),
            ("a", 1, "third"),
            ("a", 3, "last"),
        ],
    );
    let posts = snapshot.posts.as_mut().unwrap();
    posts[2].after_message = Some(id("one"));
    posts[3].after_message = Some(id("two"));
    let view = view_of(&snapshot, &[]);
    let offsets: Vec<_> = view.messages[0]
        .parts
        .iter()
        .map(|part| part.offset)
        .collect();
    assert_eq!(offsets, [1, 2, 3, 4]);
    assert_eq!(view.messages[1].steering_offset, Some(3));
    assert_eq!(view.messages[2].steering_offset, Some(4));
}

#[test]
fn a_post_saved_without_its_message_keeps_the_order_of_events() {
    let mut steered = scheduled("one", InvocationStage::Injected, Some("a"));
    steered.scheduling.truncate(2);
    steered.target_event_offset = Some(2);
    let turns = vec![turn("a", MessageSender::Person), steered];
    let snapshot = chat(turns, &[("a", 1, "first"), ("a", 3, "answer")]);
    let view = view_of(&snapshot, &[]);
    assert_eq!(view.messages[1].steering_offset, Some(2));
    assert_eq!(view.messages[0].parts.last().unwrap().offset, 3);
}

#[test]
fn a_post_alone_makes_another_revision() {
    let revision = |posts| {
        let snapshot = chat(vec![turn("a", MessageSender::Person)], posts);
        let view = view_of(&snapshot, &[]);
        view.revision.split_once(':').unwrap().1.to_owned()
    };
    assert_eq!(revision(&[]), revision(&[]));
    assert_ne!(revision(&[]), revision(&[("a", 1, "posted")]));
}

#[test]
fn a_waiting_message_shows_only_when_no_agent_sent_it() {
    for (sender, shown) in [(source(), ""), (MessageSender::Person, "asked waiting")] {
        let mut waiting = turn("waiting", sender);
        waiting.result = None;
        waiting.events.clear();
        if let MessageSender::Agent(source) = waiting.request.user_message.sender() {
            waiting.initiation = Initiation::agent(source.clone());
        }
        let snapshot = chat(vec![waiting], &[]);
        let mut projection = Projection::from_snapshot(
            "conversation".into(),
            projection().read().capabilities,
            Some(&snapshot),
            HashSet::from(["waiting".to_owned()]),
            None,
        );
        assert!(projection.replace_committed(
            &committed("incarnation", 1, 1, 1, Some(&snapshot)),
            &[id("waiting")],
            None,
        ));
        let view = projection.read();
        assert_eq!(view.pending.len(), 1);
        assert_eq!(view.pending[0].text, shown);
        assert_eq!(view.messages[0].user_text, shown);
        assert_eq!(
            view.pending[0].agent.is_some(),
            view.messages[0].agent.is_some()
        );
    }
}

#[test]
fn a_failure_shows_and_a_turn_done_without_a_word_shows_what_it_did() {
    let mut failed = turn("failed", source());
    failed.result = Some(Err(AgentError::AuditFailure));
    let wordless = |name: &str| {
        let mut record = turn(name, MessageSender::Person);
        record
            .events
            .retain(|event| matches!(event.update(), ExecutionUpdate::Tool(_)));
        record.events.push(ExecutionEvent::new(
            id(name),
            ExecutionUpdate::Message(MessageChunk::thought("unposted")),
        ));
        record
    };
    let mut stopped = wordless("stopped");
    stopped.result = Some(Ok(ExecutionOutcome::Cancelled));
    let snapshot = chat(vec![failed, wordless("wordless"), stopped], &[]);
    let view = view_of(&snapshot, &[]);
    assert_eq!(view.messages[0].status, ConversationMessageStatus::Failed);
    assert!(view.messages[0].error.is_some());
    assert_eq!(texts(&view.messages[0]), Vec::<&str>::new());
    assert_eq!(view.messages[1].parts.len(), 1);
    assert_eq!(view.messages[1].parts[0].kind, "tool");
    assert!(view.messages[2].parts.is_empty());
    assert_eq!(view.tools.len(), 1);
}

#[test]
fn a_turn_that_goes_on_with_the_persons_answers_for_it() {
    let mut first = turn("first", MessageSender::Person);
    first.result = Some(Ok(ExecutionOutcome::Cancelled));
    let mut again = turn("again", MessageSender::Internal);
    again.resumed_from = Some(id("first"));
    let snapshot = chat(vec![first, again], &[]);
    assert_eq!(reply_from(&snapshot, "again"), Some(0));
    let mut steered = scheduled("steer", InvocationStage::Injected, Some("report"));
    steered.target_event_offset = Some(1);
    let mut again = turn("again", source());
    again.resumed_from = Some(id("report"));
    let snapshot = chat(vec![turn("report", source()), steered, again], &[]);
    let view = view_of(&snapshot, &[]);
    let again = view.messages.last().unwrap();
    assert_eq!(texts(again), ["reply again"]);
    assert_eq!(again.user_text, "");
}

#[test]
fn a_turn_no_agent_sent_answers_for_itself() {
    let task = turn("task", MessageSender::Internal);
    let snapshot = chat(vec![turn("report", source()), task], &[]);
    assert_eq!(reply_from(&snapshot, "report"), None);
    assert_eq!(reply_from(&snapshot, "task"), Some(0));
}

#[test]
fn an_earlier_page_shows_a_turn_as_the_view_did() {
    let turns: Vec<_> = (0..4)
        .map(|n| turn(&format!("t{n}"), MessageSender::Person))
        .collect();
    let snapshot = chat(turns, &[("t1", 2, "posted t1")]);
    let page = earlier_turns(
        "conversation",
        &snapshot,
        Arc::new(NoMcpToolUis),
        &ConversationBound::Point(ConversationPoint {
            execution_id: "t3".into(),
            at: None,
        }),
        None,
        &HashSet::new(),
    )
    .unwrap();
    let view = view_of(&snapshot, &[]);
    assert!(page.tools.is_empty());
    assert_eq!(page.messages.len(), 3);
    for (earlier, shown) in page.messages.iter().zip(&view.messages) {
        assert_eq!(earlier.parts, shown.parts);
    }
}

#[test]
fn posts_too_long_for_a_view_are_read_again_as_earlier_ones() {
    let long: Vec<String> = (0..PostRecord::MAX_PER_TURN)
        .map(|n| format!("{n:02}{}", "\n".repeat(PostText::MAX_BYTES - 2)))
        .collect();
    let posts: Vec<_> = long.iter().map(|text| ("a", 1, text.as_str())).collect();
    let snapshot = chat(vec![turn("a", MessageSender::Person)], &posts);
    let view = view_of(&snapshot, &[]);
    assert!(serde_json::to_vec(&view).unwrap().len() <= MAX_VIEW_BYTES);
    let mut kept: Vec<String> = Vec::new();
    let mut message = view.messages[0].clone();
    loop {
        let text: String = message
            .parts
            .iter()
            .map(|part| part.text.as_str())
            .collect();
        kept.insert(0, text);
        let Some(at) = message.starts_at else { break };
        let page = earlier_turns(
            "conversation",
            &snapshot,
            Arc::new(NoMcpToolUis),
            &ConversationBound::Point(ConversationPoint {
                execution_id: "a".into(),
                at: Some(at),
            }),
            None,
            &HashSet::new(),
        )
        .unwrap();
        message = page.messages[0].clone();
    }
    assert_eq!(kept.concat(), long.concat());
}

#[test]
fn spec_words_004_the_chat_shows_words_passed_on_and_not_in_a_hidden_turn() {
    let MessageSender::Agent(lead) = source() else {
        unreachable!()
    };
    let mut handed = turn("handed", source());
    handed.initiation = Initiation::agent(lead);
    let words = PersonWords::new(id("theirs"), PromptText::new("Keep it").unwrap()).unwrap();
    handed.request.user_message = handed.request.user_message.passing_on(vec![words]).unwrap();
    let mut shown = chat(vec![handed.clone()], &[]);
    shown.posts = None;
    let view = view_of(&shown, &[]);
    let [passed] = view.messages[0].person_words.as_slice() else {
        panic!("{:?}", view.messages[0].person_words);
    };
    assert_eq!(
        (passed.execution_id.as_str(), passed.text.as_str()),
        ("theirs", "Keep it")
    );
    let posted = view_of(&chat(vec![handed], &[("handed", 1, "Done.")]), &[]);
    assert!(posted
        .messages
        .iter()
        .all(|message| message.person_words.is_empty()));
}

#[test]
fn spec_panelask_016_a_chat_of_posts_keeps_the_answer() {
    let mut asking = turn("asking", MessageSender::Person);
    let question = QuestionId::new("7").unwrap();
    let day = Question::new(
        "day",
        "Which day?",
        None,
        AnswerShape::One,
        vec![AnswerOption::new("sun", "Sunday", None).unwrap()],
        None,
        false,
    )
    .unwrap();
    let asked = AgentQuestion::new("Which day?", vec![day]).unwrap();
    let chosen = QuestionChoice::new("day", vec!["sun".into()], None).unwrap();
    asking.events.splice(
        1..1,
        [
            ExecutionUpdate::QuestionAsked {
                id: question.clone(),
                question: asked,
            },
            ExecutionUpdate::QuestionAnswered {
                id: question,
                choices: Some(vec![chosen]),
            },
        ]
        .map(|update| ExecutionEvent::new(id("asking"), update)),
    );
    let posts = [("asking", 1, "asking you"), ("asking", 5, "done")];
    for live in [&[][..], &["asking"]] {
        let mut asking = asking.clone();
        if !live.is_empty() {
            asking.result = None;
        }
        let view = view_of(&chat(vec![asking], &posts), live);
        let message = &view.messages[0];
        assert_eq!(texts(message), ["asking you", "Which day?\nSunday", "done"]);
        assert!(in_order(message));
    }
}
