use std::sync::OnceLock;

use nessa_policy_table::{assert_scenario, check, Decision, Row};
use serde_json::{json, Value};

use super::{phone, CedarOwnerPhonePolicyEvaluator, POLICIES, SCHEMA};
use crate::application::{OwnerPhoneDecision, OwnerPhonePolicyFacts};
use crate::owner_phone_test_support::fixture;

#[derive(Clone)]
struct Ask {
    scenario: &'static str,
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

fn ask(scenario: &'static str, changes: &[(&str, Value)]) -> Ask {
    Ask {
        scenario,
        phone: with(changes),
        organization: None,
    }
}

fn rows() -> Vec<Row<Ask>> {
    use Decision::{Allow, Deny};
    let mut rows = vec![(ask("current-linkage", &[]), Allow)];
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
        rows.push((ask("broken-linkage", changes), Deny));
    }
    rows.push((
        ask("inactive-receiver", &[("receiverActive", json!(false))]),
        Deny,
    ));
    rows.push((
        Ask {
            organization: Some("elsewhere"),
            ..ask("foreign-organization", &[])
        },
        Deny,
    ));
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
fn every_owner_phone_mutant_breaks_a_row() {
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
    assert!(report.invalid().is_empty());
    let survivors: Vec<_> = report
        .survivors()
        .iter()
        .map(|mutant| (mutant.policy.as_str(), mutant.change.clone()))
        .collect();
    assert!(survivors.is_empty(), "{survivors:?}");
}
