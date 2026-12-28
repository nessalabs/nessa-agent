use super::*;
use nessa_auth::{domain::GroupId, domain::OwnerRef, domain::PrincipalId};

fn who(id: &str) -> PrincipalId {
    PrincipalId::new(id).unwrap()
}

fn team(id: &str) -> GroupId {
    GroupId::new(id).unwrap()
}

fn ask(
    action: OfferAction,
    person: &str,
    groups: &[GroupId],
    owner: Option<&str>,
    from: Option<&str>,
    subject: Option<OwnerRef>,
) -> Decision {
    let person = who(person);
    let owner = owner.map(who);
    let from = from.map(who);
    CedarOfferPolicyEvaluator::new()
        .unwrap()
        .evaluate(&OfferPolicyFacts {
            action,
            person: &person,
            groups,
            registration_owner: owner.as_ref(),
            offer_from: from.as_ref(),
            subject: subject.as_ref(),
        })
        .unwrap()
}

#[test]
fn only_the_registration_owner_offers_from_a_gateway() {
    let subject = || Some(OwnerRef::Person(who("reader")));
    assert_eq!(
        ask(OfferAction::Offer, "kai", &[], Some("kai"), None, subject()),
        Decision::Allow
    );
    assert_eq!(
        ask(OfferAction::Offer, "kai", &[], Some("eve"), None, subject()),
        Decision::Deny
    );
    assert_eq!(
        ask(OfferAction::Offer, "kai", &[], None, None, subject()),
        Decision::Deny
    );
}

#[test]
fn only_the_sender_withdraws_an_offer() {
    assert_eq!(
        ask(OfferAction::Withdraw, "kai", &[], None, Some("kai"), None),
        Decision::Allow
    );
    assert_eq!(
        ask(OfferAction::Withdraw, "eve", &[], None, Some("kai"), None),
        Decision::Deny
    );
}

#[test]
fn an_offer_reaches_its_person_and_everyone_in_its_team() {
    let design = [team("design")];
    let person = || Some(OwnerRef::Person(who("reader")));
    let group = || Some(OwnerRef::Group(team("design")));
    assert_eq!(
        ask(OfferAction::Reach, "reader", &[], None, None, person()),
        Decision::Allow
    );
    assert_eq!(
        ask(OfferAction::Reach, "eve", &[], None, None, person()),
        Decision::Deny
    );
    assert_eq!(
        ask(OfferAction::Reach, "reader", &design, None, None, group()),
        Decision::Allow
    );
    assert_eq!(
        ask(OfferAction::Reach, "eve", &[], None, None, group()),
        Decision::Deny
    );
    assert_eq!(
        ask(
            OfferAction::Offer,
            "reader",
            &design,
            Some("kai"),
            None,
            group()
        ),
        Decision::Deny
    );
}

struct Ask {
    scenario: &'static str,
    action: OfferAction,
    person: &'static str,
    groups: &'static [&'static str],
    owner: Option<&'static str>,
    from: Option<&'static str>,
    subject: Option<(&'static str, &'static str)>,
}

const ASK: Ask = Ask {
    scenario: "",
    action: OfferAction::Reach,
    person: "kai",
    groups: &[],
    owner: None,
    from: None,
    subject: None,
};

fn table() -> Vec<nessa_policy_table::Row<Ask>> {
    use nessa_policy_table::{Decision as Expect, Row};
    let row = |ask: Ask, expected| Row::new(ask.scenario, ask, expected);
    vec![
        row(
            Ask {
                scenario: "registered-owner-offers",
                action: OfferAction::Offer,
                owner: Some("kai"),
                subject: Some(("person", "reader")),
                ..ASK
            },
            Expect::Allow,
        ),
        row(
            Ask {
                scenario: "someone-else-cannot-offer",
                action: OfferAction::Offer,
                owner: Some("eve"),
                subject: Some(("person", "reader")),
                ..ASK
            },
            Expect::Deny,
        ),
        row(
            Ask {
                scenario: "someone-else-cannot-offer",
                action: OfferAction::Offer,
                owner: None,
                subject: Some(("person", "reader")),
                ..ASK
            },
            Expect::Deny,
        ),
        row(
            Ask {
                scenario: "sender-withdraws",
                action: OfferAction::Withdraw,
                from: Some("kai"),
                ..ASK
            },
            Expect::Allow,
        ),
        row(
            Ask {
                scenario: "someone-else-cannot-withdraw",
                action: OfferAction::Withdraw,
                from: Some("eve"),
                owner: Some("kai"),
                ..ASK
            },
            Expect::Deny,
        ),
        row(
            Ask {
                scenario: "person-reached",
                subject: Some(("person", "kai")),
                ..ASK
            },
            Expect::Allow,
        ),
        row(
            Ask {
                scenario: "team-member-reached",
                groups: &["design", "studio"],
                subject: Some(("group", "studio")),
                ..ASK
            },
            Expect::Allow,
        ),
        row(
            Ask {
                scenario: "nobody-else-reached",
                subject: Some(("person", "reader")),
                ..ASK
            },
            Expect::Deny,
        ),
        row(
            Ask {
                scenario: "nobody-else-reached",
                groups: &["design"],
                subject: Some(("group", "studio")),
                ..ASK
            },
            Expect::Deny,
        ),
        row(
            Ask {
                scenario: "nobody-else-reached",
                groups: &["design"],
                subject: Some(("person", "design")),
                ..ASK
            },
            Expect::Deny,
        ),
        row(
            Ask {
                scenario: "nobody-else-reached",
                subject: Some(("group", "kai")),
                ..ASK
            },
            Expect::Deny,
        ),
        row(
            Ask {
                scenario: "nobody-else-reached",
                action: OfferAction::Offer,
                groups: &["studio"],
                owner: Some("eve"),
                from: Some("kai"),
                subject: Some(("group", "studio")),
                ..ASK
            },
            Expect::Deny,
        ),
    ]
}

fn decide(
    policy: &CedarOfferPolicyEvaluator,
    row: &nessa_policy_table::Row<Ask>,
) -> nessa_policy_table::Decision {
    let ask = &row.request;
    let person = who(ask.person);
    let groups: Vec<GroupId> = ask.groups.iter().map(|id| team(id)).collect();
    let owner = ask.owner.map(who);
    let from = ask.from.map(who);
    let subject = ask.subject.map(|(kind, id)| match kind {
        "group" => OwnerRef::Group(team(id)),
        _ => OwnerRef::Person(who(id)),
    });
    let decision = policy.evaluate(&OfferPolicyFacts {
        action: ask.action,
        person: &person,
        groups: &groups,
        registration_owner: owner.as_ref(),
        offer_from: from.as_ref(),
        subject: subject.as_ref(),
    });
    match decision {
        Ok(Decision::Allow) => nessa_policy_table::Decision::Allow,
        Ok(Decision::Deny) => nessa_policy_table::Decision::Deny,
        Err(error) => panic!("{} was not evaluated: {error:?}", row.name),
    }
}

fn holds(scenario: &str) {
    let policy = CedarOfferPolicyEvaluator::new().unwrap();
    nessa_policy_table::assert_scenario(&policy, &table(), scenario, decide);
}

#[test]
fn spec_guest_003_registered_owner_offers() {
    holds("registered-owner-offers");
}

#[test]
fn spec_guest_003_someone_else_cannot_offer() {
    holds("someone-else-cannot-offer");
}

#[test]
fn spec_guest_003_sender_withdraws() {
    holds("sender-withdraws");
}

#[test]
fn spec_guest_003_someone_else_cannot_withdraw() {
    holds("someone-else-cannot-withdraw");
}

#[test]
fn spec_guest_004_person_reached() {
    holds("person-reached");
}

#[test]
fn spec_guest_004_team_member_reached() {
    holds("team-member-reached");
}

#[test]
fn spec_guest_004_nobody_else_reached() {
    holds("nobody-else-reached");
}

#[test]
fn every_offer_policy_mutant_breaks_a_row() {
    nessa_policy_table::check(
        POLICIES,
        |policies| CedarOfferPolicyEvaluator::from_sources(SCHEMA, policies),
        &table(),
        decide,
    )
    .assert_every_policy_caught(&[]);
}
