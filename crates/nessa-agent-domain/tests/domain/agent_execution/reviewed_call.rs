use nessa_agent_domain::agent_execution::permissions::{
    CallPlaces, ReviewedCall, RuleSubject, TurnStanding,
};
use std::path::{Path, PathBuf};

#[test]
fn only_a_call_read_whole_says_every_place() {
    let known = vec![PathBuf::from("/work/a.md")];
    for (whole, every) in [(true, Some(&*known)), (false, None)] {
        let places = CallPlaces::new("/work", known.clone(), whole);
        assert_eq!(places.project(), Path::new("/work"));
        assert_eq!(places.any(), known);
        assert_eq!(places.every(), every);
    }
}

#[test]
fn a_rule_is_asked_about_by_the_tools_name() {
    let call = ReviewedCall::named("Edit", "{}");
    assert_eq!(RuleSubject::Call(&call).tool(), "Edit");
    let site = RuleSubject::on_site("Navigate", "docs.test");
    assert_eq!(site.tool(), "Navigate");
    assert_ne!(site, RuleSubject::on_site("Navigate", "other.test"));
}

#[test]
fn an_owner_is_the_owner_there_or_away() {
    assert!(TurnStanding::OwnerPresent.is_owner());
    assert!(TurnStanding::OwnerAway.is_owner());
    assert!(!TurnStanding::Other.is_owner());
}
