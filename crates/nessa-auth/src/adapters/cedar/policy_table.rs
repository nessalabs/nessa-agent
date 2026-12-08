use super::*;
use nessa_policy_table::{Change, Decision as Table, Row};
use serde_json::{json, Value};

const ORG: &str = "org-1";
const GATEWAY: &str = "gateway-1";
const MEMBERSHIP: &str = "membership-1";

#[derive(Clone, Debug)]
struct Actor {
    organization: &'static str,
    role: &'static str,
    active: bool,
    grants: Vec<(&'static str, &'static str, &'static str)>,
    issuance: &'static str,
}

#[derive(Clone, Debug, Default)]
struct Target {
    organization: &'static str,
    owner: Option<&'static str>,
    panel: Option<&'static str>,
    method: Option<&'static str>,
    capabilities: Option<Vec<&'static str>>,
    asks: Option<Vec<&'static str>>,
    conversations: Option<i64>,
    running: Option<i64>,
    starts_run: Option<bool>,
}

#[derive(Clone, Debug)]
enum Ask {
    Actor(Actor, &'static str, Target),
    Hold(&'static str, &'static str, &'static str),
    Issue(&'static str, &'static str, &'static str),
}

fn actor(role: &'static str, grants: &[&'static str]) -> Actor {
    Actor {
        organization: ORG,
        role,
        active: true,
        grants: grants
            .iter()
            .map(|action| (*action, GATEWAY, ORG))
            .collect(),
        issuance: "admin_issue",
    }
}

fn gateway() -> Target {
    Target {
        organization: ORG,
        ..Target::default()
    }
}

fn app_actor() -> Actor {
    Actor {
        issuance: "app_issue",
        ..actor("member", &["app.identity"])
    }
}

fn app_target(method: &'static str, capabilities: &[&'static str]) -> Target {
    Target {
        method: Some(method),
        capabilities: Some(capabilities.to_vec()),
        asks: Some(vec![]),
        ..gateway()
    }
}

fn app_use(method: &'static str, conversations: i64, running: i64, starts_run: bool) -> Target {
    Target {
        method: Some(method),
        conversations: Some(conversations),
        running: Some(running),
        starts_run: Some(starts_run),
        ..gateway()
    }
}

fn target_json(target: &Target) -> Value {
    let mut attributes = json!({ "organizationId": target.organization, "id": GATEWAY });
    let set = |values: &[&str]| json!(values);
    let fields = attributes.as_object_mut().unwrap();
    if let Some(owner) = target.owner {
        fields.insert("ownerMembershipId".into(), json!(owner));
    }
    if let Some(panel) = target.panel {
        fields.insert("panelMembershipId".into(), json!(panel));
    }
    if let Some(method) = target.method {
        fields.insert("appMethod".into(), json!(method));
    }
    if let Some(capabilities) = &target.capabilities {
        fields.insert("appCapabilities".into(), set(capabilities));
    }
    if let Some(asks) = &target.asks {
        fields.insert("appAsks".into(), set(asks));
    }
    if let Some(conversations) = target.conversations {
        fields.insert("appConversations".into(), json!(conversations));
    }
    if let Some(running) = target.running {
        fields.insert("appRunning".into(), json!(running));
    }
    if let Some(starts_run) = target.starts_run {
        fields.insert("appStartsRun".into(), json!(starts_run));
    }
    json!({ "uid": { "type": "Nessa::Resource", "id": GATEWAY }, "attrs": attributes, "parents": [] })
}

fn decide(evaluator: &CedarPolicyEvaluator, row: &Row<Ask>) -> Table {
    let (principal, action, target, context) = match &row.request {
        Ask::Actor(actor, action, target) => {
            let grants: Vec<Value> = actor
                .grants
                .iter()
                .map(|(action, id, organization)| {
                    json!({ "action": action, "resourceId": id, "organizationId": organization })
                })
                .collect();
            let principal = json!({
                "uid": { "type": "Nessa::Actor", "id": "principal-1" },
                "attrs": {
                    "organizationId": actor.organization,
                    "role": actor.role,
                    "active": actor.active,
                    "grants": grants,
                    "issuance": actor.issuance,
                    "membershipId": MEMBERSHIP,
                },
                "parents": [],
            });
            (principal, *action, target.clone(), json!({}))
        }
        Ask::Hold(kind, action, path) => (
            json!({ "uid": { "type": "Nessa::Holder", "id": kind }, "attrs": { "kind": kind }, "parents": [] }),
            "credential.hold",
            gateway(),
            json!({ "action": action, "path": path }),
        ),
        Ask::Issue(kind, role, path) => (
            json!({ "uid": { "type": "Nessa::Recipient", "id": format!("{kind}:{role}") }, "attrs": { "kind": kind, "role": role }, "parents": [] }),
            "credential.issue",
            gateway(),
            json!({ "path": path }),
        ),
    };
    let uid = |value: &Value| {
        cedar_uid(
            value["uid"]["type"].as_str().unwrap(),
            value["uid"]["id"].as_str().unwrap(),
        )
        .unwrap()
    };
    let resource = target_json(&target);
    let entities = Entities::from_json_value(
        json!([principal.clone(), resource.clone()]),
        Some(&evaluator.schema),
    )
    .unwrap_or_else(|error| panic!("{}: entities do not match the schema: {error}", row.name));
    let action = cedar_uid("Nessa::Action", action).unwrap();
    let context = Context::from_json_value(context, Some((&evaluator.schema, &action))).unwrap();
    let request = Request::new(
        uid(&principal),
        action,
        uid(&resource),
        context,
        Some(&evaluator.schema),
    )
    .unwrap_or_else(|error| panic!("{}: request does not match the schema: {error}", row.name));
    match evaluator.decide(&request, &entities, &row.name) {
        Decision::Allow => Table::Allow,
        Decision::Deny => Table::Deny,
    }
}

fn allow(name: &str, ask: Ask) -> Row<Ask> {
    Row::new(name, ask, Table::Allow)
}

fn deny(name: &str, ask: Ask) -> Row<Ask> {
    Row::new(name, ask, Table::Deny)
}

const GRANTED: [(&str, &[&str], &str); 8] = [
    ("server.read", &["member", "admin"], "server.read"),
    (
        "conversation.read",
        &["member", "admin"],
        "conversation.read",
    ),
    (
        "conversation.write",
        &["member", "admin"],
        "conversation.write",
    ),
    ("environment.serve", &["member"], "environment.serve"),
    ("credential.manage", &["admin"], "credential.manage"),
    ("group.manage", &["admin"], "credential.manage"),
    ("person.manage", &["admin"], "credential.manage"),
    ("usage.read", &["admin"], "credential.manage"),
];

fn granted_rows(rows: &mut Vec<Row<Ask>>) {
    let budget = ("budget.manage", &["admin"][..], "credential.manage");
    for (action, roles, grant) in GRANTED.iter().copied().chain([budget]) {
        for role in ["member", "admin"] {
            let ask = Ask::Actor(actor(role, &[grant]), action, gateway());
            rows.push(if roles.contains(&role) {
                allow("granted-role-allowed", ask)
            } else {
                deny("other-role-refused", ask)
            });
        }
        let role = roles[0];
        let inactive = Actor {
            active: false,
            ..actor(role, &[grant])
        };
        rows.push(deny(
            "inactive-refused",
            Ask::Actor(inactive, action, gateway()),
        ));
        let others: Vec<&'static str> = [
            "server.read",
            "conversation.read",
            "conversation.write",
            "environment.serve",
            "credential.manage",
            "app.identity",
        ]
        .into_iter()
        .filter(|other| *other != grant)
        .collect();
        rows.push(deny(
            "ungranted-refused",
            Ask::Actor(actor(role, &others), action, gateway()),
        ));
        let elsewhere = Actor {
            grants: vec![(grant, "gateway-2", ORG)],
            ..actor(role, &[])
        };
        rows.push(deny(
            "ungranted-refused",
            Ask::Actor(elsewhere, action, gateway()),
        ));
        let other_organization = Actor {
            organization: "org-2",
            grants: vec![(grant, GATEWAY, ORG)],
            ..actor(role, &[])
        };
        rows.push(deny(
            "other-organization-refused",
            Ask::Actor(other_organization, action, gateway()),
        ));
        let grant_names_other = Actor {
            grants: vec![(grant, GATEWAY, "org-2")],
            ..actor(role, &[])
        };
        rows.push(deny(
            "ungranted-refused",
            Ask::Actor(grant_names_other, action, gateway()),
        ));
    }
    for action in ["server.read", "conversation.read", "conversation.write"] {
        rows.push(deny(
            "unknown-role-refused",
            Ask::Actor(actor("viewer", &[action]), action, gateway()),
        ));
    }
    let foreign = Actor {
        organization: "org-2",
        grants: vec![("server.read", GATEWAY, ORG)],
        ..actor("member", &[])
    };
    rows.push(deny(
        "other-organization-refused",
        Ask::Actor(foreign, "server.read", gateway()),
    ));
}

fn app_issue_rows(rows: &mut Vec<Row<Ask>>) {
    let admin = || actor("admin", &["credential.manage"]);
    let with = |owner: Option<&'static str>, panel: Option<&'static str>| Target {
        owner,
        panel,
        ..gateway()
    };
    rows.push(allow(
        "app-owner-issues",
        Ask::Actor(admin(), "appCredential.issue", with(Some(MEMBERSHIP), None)),
    ));
    rows.push(allow(
        "app-owner-issues",
        Ask::Actor(
            admin(),
            "appCredential.issue",
            with(Some("membership-2"), Some(MEMBERSHIP)),
        ),
    ));
    rows.push(deny(
        "other-admin-refused-app",
        Ask::Actor(
            admin(),
            "appCredential.issue",
            with(Some("membership-2"), None),
        ),
    ));
    rows.push(deny(
        "other-admin-refused-app",
        Ask::Actor(
            admin(),
            "appCredential.issue",
            with(Some("membership-2"), Some("membership-3")),
        ),
    ));
    rows.push(deny(
        "other-admin-refused-app",
        Ask::Actor(admin(), "appCredential.issue", with(None, None)),
    ));
    rows.push(deny(
        "other-admin-refused-app",
        Ask::Actor(admin(), "appCredential.issue", with(None, Some(MEMBERSHIP))),
    ));
    rows.push(deny(
        "other-role-refused",
        Ask::Actor(
            actor("member", &["credential.manage"]),
            "appCredential.issue",
            with(Some(MEMBERSHIP), None),
        ),
    ));
}

const PERSON_KINDS: [&str; 3] = ["human", "agent", "integration"];
const PERSON_HOLDS: [&str; 4] = [
    "server.read",
    "credential.manage",
    "conversation.read",
    "conversation.write",
];
const ADMIN_PATHS: [&str; 5] = ["bootstrap", "provision", "recovery", "window", "external"];

fn hold_rows(rows: &mut Vec<Row<Ask>>) {
    for kind in PERSON_KINDS {
        rows.push(allow(
            "person-holds",
            Ask::Hold(kind, "server.read", "bootstrap"),
        ));
        rows.push(deny(
            "person-holds",
            Ask::Hold(kind, "environment.serve", "bootstrap"),
        ));
    }
    for action in PERSON_HOLDS {
        rows.push(allow(
            "person-holds",
            Ask::Hold("human", action, "bootstrap"),
        ));
        if action != "conversation.read" {
            rows.push(deny(
                "person-holds",
                Ask::Hold("gateway", action, "bootstrap"),
            ));
        }
    }
    rows.push(deny(
        "administration-not-product",
        Ask::Hold("human", "credential.manage", "product"),
    ));
    rows.push(allow(
        "administration-not-product",
        Ask::Hold("human", "server.read", "product"),
    ));
    rows.push(allow(
        "app-author-stored",
        Ask::Hold("integration", "app.author", "stored"),
    ));
    rows.push(deny(
        "app-author-stored",
        Ask::Hold("human", "app.author", "stored"),
    ));
    rows.push(deny(
        "app-author-stored",
        Ask::Hold("integration", "app.author", "product"),
    ));
    rows.push(deny(
        "app-author-stored",
        Ask::Hold("integration", "app.identity", "stored"),
    ));
    rows.push(allow(
        "app-identity-only",
        Ask::Hold("integration", "app.identity", "app"),
    ));
    rows.push(deny(
        "app-identity-only",
        Ask::Hold("human", "app.identity", "app"),
    ));
    rows.push(deny(
        "app-identity-only",
        Ask::Hold("integration", "server.read", "app"),
    ));
    rows.push(deny(
        "app-identity-only",
        Ask::Hold("integration", "app.author", "app"),
    ));
    for action in ["conversation.read", "environment.serve"] {
        rows.push(allow("peer-holds", Ask::Hold("gateway", action, "product")));
        rows.push(deny("peer-holds", Ask::Hold("human", action, "webhook")));
    }
    rows.push(deny(
        "peer-holds",
        Ask::Hold("gateway", "server.read", "product"),
    ));
    rows.push(deny(
        "peer-holds",
        Ask::Hold("human", "environment.serve", "product"),
    ));
    rows.push(allow(
        "webhook-reads-only",
        Ask::Hold("integration", "conversation.read", "webhook"),
    ));
    rows.push(deny(
        "webhook-reads-only",
        Ask::Hold("integration", "server.read", "webhook"),
    ));
    rows.push(deny(
        "webhook-reads-only",
        Ask::Hold("human", "conversation.read", "webhook"),
    ));
    rows.push(deny(
        "webhook-reads-only",
        Ask::Hold("gateway", "conversation.read", "webhook"),
    ));
    rows.push(allow(
        "webhook-reads-only",
        Ask::Hold("integration", "server.read", "product"),
    ));
}

fn issue_rows(rows: &mut Vec<Row<Ask>>) {
    for kind in PERSON_KINDS {
        rows.push(allow(
            "member-issued",
            Ask::Issue(kind, "member", "product"),
        ));
        rows.push(allow(
            "admin-issued-on-its-paths",
            Ask::Issue(kind, "admin", "bootstrap"),
        ));
    }
    rows.push(deny(
        "member-issued",
        Ask::Issue("gateway", "member", "product"),
    ));
    rows.push(deny(
        "unknown-role-refused",
        Ask::Issue("human", "viewer", "bootstrap"),
    ));
    for path in ADMIN_PATHS {
        rows.push(allow(
            "admin-issued-on-its-paths",
            Ask::Issue("human", "admin", path),
        ));
    }
    rows.push(deny(
        "admin-issued-on-its-paths",
        Ask::Issue("human", "admin", "product"),
    ));
    rows.push(deny(
        "admin-issued-on-its-paths",
        Ask::Issue("gateway", "admin", "bootstrap"),
    ));
    rows.push(deny(
        "webhook-integration-only",
        Ask::Issue("human", "member", "webhook"),
    ));
    rows.push(allow(
        "webhook-integration-only",
        Ask::Issue("integration", "member", "webhook"),
    ));
}

const PRODUCT_ORIGINS: [&str; 7] = [
    "bootstrap",
    "admin_issue",
    "device_pairing",
    "surface_provision",
    "owner_recovery",
    "window_issue",
    "external_sign_in",
];

fn session_rows(rows: &mut Vec<Row<Ask>>) {
    for issuance in PRODUCT_ORIGINS {
        let entering = Actor {
            issuance,
            ..actor("member", &[])
        };
        rows.push(allow(
            "product-session-enters",
            Ask::Actor(entering, "session.enter", gateway()),
        ));
    }
    for issuance in ["app_issue", "webhook_issue"] {
        let entering = Actor {
            issuance,
            ..actor("member", &[])
        };
        rows.push(deny(
            "product-session-enters",
            Ask::Actor(entering, "session.enter", gateway()),
        ));
    }
    let inactive = Actor {
        active: false,
        ..actor("admin", &[])
    };
    rows.push(deny(
        "inactive-refused",
        Ask::Actor(inactive, "session.enter", gateway()),
    ));
    rows.push(allow(
        "app-session-enters",
        Ask::Actor(app_actor(), "appCredential.enter", gateway()),
    ));
    for refused in [
        Actor {
            role: "admin",
            ..app_actor()
        },
        Actor {
            issuance: "admin_issue",
            ..app_actor()
        },
        Actor {
            grants: vec![],
            ..app_actor()
        },
        Actor {
            active: false,
            ..app_actor()
        },
    ] {
        rows.push(deny(
            "app-session-enters",
            Ask::Actor(refused, "appCredential.enter", gateway()),
        ));
    }
}

const APP_CALLS: [(&str, &[&str]); 6] = [
    ("list", &["conversation.list"]),
    (
        "read",
        &[
            "conversation.read",
            "conversation.readEarlier",
            "conversation.receipt",
            "conversation.messageStatus",
        ],
    ),
    ("create", &["conversation.create"]),
    ("subscribe", &["conversation.observe"]),
    ("stop", &["conversation.stop"]),
    ("send", &["conversation.send", "conversation.steer"]),
];

fn app_call_rows(rows: &mut Vec<Row<Ask>>) {
    let call = |actor: Actor, target: Target| Ask::Actor(actor, "appCredential.call", target);
    for (capability, methods) in APP_CALLS {
        for method in methods.iter().copied() {
            rows.push(allow(
                "app-calls-its-capability",
                call(app_actor(), app_target(method, &[capability])),
            ));
            let others: Vec<&'static str> = APP_CALLS
                .iter()
                .map(|(other, _)| *other)
                .filter(|other| *other != capability)
                .collect();
            rows.push(deny(
                "app-calls-its-capability",
                call(app_actor(), app_target(method, &others)),
            ));
        }
        let method = methods[0];
        for refused in [
            Actor {
                active: false,
                ..app_actor()
            },
            Actor {
                issuance: "admin_issue",
                ..app_actor()
            },
            Actor {
                grants: vec![],
                ..app_actor()
            },
        ] {
            rows.push(deny(
                "app-calls-its-capability",
                call(refused, app_target(method, &[capability])),
            ));
        }
        rows.push(deny(
            "app-calls-its-capability",
            call(
                app_actor(),
                app_target("conversation.delete", &[capability]),
            ),
        ));
    }
    for asked in ["fullAccess", "channel", "environment", "linkedFiles"] {
        let target = Target {
            asks: Some(vec![asked]),
            ..app_target("conversation.list", &["list"])
        };
        rows.push(deny("app-asks-refused", call(app_actor(), target)));
    }
    let quiet = Target {
        asks: Some(vec!["notifications"]),
        ..app_target("conversation.list", &["list"])
    };
    rows.push(allow("app-asks-refused", call(app_actor(), quiet)));
    let unshaped = Target {
        asks: None,
        ..app_target("conversation.list", &["list"])
    };
    rows.push(deny("app-asks-refused", call(app_actor(), unshaped)));
}

fn app_use_rows(rows: &mut Vec<Row<Ask>>) {
    let using = |target: Target| Ask::Actor(app_actor(), "appCredential.use", target);
    rows.push(allow(
        "app-within-limits",
        using(app_use("conversation.create", 9_999, 0, false)),
    ));
    rows.push(deny(
        "app-within-limits",
        using(app_use("conversation.create", 10_000, 0, false)),
    ));
    rows.push(allow(
        "app-within-limits",
        using(app_use("conversation.read", 10_000, 0, false)),
    ));
    rows.push(allow(
        "app-within-limits",
        using(app_use("conversation.send", 0, 31, true)),
    ));
    rows.push(deny(
        "app-within-limits",
        using(app_use("conversation.send", 0, 32, true)),
    ));
    rows.push(allow(
        "app-within-limits",
        using(app_use("conversation.send", 0, 32, false)),
    ));
    for refused in [
        Actor {
            active: false,
            ..app_actor()
        },
        Actor {
            issuance: "admin_issue",
            ..app_actor()
        },
        Actor {
            grants: vec![],
            ..app_actor()
        },
    ] {
        rows.push(deny(
            "app-within-limits",
            Ask::Actor(
                refused,
                "appCredential.use",
                app_use("conversation.read", 0, 0, false),
            ),
        ));
    }
}

fn table() -> Vec<Row<Ask>> {
    let mut rows = Vec::new();
    granted_rows(&mut rows);
    app_issue_rows(&mut rows);
    hold_rows(&mut rows);
    issue_rows(&mut rows);
    session_rows(&mut rows);
    app_call_rows(&mut rows);
    app_use_rows(&mut rows);
    rows
}

fn holds(scenario: &str) {
    let evaluator = CedarPolicyEvaluator::new().unwrap();
    nessa_policy_table::assert_scenario(&evaluator, &table(), scenario, decide);
}

#[test]
fn spec_authz_001_granted_role_allowed() {
    holds("granted-role-allowed");
}

#[test]
fn spec_authz_001_other_role_refused() {
    holds("other-role-refused");
}

#[test]
fn spec_authz_001_unknown_role_refused() {
    holds("unknown-role-refused");
}

#[test]
fn spec_authz_001_inactive_refused() {
    holds("inactive-refused");
}

#[test]
fn spec_authz_001_ungranted_refused() {
    holds("ungranted-refused");
}

#[test]
fn spec_authz_001_other_organization_refused() {
    holds("other-organization-refused");
}

#[test]
fn spec_authz_002_app_owner_issues() {
    holds("app-owner-issues");
}

#[test]
fn spec_authz_002_other_admin_refused_app() {
    holds("other-admin-refused-app");
}

#[test]
fn spec_authz_003_person_holds() {
    holds("person-holds");
}

#[test]
fn spec_authz_003_administration_not_product() {
    holds("administration-not-product");
}

#[test]
fn spec_authz_003_app_author_stored() {
    holds("app-author-stored");
}

#[test]
fn spec_authz_003_app_identity_only() {
    holds("app-identity-only");
}

#[test]
fn spec_authz_003_peer_holds() {
    holds("peer-holds");
}

#[test]
fn spec_authz_003_webhook_reads_only() {
    holds("webhook-reads-only");
}

#[test]
fn spec_authz_004_unknown_role_refused() {
    holds("unknown-role-refused");
}

#[test]
fn spec_authz_004_member_issued() {
    holds("member-issued");
}

#[test]
fn spec_authz_004_admin_issued_on_its_paths() {
    holds("admin-issued-on-its-paths");
}

#[test]
fn spec_authz_004_webhook_integration_only() {
    holds("webhook-integration-only");
}

#[test]
fn spec_authz_005_product_session_enters() {
    holds("product-session-enters");
}

#[test]
fn spec_authz_005_app_session_enters() {
    holds("app-session-enters");
}

#[test]
fn spec_authz_006_app_calls_its_capability() {
    holds("app-calls-its-capability");
}

#[test]
fn spec_authz_006_app_asks_refused() {
    holds("app-asks-refused");
}

#[test]
fn spec_authz_006_app_within_limits() {
    holds("app-within-limits");
}

#[test]
fn every_access_policy_mutant_breaks_a_row() {
    let unguarded = |policy, attribute: &str| {
        (
            policy,
            Change::OperandDropped(0, format!("resource has {attribute}")),
        )
    };
    let mut invalid = vec![
        unguarded("app_credential.owner_only", "ownerMembershipId"),
        unguarded("app_call.shape", "appAsks"),
        unguarded("app_use.limits", "appMethod"),
        unguarded("app_use.limits", "appConversations"),
        unguarded("app_use.limits", "appRunning"),
        unguarded("app_use.limits", "appStartsRun"),
    ];
    for policy in [
        "app_call.list",
        "app_call.read",
        "app_call.create",
        "app_call.subscribe",
        "app_call.stop",
        "app_call.send",
    ] {
        invalid.push(unguarded(policy, "appCapabilities"));
        invalid.push(unguarded(policy, "appMethod"));
    }
    nessa_policy_table::check(
        POLICIES,
        |policies| CedarPolicyEvaluator::from_sources(SCHEMA, policies),
        &table(),
        decide,
    )
    .assert_every_policy_caught(&invalid);
}
