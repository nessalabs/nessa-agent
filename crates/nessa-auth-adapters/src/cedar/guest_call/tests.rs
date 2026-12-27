use super::*;

fn admits(method: &str, guest_method: bool, active: bool) -> bool {
    CedarGuestCallPolicy::new()
        .unwrap()
        .admits(&GuestCallFacts {
            guest: "org:acme/kai",
            method,
            guest_method,
            active,
        })
        .unwrap()
}

#[test]
fn a_current_guest_calls_only_methods_marked_for_guests() {
    assert!(admits("sessions.get", true, true));
    assert!(admits("issues.addComment", true, true));
    assert!(!admits("sessions.create", false, true));
    assert!(!admits("shares.set", false, true));
}

#[test]
fn an_ended_guest_calls_nothing() {
    assert!(!admits("sessions.get", true, false));
    assert!(!admits("guests.refresh", true, false));
}

fn table() -> Vec<nessa_policy_table::Row<(&'static str, bool, bool)>> {
    use nessa_policy_table::{Decision, Row};
    vec![
        Row::new(
            "live-guest-calls-guest-method",
            ("sessions.get", true, true),
            Decision::Allow,
        ),
        Row::new(
            "live-guest-calls-guest-method",
            ("issues.addComment", true, true),
            Decision::Allow,
        ),
        Row::new(
            "non-guest-method-refused",
            ("shares.set", false, true),
            Decision::Deny,
        ),
        Row::new(
            "ended-guest-calls-nothing",
            ("sessions.get", true, false),
            Decision::Deny,
        ),
        Row::new(
            "ended-guest-calls-nothing",
            ("shares.set", false, false),
            Decision::Deny,
        ),
    ]
}

fn decide(
    policy: &CedarGuestCallPolicy,
    row: &nessa_policy_table::Row<(&'static str, bool, bool)>,
) -> nessa_policy_table::Decision {
    let (method, guest_method, active) = row.request;
    let admitted = policy.admits(&GuestCallFacts {
        guest: "org:acme/kai",
        method,
        guest_method,
        active,
    });
    match admitted {
        Ok(true) => nessa_policy_table::Decision::Allow,
        Ok(false) => nessa_policy_table::Decision::Deny,
        Err(error) => panic!("{} was not evaluated: {error:?}", row.name),
    }
}

fn holds(scenario: &str) {
    let policy = CedarGuestCallPolicy::new().unwrap();
    nessa_policy_table::assert_scenario(&policy, &table(), scenario, decide);
}

#[test]
fn spec_guest_002_live_guest_calls_guest_method() {
    holds("live-guest-calls-guest-method");
}

#[test]
fn spec_guest_002_non_guest_method_refused() {
    holds("non-guest-method-refused");
}

#[test]
fn spec_guest_002_ended_guest_calls_nothing() {
    holds("ended-guest-calls-nothing");
}

#[test]
fn every_guest_call_mutant_breaks_a_row() {
    nessa_policy_table::check(
        POLICIES,
        |policies| CedarGuestCallPolicy::from_sources(SCHEMA, policies),
        &table(),
        decide,
    )
    .assert_every_policy_caught(&[]);
}
