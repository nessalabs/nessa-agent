use super::*;
use nessa_auth::domain::{GroupId, OrganizationId, OwnerRef, PrincipalId};

fn person(org: &str, id: &str) -> Owner {
    Owner::person(
        OrganizationId::new(org).unwrap(),
        PrincipalId::new(id).unwrap(),
    )
}

#[test]
fn owner_identity_is_stable_distinct_and_length_delimited() {
    let stream = |org: &str, owner: &str| conversation_catalogue_stream(&person(org, owner));
    assert_eq!(stream("org", "owner"), stream("org", "owner"));
    assert_ne!(stream("org", "owner"), stream("org", "other"));
    assert_ne!(stream("org", "owner"), stream("other", "owner"));
    assert_ne!(stream("ab", "c"), stream("a", "bc"));
}

#[test]
fn a_group_and_a_person_with_the_same_id_have_different_streams() {
    let group = Owner::new(
        OrganizationId::new("org").unwrap(),
        OwnerRef::Group(GroupId::new("same").unwrap()),
    );
    assert_ne!(
        conversation_catalogue_stream(&group),
        conversation_catalogue_stream(&person("org", "same"))
    );
}

#[test]
fn every_owner_stream_has_the_shape_a_non_owner_reader_checks() {
    let stream = conversation_catalogue_stream(&person("org", "owner"));
    assert!(is_conversation_catalogue_stream(&stream));
    for other in [
        "conversation-owner:",
        "conversation-owner:abc",
        "conversation-other:0000000000000000000000000000000000000000000000000000000000000000",
        "conversation-owner:000000000000000000000000000000000000000000000000000000000000000G",
        "conversation-owner:ABCDEF0000000000000000000000000000000000000000000000000000000000",
        "a-conversation-id",
    ] {
        assert!(
            !is_conversation_catalogue_stream(&Id::new(other).unwrap()),
            "{other}"
        );
    }
}
