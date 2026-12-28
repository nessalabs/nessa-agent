use super::*;
use nessa_auth::domain::PrincipalId;

fn admits(caller: &str, linked_by: &str) -> bool {
    CedarLinkUsePolicy::new()
        .unwrap()
        .admits(&LinkUseFacts {
            caller: &PrincipalId::new(caller).unwrap(),
            linked_by: &PrincipalId::new(linked_by).unwrap(),
        })
        .unwrap()
}

#[test]
fn only_the_principal_that_made_the_link_uses_it() {
    assert!(admits("owner", "owner"));
    assert!(!admits("admin", "owner"));
    assert!(!admits("owner", "admin"));
}

fn table() -> Vec<nessa_policy_table::Row<(&'static str, &'static str)>> {
    use nessa_policy_table::{Decision, Row};
    vec![
        Row::new("linker-uses-link", ("kai", "kai"), Decision::Allow),
        Row::new("other-caller-refused", ("admin", "kai"), Decision::Deny),
        Row::new("other-caller-refused", ("kai", "admin"), Decision::Deny),
    ]
}

fn decide(
    policy: &CedarLinkUsePolicy,
    row: &nessa_policy_table::Row<(&'static str, &'static str)>,
) -> nessa_policy_table::Decision {
    let (caller, linked_by) = row.request;
    let admitted = policy.admits(&LinkUseFacts {
        caller: &PrincipalId::new(caller).unwrap(),
        linked_by: &PrincipalId::new(linked_by).unwrap(),
    });
    match admitted {
        Ok(true) => nessa_policy_table::Decision::Allow,
        Ok(false) => nessa_policy_table::Decision::Deny,
        Err(error) => panic!("{} was not evaluated: {error:?}", row.name),
    }
}

fn holds(scenario: &str) {
    let policy = CedarLinkUsePolicy::new().unwrap();
    nessa_policy_table::assert_scenario(&policy, &table(), scenario, decide);
}

#[test]
fn spec_guest_001_linker_uses_link() {
    holds("linker-uses-link");
}

#[test]
fn spec_guest_001_other_caller_refused() {
    holds("other-caller-refused");
}

#[test]
fn every_link_use_mutant_breaks_a_row() {
    nessa_policy_table::check(
        POLICIES,
        |policies| CedarLinkUsePolicy::from_sources(SCHEMA, policies),
        &table(),
        decide,
    )
    .assert_every_policy_caught(&[]);
}
