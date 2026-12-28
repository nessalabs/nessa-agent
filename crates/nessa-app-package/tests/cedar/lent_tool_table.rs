use nessa_policy_table::{assert_scenario, check, Change, Decision, Row};
use nessa_session_view::view::CompanionLends;
use nessa_types::app_rights::AppRightAccess;

use super::{CedarLentToolPolicy, POLICIES, SCHEMA};
use crate::application::lending_policy::{LentToolDecision, LentToolFacts};

fn rows() -> Vec<Row<LentToolFacts<'static>>> {
    use AppRightAccess::{Change, Read};
    use CompanionLends::{Everything, Nothing, Reading};
    use Decision::{Allow, Deny};

    let row = |scenario, view_lends, access, decision| {
        let facts = LentToolFacts {
            name: "tap",
            access,
            view_lends,
        };
        Row::new(scenario, facts, decision)
    };
    vec![
        row("everything", Everything, Some(Read), Allow),
        row("everything", Everything, Some(Change), Allow),
        row("everything", Everything, None, Allow),
        row("reading", Reading, Some(Read), Allow),
        row("reading", Reading, Some(Change), Deny),
        row("reading", Reading, None, Deny),
        row("nothing", Nothing, Some(Read), Deny),
        row("nothing", Nothing, Some(Change), Deny),
        row("nothing", Nothing, None, Deny),
    ]
}

fn decide(bundle: &CedarLentToolPolicy, row: &Row<LentToolFacts<'static>>) -> Decision {
    match bundle.ask(&row.request) {
        Some(LentToolDecision::Allow) => Decision::Allow,
        Some(LentToolDecision::Deny) => Decision::Deny,
        None => panic!("{} could not be evaluated", row.name),
    }
}

#[test]
fn spec_lent_010_the_policy_lends_what_the_view_lends() {
    let bundle = CedarLentToolPolicy::from_sources(SCHEMA, POLICIES).unwrap();
    for scenario in ["everything", "reading", "nothing"] {
        assert_scenario(&bundle, &rows(), scenario, decide);
    }
}

#[test]
fn a_lent_tool_policy_without_an_id_is_refused() {
    let unnamed = "permit (principal, action, resource);";
    assert!(CedarLentToolPolicy::from_sources(SCHEMA, unnamed).is_err());
}

#[test]
fn every_lent_tool_policy_mutant_breaks_a_row() {
    check(
        POLICIES,
        |policies| CedarLentToolPolicy::from_sources(SCHEMA, policies),
        &rows(),
        decide,
    )
    .assert_every_policy_caught(&[(
        "lent_tool.reading",
        Change::OperandDropped(0, "resource has access".into()),
    )]);
}
