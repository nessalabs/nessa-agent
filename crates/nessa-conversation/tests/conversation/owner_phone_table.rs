use cedar_policy::{Context, Entities, EntityId, EntityTypeName, EntityUid, Request};
use nessa_policy_table::{check, Change, Decision, Row};
use nessa_protocol::product::generated::action_for_method;
use serde_json::{json, Value};
use std::str::FromStr;

use super::{CedarOwnerPhonePolicyEvaluator, POLICIES, SCHEMA};

#[derive(Clone)]
struct Ask {
    scenario: &'static str,
    action: &'static str,
    context: Value,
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

fn with(field: &str, value: Value) -> Value {
    let mut phone = linked();
    phone[field] = value;
    phone
}

fn ask(scenario: &'static str, action: &'static str, context: Value) -> Ask {
    Ask {
        scenario,
        action,
        context,
        phone: linked(),
        organization: "org",
    }
}

fn method(scenario: &'static str, method: &str, published: Option<&str>) -> Ask {
    let mut context = json!({ "method": method });
    if let Some(action) = published {
        context["publishedAction"] = action.into();
    }
    ask(scenario, "product.request", context)
}

fn published(scenario: &'static str, name: &str) -> Ask {
    method(scenario, name, action_for_method(name))
}

fn rows() -> Vec<Row<Ask>> {
    use Decision::{Allow, Deny};
    let context = || ask("current-linkage", "phone.context", json!({}));
    let mut rows = vec![(context(), Allow)];
    for (field, value) in [
        ("owner", json!("bo")),
        ("organization", json!("other")),
        ("membership", json!("m2")),
        ("audience", json!("gw2")),
        ("credential", json!("stolen")),
        ("purposeAudience", json!("gw2")),
        ("receiverId", json!("r2")),
        ("receiverOwner", json!("bo")),
        ("receiverOrganization", json!("other")),
        ("receiverCredential", json!("stolen")),
    ] {
        rows.push((
            Ask {
                scenario: "broken-linkage",
                phone: with(field, value),
                ..context()
            },
            Deny,
        ));
    }
    rows.push((
        Ask {
            scenario: "broken-linkage",
            ..method(
                "broken-linkage",
                "conversation.send",
                Some("conversation.write"),
            )
        }
        .with_phone(with("receiverOwner", json!("bo"))),
        Deny,
    ));
    let mut elsewhere = linked();
    elsewhere["audience"] = json!("gw2");
    elsewhere["purposeAudience"] = json!("gw2");
    rows.push((
        Ask {
            scenario: "broken-linkage",
            phone: elsewhere,
            ..context()
        },
        Deny,
    ));
    rows.push((
        Ask {
            scenario: "inactive-receiver",
            phone: with("receiverActive", json!(false)),
            ..context()
        },
        Deny,
    ));
    rows.push((
        Ask {
            scenario: "foreign-organization",
            organization: "elsewhere",
            ..context()
        },
        Deny,
    ));
    rows.push((
        Ask {
            scenario: "foreign-organization",
            organization: "elsewhere",
            ..method(
                "foreign-organization",
                "conversation.send",
                Some("conversation.write"),
            )
        },
        Deny,
    ));
    for name in [
        "conversation.send",
        "conversation.create",
        "attachment.write",
        "conversation.answer",
    ] {
        rows.push((
            method("chat-methods", name, Some("conversation.write")),
            Allow,
        ));
    }
    rows.push((
        method("chat-methods", "channel.list", Some("conversation.write")),
        Allow,
    ));
    for name in ["conversation.recordsPage", "artifact.read"] {
        rows.push((
            method("read-methods", name, Some("conversation.read")),
            Allow,
        ));
    }
    rows.push((
        method(
            "read-methods",
            "conversation.send",
            Some("conversation.read"),
        ),
        Deny,
    ));
    rows.push((published("session-and-agents", "auth.session"), Allow));
    rows.push((
        method("session-and-agents", "auth.session", Some("server.read")),
        Deny,
    ));
    for name in ["agents.list", "server.health"] {
        rows.push((
            method("session-and-agents", name, Some("server.read")),
            Allow,
        ));
    }
    rows.push((
        method(
            "session-and-agents",
            "agents.list",
            Some("conversation.write"),
        ),
        Deny,
    ));
    for name in ["channel.create", "apps.install", "credentials.issue"] {
        rows.push((published("administration-refused", name), Deny));
    }
    for (name, published) in [
        ("conversation.recordsPage", "conversation.write"),
        ("conversation.send", "server.read"),
    ] {
        rows.push((
            method("administration-refused", name, Some(published)),
            Deny,
        ));
    }
    rows.push((
        method("administration-refused", "conversation.send", None),
        Deny,
    ));
    rows.push((
        method(
            "administration-refused",
            "auth.session",
            Some("conversation.write"),
        ),
        Deny,
    ));
    let create = |context| ask("starts-in-ask", "conversation.create", context);
    rows.push((
        create(json!({"requestedMode": "ask", "defaultMode": "auto"})),
        Allow,
    ));
    rows.push((create(json!({"defaultMode": "ask"})), Allow));
    rows.push((
        create(json!({"requestedMode": "auto", "defaultMode": "ask"})),
        Deny,
    ));
    rows.push((create(json!({"defaultMode": "auto"})), Deny));
    let input = |files: i64| {
        ask(
            "no-linked-files",
            "conversation.input",
            json!({ "linkedFiles": files }),
        )
    };
    rows.push((input(0), Allow));
    rows.push((input(1), Deny));
    rows.push((
        ask("never-remembers", "conversation.remember", json!({})),
        Deny,
    ));
    rows.into_iter()
        .enumerate()
        .map(|(at, (ask, expected))| Row::new(format!("{} {at}", ask.scenario), ask, expected))
        .collect()
}

impl Ask {
    fn with_phone(self, phone: Value) -> Self {
        Self { phone, ..self }
    }
}

fn uid(kind: &str, id: &str) -> EntityUid {
    EntityUid::from_type_name_and_id(EntityTypeName::from_str(kind).unwrap(), EntityId::new(id))
}

fn decide(bundle: &CedarOwnerPhonePolicyEvaluator, row: &Row<Ask>) -> Decision {
    let ask = &row.request;
    let entities = Entities::from_json_value(
        json!([
            {"uid": {"type": "NessaPhone::Phone", "id": "phone"}, "attrs": ask.phone, "parents": []},
            {"uid": {"type": "NessaPhone::Scope", "id": "gw"},
             "attrs": {"gatewayId": "gw", "organization": ask.organization}, "parents": []}
        ]),
        Some(&bundle.schema),
    )
    .unwrap();
    let action = uid("NessaPhone::Action", ask.action);
    let context =
        Context::from_json_value(ask.context.clone(), Some((&bundle.schema, &action))).unwrap();
    let request = Request::new(
        uid("NessaPhone::Phone", "phone"),
        action,
        uid("NessaPhone::Scope", "gw"),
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
