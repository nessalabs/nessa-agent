use std::collections::{HashMap, HashSet};
use std::str::FromStr;

use cedar_policy::{Context, Entities, Entity, EntityId, EntityTypeName, EntityUid, Request};
use nessa_policy_table::{check, Decision, Row};

use super::{CedarAppDesktopPolicy, POLICIES, SCHEMA};

const RUNS: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
const OTHER: &str = "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";
const ALL: &[&str] = &["notifications", "tray", "localCode"];
const ACTIONS: [(&str, &str); 3] = [
    ("notify", "notifications"),
    ("showTray", "tray"),
    ("runLocalCode", "localCode"),
];

#[derive(Clone, Copy)]
struct Ask {
    scenario: &'static str,
    action: &'static str,
    on_other_app: bool,
    asks: &'static [&'static str],
    granted: Option<(&'static str, &'static [&'static str])>,
}

fn rows() -> Vec<Row<Ask>> {
    let mut rows = Vec::new();
    let mut add = |ask: Ask, expected| {
        let name = format!("{} {}", ask.scenario, ask.action);
        rows.push(Row::new(name, ask, expected));
    };
    for (action, request) in ACTIONS {
        let granted = Ask {
            scenario: "granted-and-asked",
            action,
            on_other_app: false,
            asks: ALL,
            granted: Some((RUNS, ALL)),
        };
        add(granted, Decision::Allow);
        add(
            Ask {
                scenario: "only-on-itself",
                on_other_app: true,
                ..granted
            },
            Decision::Deny,
        );
        add(
            Ask {
                scenario: "ask-is-not-grant",
                granted: Some((RUNS, &[])),
                ..granted
            },
            Decision::Deny,
        );
        let others: &'static [&'static str] = match request {
            "notifications" => &["tray", "localCode"],
            "tray" => &["notifications", "localCode"],
            _ => &["notifications", "tray"],
        };
        add(
            Ask {
                scenario: "grant-is-not-ask",
                asks: others,
                ..granted
            },
            Decision::Deny,
        );
        add(
            Ask {
                scenario: "other-bytes",
                granted: Some((OTHER, ALL)),
                ..granted
            },
            Decision::Deny,
        );
        add(
            Ask {
                scenario: "no-grants-file",
                granted: None,
                ..granted
            },
            Decision::Deny,
        );
        add(
            Ask {
                scenario: "one-grant-one-action",
                granted: Some((RUNS, others)),
                ..granted
            },
            Decision::Deny,
        );
    }
    rows
}

fn app(id: &str) -> EntityUid {
    EntityUid::from_type_name_and_id(
        EntityTypeName::from_str("NessaApp::App").unwrap(),
        EntityId::new(id),
    )
}

fn names(set: &[&str]) -> cedar_policy::RestrictedExpression {
    cedar_policy::RestrictedExpression::new_set(
        set.iter()
            .map(|name| cedar_policy::RestrictedExpression::new_string((*name).into())),
    )
}

fn entity(id: &str, ask: &Ask) -> Entity {
    let (digest, granted) = ask.granted.unwrap_or(("", &[]));
    let attributes = HashMap::from([
        ("asks".to_owned(), names(ask.asks)),
        ("granted".to_owned(), names(granted)),
        (
            "grantedFor".to_owned(),
            cedar_policy::RestrictedExpression::new_string(digest.to_owned()),
        ),
    ]);
    Entity::new(app(id), attributes, HashSet::new()).unwrap()
}

fn decide(bundle: &CedarAppDesktopPolicy, row: &Row<Ask>) -> Decision {
    let ask = &row.request;
    let resource = if ask.on_other_app { "other" } else { "notes" };
    let entities = Entities::from_entities(
        [entity("notes", ask), entity("other", ask)],
        Some(&bundle.schema),
    )
    .unwrap();
    let action = EntityUid::from_type_name_and_id(
        EntityTypeName::from_str("NessaApp::Action").unwrap(),
        EntityId::new(ask.action),
    );
    let context = Context::from_pairs([(
        "digest".to_owned(),
        cedar_policy::RestrictedExpression::new_string(RUNS.to_owned()),
    )])
    .unwrap();
    let request = Request::new(
        app("notes"),
        action,
        app(resource),
        context,
        Some(&bundle.schema),
    )
    .unwrap();
    let response = bundle
        .authorizer
        .is_authorized(&request, &bundle.policies, &entities);
    assert!(
        response.diagnostics().errors().next().is_none(),
        "{}",
        row.name
    );
    match response.decision() {
        cedar_policy::Decision::Allow => Decision::Allow,
        cedar_policy::Decision::Deny => Decision::Deny,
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
