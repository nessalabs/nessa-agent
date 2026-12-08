use nessa_policy_table::{check, Change, Decision, Row};
use nessa_protocol::product::generated::action_for_method;
use serde_json::{json, Value};

use super::{CedarOwnerPhonePolicyEvaluator, POLICIES, SCHEMA};
use crate::application::{OwnerPhoneDecision, OwnerPhoneOperation};

#[derive(Clone)]
struct Ask {
    scenario: &'static str,
    operation: OwnerPhoneOperation<'static>,
    phone: Value,
    organization: &'static str,
}

fn linked() -> Value {
    json!({
        "owner": "ana", "organization": "org", "membership": "m1", "audience": "gw",
        "credential": "phone", "purposeOwner": "ana", "purposeOrganization": "org",
        "purposeMembership": "m1", "purposeAudience": "gw", "purposeCredential": "phone",
        "purposeReceiver": "r1", "pairedEpoch": "1", "receiverId": "r1",
        "receiverOwner": "ana", "receiverOrganization": "org", "receiverCredential": "phone",
        "receiverActive": true, "receiverEpoch": "1"
    })
}

fn with(changes: &[(&str, Value)]) -> Value {
    let mut phone = linked();
    for (field, value) in changes {
        phone[*field] = value.clone();
    }
    phone
}

fn ask(scenario: &'static str, operation: OwnerPhoneOperation<'static>) -> Ask {
    Ask {
        scenario,
        operation,
        phone: linked(),
        organization: "org",
    }
}

fn method(
    scenario: &'static str,
    method: &'static str,
    published_action: Option<&'static str>,
) -> Ask {
    ask(
        scenario,
        OwnerPhoneOperation::ProductMethod {
            method,
            published_action,
        },
    )
}

fn published(scenario: &'static str, name: &'static str) -> Ask {
    method(scenario, name, action_for_method(name))
}

fn rows() -> Vec<Row<Ask>> {
    use Decision::{Allow, Deny};
    let context = || ask("current-linkage", OwnerPhoneOperation::Linkage);
    let send = || published("current-linkage", "conversation.send");
    let mut rows = vec![(context(), Allow), (send(), Allow)];
    let broken: [&[(&str, Value)]; 12] = [
        &[("owner", json!("bo"))],
        &[("organization", json!("other"))],
        &[("membership", json!("m2"))],
        &[("audience", json!("gw2"))],
        &[("credential", json!("stolen"))],
        &[("purposeAudience", json!("gw2"))],
        &[
            ("audience", json!("gw2")),
            ("purposeAudience", json!("gw2")),
        ],
        &[("receiverId", json!("r2"))],
        &[("receiverOwner", json!("bo"))],
        &[("receiverOrganization", json!("other"))],
        &[("receiverCredential", json!("stolen"))],
        &[
            ("purposeOwner", json!("bo")),
            ("receiverOwner", json!("bo")),
        ],
    ];
    for changes in broken {
        for each in [context(), send()] {
            rows.push((
                Ask {
                    scenario: "broken-linkage",
                    phone: with(changes),
                    ..each
                },
                Deny,
            ));
        }
    }
    rows.push((
        Ask {
            scenario: "inactive-receiver",
            phone: with(&[("receiverActive", json!(false))]),
            ..context()
        },
        Deny,
    ));
    for each in [context(), send()] {
        rows.push((
            Ask {
                scenario: "foreign-organization",
                organization: "elsewhere",
                ..each
            },
            Deny,
        ));
    }
    for name in [
        "conversation.send",
        "conversation.create",
        "attachment.write",
        "conversation.answer",
        "conversation.subscribe",
        "channel.list",
    ] {
        rows.push((published("chat-methods", name), Allow));
    }
    for name in ["conversation.recordsPage", "artifact.read"] {
        rows.push((published("read-methods", name), Allow));
    }
    for name in ["auth.session", "agents.list", "server.health"] {
        rows.push((published("session-and-agents", name), Allow));
    }
    for name in ["channel.create", "apps.install", "apps.installed"] {
        rows.push((published("administration-refused", name), Deny));
    }
    for (name, published_action) in [
        ("conversation.recordsPage", Some("conversation.write")),
        ("conversation.send", Some("conversation.read")),
        ("conversation.send", Some("server.read")),
        ("conversation.send", None),
        ("agents.list", Some("conversation.write")),
        ("auth.session", Some("server.read")),
    ] {
        rows.push((
            method("administration-refused", name, published_action),
            Deny,
        ));
    }
    let create = |requested_mode, default_mode| {
        ask(
            "starts-in-ask",
            OwnerPhoneOperation::Creation {
                requested_mode,
                default_mode,
            },
        )
    };
    rows.push((create(Some("ask"), "auto"), Allow));
    rows.push((create(None, "ask"), Allow));
    rows.push((create(Some("auto"), "ask"), Deny));
    rows.push((create(None, "auto"), Deny));
    let input = |linked_files| {
        ask(
            "no-linked-files",
            OwnerPhoneOperation::SubmissionInput { linked_files },
        )
    };
    rows.push((input(0), Allow));
    rows.push((input(1), Deny));
    rows.push((ask("never-remembers", OwnerPhoneOperation::Remember), Deny));
    rows.into_iter()
        .enumerate()
        .map(|(at, (ask, expected))| Row::new(format!("{} {at}", ask.scenario), ask, expected))
        .collect()
}

fn decide(bundle: &CedarOwnerPhonePolicyEvaluator, row: &Row<Ask>) -> Decision {
    let ask = &row.request;
    let credential = ask.phone["credential"].as_str().unwrap();
    match bundle.decide(
        credential,
        ask.phone.clone(),
        "gw",
        ask.organization,
        ask.operation,
    ) {
        Ok(OwnerPhoneDecision::Allow { .. }) => Decision::Allow,
        Ok(OwnerPhoneDecision::Deny { .. }) => Decision::Deny,
        Err(error) => panic!("{} could not be evaluated: {error:?}", row.name),
    }
}

fn holds(scenario: &str) {
    let bundle = CedarOwnerPhonePolicyEvaluator::from_sources(SCHEMA, POLICIES).unwrap();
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
fn spec_ophone_001_current_linkage() {
    holds("current-linkage");
}

#[test]
fn spec_ophone_001_broken_linkage() {
    holds("broken-linkage");
}

#[test]
fn spec_ophone_001_inactive_receiver() {
    holds("inactive-receiver");
}

#[test]
fn spec_ophone_001_foreign_organization() {
    holds("foreign-organization");
}

#[test]
fn spec_ophone_002_chat_methods() {
    holds("chat-methods");
}

#[test]
fn spec_ophone_002_read_methods() {
    holds("read-methods");
}

#[test]
fn spec_ophone_002_session_and_agents() {
    holds("session-and-agents");
}

#[test]
fn spec_ophone_002_administration_refused() {
    holds("administration-refused");
}

#[test]
fn spec_ophone_003_starts_in_ask() {
    holds("starts-in-ask");
}

#[test]
fn spec_ophone_003_no_linked_files() {
    holds("no-linked-files");
}

#[test]
fn spec_ophone_003_never_remembers() {
    holds("never-remembers");
}

#[test]
fn every_owner_phone_mutant_but_the_standing_remember_forbid_breaks_a_row() {
    let report = check(
        POLICIES,
        |policies| CedarOwnerPhonePolicyEvaluator::from_sources(SCHEMA, policies),
        &rows(),
        decide,
    );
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
    assert_eq!(survivors, [("owner-phone.remember", Change::Dropped)]);
}
