use nessa_apps_core::source::AppSource;
use nessa_policy_table::{assert_scenario, check, Decision, Row};
use nessa_types::app_identity::ExtensionAppId;

use super::{CedarAppVersionPolicy, POLICIES, SCHEMA};
use crate::application::version_policy::{TeamRules, VersionAction, VersionDecision, VersionFacts};

const RUNS: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
const OTHER: &str = "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";

#[derive(Clone)]
struct Ask {
    action: VersionAction,
    source: Option<&'static str>,
    approved: Vec<(&'static str, &'static str)>,
    blocked: Vec<&'static str>,
}

fn ask(action: VersionAction) -> Ask {
    Ask {
        action,
        source: Some("apps.example.com"),
        approved: Vec::new(),
        blocked: Vec::new(),
    }
}

fn rows() -> Vec<Row<Ask>> {
    use VersionAction::{Install, InstallOnCheck};
    let approved = |action| Ask {
        approved: vec![("notes", RUNS)],
        ..ask(action)
    };
    let blocked = |action, source, block| Ask {
        source,
        blocked: vec![block],
        ..ask(action)
    };
    vec![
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
    let app = ExtensionAppId::new("notes").unwrap();
    let facts = VersionFacts {
        app: &app,
        digest: RUNS,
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
    let bundle = CedarAppVersionPolicy::from_sources(SCHEMA, POLICIES).unwrap();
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
fn an_app_version_policy_without_an_id_is_refused() {
    let unnamed = "permit (principal, action, resource);";
    assert!(CedarAppVersionPolicy::from_sources(SCHEMA, unnamed).is_err());
}

#[test]
fn every_app_version_policy_mutant_breaks_a_row() {
    check(
        POLICIES,
        |policies| CedarAppVersionPolicy::from_sources(SCHEMA, policies),
        &rows(),
        decide,
    )
    .assert_every_policy_caught(&[]);
}
