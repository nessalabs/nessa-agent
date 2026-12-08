use nessa_policy_table::{check, Change, Decision, Row};

use super::super::bundle::{Bundle, POLICY_FILES, SCHEMA};
use super::CedarAppCallPolicyEvaluator;
use crate::application::{AppCallPolicyEvaluator, AppQuestion, ToolDecision, UnreviewedMessage};

const APPS: &str = include_str!("../../src/infrastructure/tool_policy/cedar/apps.cedar");

#[derive(Clone, Copy)]
enum Ask {
    Reach(&'static str),
    Call(&'static str, bool),
    Message(&'static str, &'static str, bool),
}

fn rows() -> Vec<Row<Ask>> {
    use Ask::{Call, Message, Reach};
    use Decision::{Allow, Deny};
    let table = [
        ("own-server", Reach("own"), Allow),
        ("own-server", Call("own", true), Allow),
        ("other-server-refused", Reach("other"), Deny),
        ("other-server-refused", Call("other", true), Deny),
        ("other-server-refused", Call("other", false), Deny),
        ("hidden-tool-refused", Call("own", false), Deny),
        (
            "unasked-with-full-access",
            Message("own", "full", false),
            Allow,
        ),
        (
            "unasked-when-always-allowed",
            Message("own", "ask", true),
            Allow,
        ),
        (
            "unasked-when-always-allowed",
            Message("own", "auto", true),
            Allow,
        ),
        ("asked-otherwise", Message("own", "ask", false), Deny),
        ("asked-otherwise", Message("own", "auto", false), Deny),
        ("asked-otherwise", Message("other", "full", true), Deny),
    ];
    table
        .into_iter()
        .enumerate()
        .map(|(at, (scenario, ask, expected))| Row::new(format!("{scenario} {at}"), ask, expected))
        .collect()
}

fn build(
    apps: &str,
) -> Result<CedarAppCallPolicyEvaluator, crate::application::ToolPolicyUnavailable> {
    let files: Vec<&str> = POLICY_FILES
        .iter()
        .map(|file| if *file == APPS { apps } else { file })
        .collect();
    Bundle::from_sources(SCHEMA, &files).map(CedarAppCallPolicyEvaluator::with_bundle)
}

fn decide(evaluator: &CedarAppCallPolicyEvaluator, row: &Row<Ask>) -> Decision {
    let decision = match row.request {
        Ask::Reach(server) => evaluator.evaluate("own", AppQuestion::Reach { server }),
        Ask::Call(server, visible_to_app) => evaluator.evaluate(
            "own",
            AppQuestion::CallTool {
                server,
                tool: "draw",
                visible_to_app,
            },
        ),
        Ask::Message(server, approval_mode, trusted_app) => evaluator.message_unreviewed(
            "own",
            UnreviewedMessage {
                server,
                approval_mode,
                trusted_app,
            },
        ),
    };
    match decision.unwrap() {
        ToolDecision::Allow { .. } => Decision::Allow,
        ToolDecision::Refuse { .. } => Decision::Deny,
    }
}

fn holds(scenario: &str) {
    let evaluator = build(APPS).unwrap();
    let rows: Vec<_> = rows()
        .into_iter()
        .filter(|row| row.name.starts_with(&format!("{scenario} ")))
        .collect();
    assert!(!rows.is_empty(), "{scenario} has no rows");
    for row in rows {
        assert_eq!(decide(&evaluator, &row), row.expected, "{}", row.name);
    }
}

#[test]
fn spec_mcpapp_001_own_server() {
    holds("own-server");
}

#[test]
fn spec_mcpapp_001_other_server_refused() {
    holds("other-server-refused");
}

#[test]
fn spec_mcpapp_001_hidden_tool_refused() {
    holds("hidden-tool-refused");
}

#[test]
fn spec_mcpapp_002_unasked_with_full_access() {
    holds("unasked-with-full-access");
}

#[test]
fn spec_mcpapp_002_unasked_when_always_allowed() {
    holds("unasked-when-always-allowed");
}

#[test]
fn spec_mcpapp_002_asked_otherwise() {
    holds("asked-otherwise");
}

#[test]
fn every_apps_mutant_but_the_guard_forbids_breaks_a_row() {
    assert_eq!(POLICY_FILES.iter().filter(|file| **file == APPS).count(), 1);
    let report = check(APPS, build, &rows(), decide);
    assert!(report.unnamed.is_empty(), "{:?}", report.unnamed);
    assert!(
        report.original_failures.is_empty(),
        "{:?}",
        report.original_failures
    );
    assert!(report.invalid().is_empty(), "{:?}", report.invalid());
    let survivors: Vec<_> = report
        .survivors()
        .iter()
        .map(|mutant| (mutant.policy.as_str(), mutant.change.clone()))
        .collect();
    assert_eq!(
        survivors,
        [
            ("app.own_server", Change::ConditionDropped(0)),
            ("app.other_server", Change::Dropped),
            ("app.other_server_tool", Change::Dropped),
        ]
    );
}
