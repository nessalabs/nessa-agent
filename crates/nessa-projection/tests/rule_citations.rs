use super::tests::{completed_snapshot, projection};
use crate::projection::Projection;
use nessa_agent_domain::agent_execution::{
    executions::{ExecutionId, MessageChunk, MessageId},
    prompts::{ProjectRuleContext, PromptText, UserMessage},
    tools::{ToolCallId, ToolCallUpdate, ToolStatus},
};
use nessa_agent_ports::agent_execution::executions::{ExecutionEvent, ExecutionUpdate};
use nessa_session_view::view::ConversationView;

fn view_with_rules(
    turn: &str,
    events: Vec<ExecutionEvent>,
    rules: Vec<ProjectRuleContext>,
) -> ConversationView {
    let mut snap = completed_snapshot(turn, events);
    snap.invocations[0].request.user_message =
        UserMessage::text_only(PromptText::new("go").unwrap())
            .with_project_rules(rules)
            .unwrap();
    Projection::new("c".into(), projection().read().capabilities, Some(&snap)).read()
}

#[test]
fn projection_strips_trailing_citations_across_parts_skips_serde_and_preserves_fences_or_tools() {
    let id = |s: &str| ExecutionId::new(s).unwrap();
    let mid = |s: &str| MessageId::new(s).unwrap();
    let r1 = ProjectRuleContext::new("no-unwrap", 3, "Avoid unwrap.").unwrap();
    let r2 = ProjectRuleContext::new("stale", 2, "Rev 2.").unwrap();
    let msg = |t: &str, c: MessageChunk| ExecutionEvent::new(id(t), ExecutionUpdate::Message(c));
    let v = view_with_rules(
        "t1",
        vec![msg(
            "t1",
            MessageChunk::text(
                "Refactored.\n\n[nessa-rules: no-unwrap@3, stale@1, ghost@2, no-unwrap@3]\n",
            ),
        )],
        vec![r1.clone(), r2],
    );
    assert_eq!(
        (
            v.messages[0].parts[0].text.as_str(),
            v.messages[0].retained_text
        ),
        ("Refactored.", 11)
    );
    assert_eq!(v.messages[0].rule_citations, vec![("no-unwrap".into(), 3)]);
    let j = serde_json::to_value(&v).unwrap();
    assert!(
        j["messages"][0].get("ruleCitations").is_none()
            && j["messages"][0].get("rule_citations").is_none()
    );

    let split = view_with_rules(
        "t2",
        vec![
            msg(
                "t2",
                MessageChunk::text("Done.\n\n[nessa-").with_message_id(mid("m1")),
            ),
            msg(
                "t2",
                MessageChunk::text("rules: no-unwrap@3]").with_message_id(mid("m2")),
            ),
        ],
        vec![r1.clone()],
    );
    let txt: String = split.messages[0]
        .parts
        .iter()
        .map(|p| p.text.as_str())
        .collect();
    assert_eq!(
        (txt.as_str(), split.messages[0].retained_text),
        ("Done.", 5)
    );
    assert_eq!(
        split.messages[0].rule_citations,
        vec![("no-unwrap".into(), 3)]
    );

    let ftxt = "Example:\n```md\n[nessa-rules: no-unwrap@3]";
    let f = view_with_rules(
        "t3",
        vec![msg("t3", MessageChunk::text(ftxt))],
        vec![r1.clone()],
    );
    assert!(f.messages[0].parts[0].text == ftxt && f.messages[0].rule_citations.is_empty());

    let call = ToolCallUpdate::new(
        ToolCallId::new("c1").unwrap(),
        Some("Run".into()),
        None,
        Some(ToolStatus::Completed),
        None,
        None,
    );
    let t = view_with_rules(
        "t4",
        vec![
            msg("t4", MessageChunk::text("Mid\n[nessa-rules: no-unwrap@3]")),
            ExecutionEvent::new(id("t4"), ExecutionUpdate::Tool(call)),
        ],
        vec![r1],
    );
    assert!(
        t.messages[0].parts[0].text == "Mid\n[nessa-rules: no-unwrap@3]"
            && t.messages[0].rule_citations.is_empty()
    );
}
