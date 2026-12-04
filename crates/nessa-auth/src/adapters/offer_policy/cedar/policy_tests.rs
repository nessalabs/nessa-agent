use super::*;
use crate::domain::{GroupId, OwnerRef, PrincipalId};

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
