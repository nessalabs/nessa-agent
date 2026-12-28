use std::sync::OnceLock;

use nessa_policy_table::{assert_scenario, check, Change, Decision, Row};
use serde_json::{json, Value};

use super::published_methods::{action_for_method, ready_methods};
use super::{phone, CedarOwnerPhonePolicyEvaluator, POLICIES, SCHEMA};
use crate::application::{OwnerPhoneDecision, OwnerPhoneOperation, OwnerPhonePolicyFacts};
use crate::owner_phone_test_support::fixture;

#[derive(Clone)]
struct Ask {
    scenario: &'static str,
    operation: OwnerPhoneOperation<'static>,
    phone: Value,
    organization: Option<&'static str>,
}

struct Paired {
    phone: Value,
    gateway: String,
    organization: String,
}

fn paired() -> &'static Paired {
    static PAIRED: OnceLock<Paired> = OnceLock::new();
    PAIRED.get_or_init(|| {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        let paired = runtime.block_on(fixture());
        Paired {
            phone: phone(&OwnerPhonePolicyFacts {
                gateway: &paired.gateway,
                context: paired.session.context(),
                purpose: &paired.purpose,
                receiver: &paired.receiver,
                operation: OwnerPhoneOperation::Linkage,
            }),
            gateway: paired.gateway.id().as_str().to_owned(),
            organization: paired.gateway.organization_id().as_str().to_owned(),
        }
    })
}

fn linked() -> Value {
    paired().phone.clone()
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
        organization: None,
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

const CHAT_METHODS: [&str; 31] = [
    "sessions.create",
    "sessions.get",
    "sessions.list",
    "sessions.listAll",
    "sessions.send",
    "sessions.steer",
    "turns.remove",
    "turns.stop",
    "sessions.getReceipt",
    "sessions.addNote",
    "sessions.getNote",
    "reviews.answer",
    "reviews.read",
    "questions.answer",
    "questions.read",
    "reviews.cancel",
    "sessions.close",
    "sessions.archive",
    "sessions.unarchive",
    "sessions.delete",
    "sessions.rename",
    "sessions.reorderTurns",
    "sessions.removeCompanion",
    "sessions.followView",
    "sessions.followList",
    "sessions.follow",
    "sessions.getActiveTurn",
    "sessions.getEarlier",
    "attachments.beginUpload",
    "attachments.writeUpload",
    "projects.list",
];

const READ_METHODS: [&str; 6] = [
    "sessions.getRecordsHead",
    "sessions.listRecords",
    "sessions.getCatalogHead",
    "sessions.listCatalog",
    "sessions.getCatalogEntry",
    "artifacts.read",
];

const TASK_METHODS: [&str; 8] = [
    "issues.follow",
    "issues.listChildren",
    "issues.get",
    "issues.create",
    "issues.setStatus",
    "issues.setLead",
    "issues.update",
    "issues.addComment",
];

const TASK_ADMINISTRATION: [&str; 11] = [
    "issues.list",
    "issues.getText",
    "issues.setHelper",
    "issues.setExternalLink",
    "issues.getSource",
    "issues.setSource",
    "issues.syncSource",
    "issues.getGithub",
    "issues.openSlot",
    "issues.callSlot",
    "issues.closeSlot",
];

const SESSION_AND_AGENTS: [&str; 5] = [
    "connection.get",
    "gateway.getHealth",
    "gateway.getReach",
    "agents.list",
    "agents.follow",
];

fn rows() -> Vec<Row<Ask>> {
    use Decision::{Allow, Deny};
    let context = || ask("current-linkage", OwnerPhoneOperation::Linkage);
    let send = || published("current-linkage", "sessions.send");
    let task = || published("current-linkage", "issues.setStatus");
    let mut rows = vec![(context(), Allow), (send(), Allow), (task(), Allow)];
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
        for each in [context(), send(), task()] {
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
    for each in [context(), send(), task()] {
        rows.push((
            Ask {
                scenario: "foreign-organization",
                organization: Some("elsewhere"),
                ..each
            },
            Deny,
        ));
    }
    for name in CHAT_METHODS {
        rows.push((published("chat-methods", name), Allow));
    }
    for name in READ_METHODS {
        rows.push((published("read-methods", name), Allow));
    }
    for name in TASK_METHODS {
        rows.push((published("tasks", name), Allow));
    }
    for name in TASK_ADMINISTRATION {
        rows.push((published("task-administration-refused", name), Deny));
    }
    for (name, published_action) in [
        ("issues.create", Some("sessions.history")),
        ("issues.follow", Some("machines.read")),
        ("issues.addComment", None),
    ] {
        rows.push((
            method("task-administration-refused", name, published_action),
            Deny,
        ));
    }
    for name in SESSION_AND_AGENTS {
        rows.push((published("session-and-agents", name), Allow));
    }
    for name in [
        "projects.create",
        "plugins.install",
        "plugins.list",
        "artifacts.delete",
        "folders.create",
        "projects.readFolderPack",
        "projects.listRules",
    ] {
        rows.push((published("administration-refused", name), Deny));
    }
    for (name, published_action) in [
        ("sessions.listRecords", Some("sessions.read")),
        ("sessions.send", Some("sessions.read")),
        ("sessions.get", Some("sessions.change")),
        ("attachments.beginUpload", Some("sessions.change")),
        ("projects.list", Some("sessions.read")),
        ("issues.update", Some("issues.read")),
        ("issues.get", Some("issues.change")),
        ("sessions.send", Some("sessions.history")),
        ("sessions.send", Some("machines.read")),
        ("sessions.send", None),
        ("agents.list", Some("sessions.read")),
        ("agents.list", Some("machines.read")),
        ("gateway.getHealth", Some("agents.read")),
        ("artifacts.read", Some("sessions.history")),
        ("sessions.getRecordsHead", Some("artifacts.read")),
        ("artifacts.get", Some("artifacts.read")),
        ("sessions.getIdentity", Some("sessions.history")),
        ("server.capabilities", Some("machines.read")),
        ("agents.listDetails", Some("agents.read")),
        ("projects.list", Some("machines.read")),
        ("connection.get", Some("machines.read")),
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
        .map(|(ask, expected)| Row::new(ask.scenario, ask, expected))
        .collect()
}

fn decide(bundle: &CedarOwnerPhonePolicyEvaluator, row: &Row<Ask>) -> Decision {
    let ask = &row.request;
    let paired = paired();
    match bundle.decide(
        ask.phone.clone(),
        &paired.gateway,
        ask.organization.unwrap_or(&paired.organization),
        ask.operation,
    ) {
        Ok(OwnerPhoneDecision::Allow { .. }) => Decision::Allow,
        Ok(OwnerPhoneDecision::Deny { .. }) => Decision::Deny,
        Err(error) => panic!("{} could not be evaluated: {error:?}", row.name),
    }
}

fn holds(scenario: &str) {
    let bundle = CedarOwnerPhonePolicyEvaluator::from_sources(SCHEMA, POLICIES).unwrap();
    assert_scenario(&bundle, &rows(), scenario, decide);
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
fn spec_ophone_004_tasks() {
    holds("tasks");
}

#[test]
fn spec_ophone_004_task_administration_refused() {
    holds("task-administration-refused");
}

#[test]
fn every_task_method_is_either_permitted_or_refused_by_a_row() {
    let mut published: Vec<&str> = ready_methods()
        .filter(|name| name.starts_with("issues."))
        .collect();
    let mut rowed: Vec<&str> = TASK_METHODS
        .iter()
        .chain(TASK_ADMINISTRATION.iter())
        .copied()
        .collect();
    published.sort_unstable();
    rowed.sort_unstable();
    assert_eq!(published, rowed);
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
    let invalid: Vec<_> = report
        .invalid()
        .iter()
        .map(|mutant| (mutant.policy.as_str(), mutant.change.clone()))
        .collect();
    let guard = |policy, operand: &str| (policy, Change::OperandDropped(0, operand.to_owned()));
    let method = "context has method";
    let published = "context has publishedAction";
    assert_eq!(
        invalid,
        [
            guard("owner-phone.chat-reads", method),
            guard("owner-phone.chat-reads", published),
            guard("owner-phone.chat-changes", method),
            guard("owner-phone.chat-changes", published),
            guard("owner-phone.uploads", method),
            guard("owner-phone.uploads", published),
            guard("owner-phone.channel-list", method),
            guard("owner-phone.channel-list", published),
            guard("owner-phone.task-reads", method),
            guard("owner-phone.task-reads", published),
            guard("owner-phone.task-changes", method),
            guard("owner-phone.task-changes", published),
            guard("owner-phone.native-read-methods", method),
            guard("owner-phone.native-read-methods", published),
            guard("owner-phone.current-session", method),
            guard("owner-phone.configured-runtimes", method),
            guard("owner-phone.configured-runtimes", published),
        ]
    );
    let survivors: Vec<_> = report
        .survivors()
        .iter()
        .map(|mutant| (mutant.policy.as_str(), mutant.change.clone()))
        .collect();
    assert_eq!(survivors, [("owner-phone.remember", Change::Dropped)]);
}
