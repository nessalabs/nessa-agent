use nessa_apps_core::shipped::ShippedVersion;
use nessa_apps_core::source::AppSource;
use nessa_policy_table::{assert_scenario, check, Decision, Row};
use nessa_types::app_identity::ExtensionAppId;

use super::{CedarAppVersionPolicy, POLICIES, SCHEMA};
use crate::application::version_policy::{TeamRules, VersionAction, VersionDecision, VersionFacts};

const RUNS: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
const OTHER: &str = "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";
const SHIPPED: &[ShippedVersion<&str>] = &[ShippedVersion {
    app: "tutor",
    digest: RUNS,
    name: "Tutor",
    description: "",
}];

#[derive(Clone)]
struct Ask {
    action: VersionAction,
    app: &'static str,
    digest: &'static str,
    source: Option<&'static str>,
    approved: Vec<(&'static str, &'static str)>,
    blocked: Vec<&'static str>,
}

fn ask(action: VersionAction) -> Ask {
    Ask {
        action,
        app: "notes",
        digest: RUNS,
        source: Some("apps.example.com"),
        approved: Vec::new(),
        blocked: Vec::new(),
    }
}

fn rows() -> Vec<Row<Ask>> {
    use VersionAction::{Install, InstallOnCheck, MadeByNessa};
    let approved = |action| Ask {
        approved: vec![("notes", RUNS)],
        ..ask(action)
    };
    let blocked = |action, source, block| Ask {
        source,
        blocked: vec![block],
        ..ask(action)
    };
    let shipped = |action| Ask {
        app: "tutor",
        ..ask(action)
    };
    vec![
        Row::new(
            "shipped-is-made-by-nessa",
            shipped(MadeByNessa),
            Decision::Allow,
        ),
        Row::new(
            "shipped-is-made-by-nessa",
            shipped(Install),
            Decision::Allow,
        ),
        Row::new(
            "shipped-names-the-bytes",
            Ask {
                digest: OTHER,
                ..shipped(MadeByNessa)
            },
            Decision::Deny,
        ),
        Row::new("shipped-names-the-app", ask(MadeByNessa), Decision::Deny),
        Row::new(
            "approval-is-not-made-by-nessa",
            approved(MadeByNessa),
            Decision::Deny,
        ),
        Row::new(
            "shipped-never-blocked",
            Ask {
                blocked: vec!["example.com"],
                ..shipped(MadeByNessa)
            },
            Decision::Deny,
        ),
        Row::new(
            "shipped-never-blocked",
            Ask {
                blocked: vec!["example.com"],
                ..shipped(Install)
            },
            Decision::Deny,
        ),
        Row::new(
            "shipped-never-blocked",
            Ask {
                blocked: vec!["example.com"],
                approved: vec![("tutor", RUNS)],
                ..shipped(InstallOnCheck)
            },
            Decision::Deny,
        ),
        Row::new(
            "team-approves-version",
            approved(InstallOnCheck),
            Decision::Allow,
        ),
        Row::new("team-approves-version", approved(Install), Decision::Allow),
        Row::new(
            "approval-names-the-bytes",
            Ask {
                approved: vec![("notes", OTHER)],
                ..ask(InstallOnCheck)
            },
            Decision::Deny,
        ),
        Row::new(
            "approval-names-the-app",
            Ask {
                approved: vec![("calendar", RUNS)],
                ..ask(InstallOnCheck)
            },
            Decision::Deny,
        ),
        Row::new(
            "approval-needs-source",
            Ask {
                source: None,
                ..approved(InstallOnCheck)
            },
            Decision::Deny,
        ),
        Row::new(
            "approval-needs-source",
            Ask {
                source: None,
                ..approved(Install)
            },
            Decision::Allow,
        ),
        Row::new(
            "unapproved-installs-and-asks",
            ask(Install),
            Decision::Allow,
        ),
        Row::new(
            "unapproved-installs-and-asks",
            ask(InstallOnCheck),
            Decision::Deny,
        ),
        Row::new(
            "team-blocks-domain",
            blocked(Install, Some("apps.example.com"), "apps.example.com"),
            Decision::Deny,
        ),
        Row::new(
            "block-covers-subdomains",
            blocked(Install, Some("eu.apps.example.com"), "example.com"),
            Decision::Deny,
        ),
        Row::new(
            "block-is-not-a-text-suffix",
            blocked(Install, Some("badexample.com"), "example.com"),
            Decision::Allow,
        ),
        Row::new(
            "block-leaves-other-sources",
            blocked(Install, Some("apps.example.com"), "example.org"),
            Decision::Allow,
        ),
        Row::new(
            "block-leaves-a-parent",
            blocked(Install, Some("example.com"), "apps.example.com"),
            Decision::Allow,
        ),
        Row::new(
            "no-source-is-never-blocked",
            blocked(Install, None, "example.com"),
            Decision::Allow,
        ),
        Row::new(
            "block-beats-approval",
            Ask {
                blocked: vec!["example.com"],
                ..approved(InstallOnCheck)
            },
            Decision::Deny,
        ),
        Row::new(
            "block-beats-approval",
            Ask {
                blocked: vec!["example.com"],
                ..approved(Install)
            },
            Decision::Deny,
        ),
    ]
}

fn decide(bundle: &CedarAppVersionPolicy, row: &Row<Ask>) -> Decision {
    let ask = &row.request;
    let team = TeamRules::new(
        ask.approved
            .iter()
            .map(|(app, digest)| (ExtensionAppId::new(*app).unwrap(), (*digest).to_owned())),
        ask.blocked
            .iter()
            .map(|source| AppSource::new(*source).unwrap()),
    );
    let source = ask.source.map(|source| AppSource::new(source).unwrap());
    let app = ExtensionAppId::new(ask.app).unwrap();
    let facts = VersionFacts {
        app: &app,
        digest: ask.digest,
        source: source.as_ref(),
        team: &team,
    };
    match bundle.ask(&facts, ask.action) {
        Some(VersionDecision::Allow) => Decision::Allow,
        Some(VersionDecision::Deny) => Decision::Deny,
        None => panic!("{} could not be evaluated", row.name),
    }
}

fn holds(scenario: &str) {
    let bundle = CedarAppVersionPolicy::from_sources(SCHEMA, POLICIES, SHIPPED).unwrap();
    assert_scenario(&bundle, &rows(), scenario, decide);
}

#[test]
fn spec_plugin_006_team_approves_version() {
    holds("team-approves-version");
    holds("approval-names-the-bytes");
    holds("approval-names-the-app");
    holds("unapproved-installs-and-asks");
}

#[test]
fn spec_plugin_006_approval_needs_source() {
    holds("approval-needs-source");
}

#[test]
fn spec_plugin_006_team_blocks_domain() {
    holds("team-blocks-domain");
    holds("block-covers-subdomains");
    holds("block-is-not-a-text-suffix");
    holds("block-leaves-other-sources");
    holds("block-leaves-a-parent");
    holds("no-source-is-never-blocked");
    holds("block-beats-approval");
}

#[test]
fn spec_plugin_018_shipped_is_made_by_nessa() {
    holds("shipped-is-made-by-nessa");
    holds("shipped-names-the-bytes");
    holds("shipped-names-the-app");
    holds("approval-is-not-made-by-nessa");
}

#[test]
fn spec_plugin_018_shipped_never_blocked() {
    holds("shipped-never-blocked");
}

#[test]
fn an_app_version_policy_without_an_id_is_refused() {
    let unnamed = "permit (principal, action, resource);";
    assert!(CedarAppVersionPolicy::from_sources(SCHEMA, unnamed, SHIPPED).is_err());
}

#[test]
fn every_app_version_policy_mutant_breaks_a_row() {
    check(
        POLICIES,
        |policies| CedarAppVersionPolicy::from_sources(SCHEMA, policies, SHIPPED),
        &rows(),
        decide,
    )
    .assert_every_policy_caught(&[]);
}
