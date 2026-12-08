use nessa_policy_table::{check, Change, Row};

use super::super::bundle::{Bundle, POLICY_FILES, SCHEMA};
use super::CedarAppCallPolicyEvaluator;
use crate::application::{
    admit_app_question, message_skips_review, AppQuestion, UnreviewedMessage,
};
use crate::mcp_servers::domain::AppRefusal;

const APPS: &str = include_str!("../../src/infrastructure/tool_policy/cedar/apps.cedar");

#[derive(Clone, Copy)]
enum Ask {
    Reach(&'static str),
    Call(&'static str, bool),
    Message(&'static str, &'static str, bool),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Answer {
    Admitted,
    Refused(AppRefusal),
    Unreviewed,
    Reviewed,
}

fn rows() -> Vec<Row<Ask, Answer>> {
    use Answer::{Admitted, Refused, Reviewed, Unreviewed};
    use AppRefusal::{ServerMismatch, ToolNotForApp};
    use Ask::{Call, Message, Reach};
    let table = [
        ("own-server", Reach("own"), Admitted),
        ("own-server", Call("own", true), Admitted),
        (
            "other-server-refused",
            Reach("other"),
            Refused(ServerMismatch),
        ),
        (
            "other-server-refused",
            Call("other", true),
            Refused(ServerMismatch),
        ),
        (
            "other-server-refused",
            Call("other", false),
            Refused(ServerMismatch),
        ),
        (
            "hidden-tool-refused",
            Call("own", false),
            Refused(ToolNotForApp),
        ),
        (
            "unasked-with-full-access",
            Message("own", "full", false),
            Unreviewed,
        ),
        (
            "unasked-when-always-allowed",
            Message("own", "ask", true),
            Unreviewed,
        ),
        (
            "unasked-when-always-allowed",
            Message("own", "auto", true),
            Unreviewed,
        ),
        ("asked-otherwise", Message("own", "ask", false), Reviewed),
        ("asked-otherwise", Message("own", "auto", false), Reviewed),
        ("asked-otherwise", Message("other", "full", false), Reviewed),
        ("asked-otherwise", Message("other", "ask", true), Reviewed),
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

fn decide(evaluator: &CedarAppCallPolicyEvaluator, row: &Row<Ask, Answer>) -> Answer {
    let question = match row.request {
        Ask::Reach(server) => AppQuestion::Reach { server },
        Ask::Call(server, visible_to_app) => AppQuestion::CallTool {
            server,
            tool: "draw",
            visible_to_app,
        },
        Ask::Message(server, approval_mode, trusted_app) => {
            let message = UnreviewedMessage {
                server,
                approval_mode,
                trusted_app,
            };
            return if message_skips_review(evaluator, "own", message) {
                Answer::Unreviewed
            } else {
                Answer::Reviewed
            };
        }
    };
    match admit_app_question(evaluator, "own", question) {
        Ok(_) => Answer::Admitted,
        Err(refusal) => Answer::Refused(refusal),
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
fn every_apps_mutant_but_those_a_forbid_masks_breaks_a_row() {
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
            (
                "app.visible_tool",
                Change::OperandDropped(0, "resource.server == principal.server".to_owned())
            ),
        ]
    );
}
