use std::collections::BTreeSet;

use nessa_policy_table::{check, Decision, Row};

use super::{CedarAppDesktopPolicy, POLICIES, SCHEMA};
use crate::application::desktop_policy::{DesktopAction, DesktopDecision, DesktopFacts};
use crate::{DesktopGrants, DesktopRequest};

const RUNS: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
const OTHER: &str = "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";
const ACTIONS: [(DesktopAction, DesktopRequest); 3] = [
    (DesktopAction::Notify, DesktopRequest::Notifications),
    (DesktopAction::ShowTray, DesktopRequest::Tray),
    (DesktopAction::RunLocalCode, DesktopRequest::LocalCode),
];

#[derive(Clone)]
struct Ask {
    scenario: &'static str,
    action: DesktopAction,
    on_other_app: bool,
    asks: BTreeSet<DesktopRequest>,
    grants: Option<DesktopGrants>,
}

fn all() -> BTreeSet<DesktopRequest> {
    DesktopRequest::ALL.into()
}

fn rows() -> Vec<Row<Ask>> {
    let mut rows = Vec::new();
    for (action, request) in ACTIONS {
        let others: BTreeSet<DesktopRequest> = all()
            .into_iter()
            .filter(|other| *other != request)
            .collect();
        let granted = Ask {
            scenario: "granted-and-asked",
            action,
            on_other_app: false,
            asks: all(),
            grants: Some(DesktopGrants::new(RUNS, all())),
        };
        let variants = [
            (granted.clone(), Decision::Allow),
            (
                Ask {
                    scenario: "only-on-itself",
                    on_other_app: true,
                    ..granted.clone()
                },
                Decision::Deny,
            ),
            (
                Ask {
                    scenario: "ask-is-not-grant",
                    grants: Some(DesktopGrants::new(RUNS, BTreeSet::new())),
                    ..granted.clone()
                },
                Decision::Deny,
            ),
            (
                Ask {
                    scenario: "grant-is-not-ask",
                    asks: others.clone(),
                    ..granted.clone()
                },
                Decision::Deny,
            ),
            (
                Ask {
                    scenario: "other-bytes",
                    grants: Some(DesktopGrants::new(OTHER, all())),
                    ..granted.clone()
                },
                Decision::Deny,
            ),
            (
                Ask {
                    scenario: "no-grants-file",
                    grants: None,
                    ..granted.clone()
                },
                Decision::Deny,
            ),
            (
                Ask {
                    scenario: "one-grant-one-action",
                    grants: Some(DesktopGrants::new(RUNS, others)),
                    ..granted
                },
                Decision::Deny,
            ),
        ];
        for (ask, expected) in variants {
            let name = format!("{} {}", ask.scenario, action.as_str());
            rows.push(Row::new(name, ask, expected));
        }
    }
    rows
}

fn decide(bundle: &CedarAppDesktopPolicy, row: &Row<Ask>) -> Decision {
    let ask = &row.request;
    let facts = |app| DesktopFacts {
        app,
        digest: RUNS,
        asks: &ask.asks,
        grants: ask.grants.as_ref(),
    };
    let answer = if ask.on_other_app {
        let (app, entity) = CedarAppDesktopPolicy::app(&facts("notes")).unwrap();
        let (other, other_entity) = CedarAppDesktopPolicy::app(&facts("other")).unwrap();
        bundle.authorize(
            &facts("notes"),
            ask.action,
            app,
            other,
            [entity, other_entity],
        )
    } else {
        bundle.ask(&facts("notes"), ask.action)
    };
    match answer {
        Some(DesktopDecision::Allow) => Decision::Allow,
        Some(DesktopDecision::Deny) => Decision::Deny,
        None => panic!("{} could not be evaluated", row.name),
    }
}

fn holds(scenario: &str) {
    let bundle = CedarAppDesktopPolicy::from_sources(SCHEMA, POLICIES).unwrap();
    let rows: Vec<_> = rows()
        .into_iter()
        .filter(|row| row.request.scenario == scenario)
        .collect();
    assert!(!rows.is_empty(), "{scenario} has no rows");
    for row in rows {
        assert_eq!(decide(&bundle, &row), row.expected, "{}", row.name);
    }
}

#[test]
fn spec_appgrant_001_granted_and_asked() {
    holds("granted-and-asked");
}

#[test]
fn spec_appgrant_001_only_on_itself() {
    holds("only-on-itself");
}

#[test]
fn spec_appgrant_002_ask_is_not_grant() {
    holds("ask-is-not-grant");
}

#[test]
fn spec_appgrant_002_grant_is_not_ask() {
    holds("grant-is-not-ask");
}

#[test]
fn spec_appgrant_002_other_bytes() {
    holds("other-bytes");
}

#[test]
fn spec_appgrant_002_no_grants_file() {
    holds("no-grants-file");
}

#[test]
fn spec_appgrant_002_one_grant_one_action() {
    holds("one-grant-one-action");
}

#[test]
fn every_app_desktop_policy_mutant_breaks_a_row() {
    check(
        POLICIES,
        |policies| CedarAppDesktopPolicy::from_sources(SCHEMA, policies),
        &rows(),
        decide,
    )
    .assert_every_policy_caught(&[]);
}
