use super::*;
use crate::application::{AccessDenial, EgressAsk, SandboxEgressPolicyEvaluator};
use nessa_auth_ports::{domain::AppNamespace, domain::Owner};
use nessa_policy_table::{Decision, Row};

#[derive(Clone, Copy)]
enum Kind {
    Reset,
    Egress,
}

#[derive(Clone, Copy)]
struct Ask {
    kind: Kind,
    org: &'static str,
    who: &'static str,
    owner_org: &'static str,
    deleted: bool,
    origin: &'static str,
}

const RESET: Ask = Ask {
    kind: Kind::Reset,
    org: "org",
    who: "owner",
    owner_org: "org",
    deleted: false,
    origin: "",
};

const fn egress(origin: &'static str) -> Ask {
    Ask {
        kind: Kind::Egress,
        origin,
        ..RESET
    }
}

fn rows() -> Vec<Row<Ask>> {
    vec![
        Row::new("owner-resets", RESET, Decision::Allow),
        Row::new(
            "nobody-else-resets",
            Ask {
                who: "other",
                ..RESET
            },
            Decision::Deny,
        ),
        Row::new(
            "nobody-else-resets",
            Ask {
                org: "elsewhere",
                ..RESET
            },
            Decision::Deny,
        ),
        Row::new(
            "nobody-else-resets",
            Ask {
                deleted: true,
                ..RESET
            },
            Decision::Deny,
        ),
        Row::new("listed-host-reached", egress("default"), Decision::Allow),
        Row::new("listed-host-reached", egress("connector"), Decision::Allow),
        Row::new("unlisted-host-refused", egress("admin"), Decision::Deny),
        Row::new("unlisted-host-refused", egress(""), Decision::Deny),
        Row::new(
            "unlisted-host-refused",
            Ask {
                deleted: true,
                ..egress("default")
            },
            Decision::Deny,
        ),
        Row::new(
            "unlisted-host-refused",
            Ask {
                owner_org: "elsewhere",
                ..egress("connector")
            },
            Decision::Deny,
        ),
    ]
}

fn decide(policy: &CedarConversationAccessPolicy, row: &Row<Ask>) -> Decision {
    let ask = row.request;
    let decision = match ask.kind {
        Kind::Reset => person(
            policy,
            AccessAction::SandboxReset,
            &conversation("org", "owner", ask.deleted),
            ask.org,
            ask.who,
        ),
        Kind::Egress => policy.evaluate_egress(&EgressAsk {
            organization: &organization(ask.org),
            owner: &Owner::person(organization(ask.owner_org), principal("owner")),
            app_namespace: &AppNamespace::DEFAULT,
            deleted: ask.deleted,
            host: "github.com",
            port: 443,
            origin: ask.origin,
        }),
    };
    match decision {
        AccessDecision::Allow { .. } => Decision::Allow,
        AccessDecision::Deny(AccessDenial::Unavailable) => {
            panic!("{} was not evaluated", row.name)
        }
        AccessDecision::Deny(_) => Decision::Deny,
    }
}

fn holds(scenario: &str) {
    nessa_policy_table::assert_scenario(&policy(), &rows(), scenario, decide);
}

#[test]
fn spec_sbxacc_001_owner_resets() {
    holds("owner-resets");
}

#[test]
fn spec_sbxacc_001_nobody_else_resets() {
    holds("nobody-else-resets");
}

#[test]
fn spec_sbxacc_002_listed_host_reached() {
    holds("listed-host-reached");
}

#[test]
fn spec_sbxacc_002_unlisted_host_refused() {
    holds("unlisted-host-refused");
}

#[test]
fn every_sandboxes_mutant_breaks_a_row() {
    let others = [POLICIES[0], POLICIES[1], POLICIES[2], POLICIES[3]].join("\n");
    nessa_policy_table::check(
        POLICIES[4],
        |sandboxes| {
            CedarConversationAccessPolicy::from_sources(SCHEMA, &[&others, sandboxes].join("\n"))
        },
        &rows(),
        decide,
    )
    .assert_every_policy_caught(&[]);
}
