use super::test_support::listed;
use super::*;

#[test]
fn the_digest_ignores_order_and_separates_every_field() {
    let a = listed("a", ExternalRole::Member, Some("Ann"));
    let b = listed("b", ExternalRole::Admin, None);
    let base = digest(&[a.clone(), b.clone()]).unwrap();
    assert_eq!(digest(&[b.clone(), a.clone()]).unwrap(), base);
    let mut emailed = a.clone();
    emailed.profile.email = Some("ann@example.com".into());
    let mut swapped = listed("a", ExternalRole::Member, None);
    swapped.profile.email = Some("Ann".into());
    for other in [
        vec![a.clone()],
        vec![listed("a", ExternalRole::Admin, Some("Ann")), b.clone()],
        vec![listed("a", ExternalRole::Member, Some("Anne")), b.clone()],
        vec![listed("a", ExternalRole::Member, None), b.clone()],
        vec![emailed, b.clone()],
        vec![swapped, b.clone()],
        vec![listed("ab", ExternalRole::Member, Some("Ann")), b.clone()],
    ] {
        assert_ne!(digest(&other).unwrap(), base);
    }
    assert_eq!(
        digest(&[a.clone(), a]),
        Err(AccessError::Unavailable),
        "a list that names one subject twice is not a list"
    );
}
