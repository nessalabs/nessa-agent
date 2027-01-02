use super::*;
use crate::domain::Creation;

#[test]
fn group_owned_conversation_does_not_fabricate_creator_as_human_actor() {
    let org = OrganizationId::new("org-1").unwrap();
    let creator = PrincipalId::new("alice").unwrap();
    let group = GroupId::new("eng-team").unwrap();
    let id = ConversationId::new("6a1c2d3e-0000-4000-8000-000000000042").unwrap();
    let creation = Creation::new(
        Owner::person(org.clone(), creator.clone()),
        creator.clone(),
        "desktop".to_string(),
        "req-1".to_string(),
        1_700_000_000_000,
    )
    .unwrap();
    let personal = Conversation::restore(
        id.clone(),
        Owner::person(org.clone(), creator.clone()),
        creation.clone(),
        None,
        ConversationModelId::new("default").unwrap(),
        ConversationApprovalMode::parse("ask").unwrap(),
    )
    .unwrap();
    let group_owned = personal
        .clone()
        .transferred_to(Owner::new(org, OwnerRef::Group(group.clone())));

    assert_eq!(
        OwnerAuditInitiator::of(&personal),
        OwnerAuditInitiator::Person(creator.clone())
    );
    assert_eq!(
        OwnerAuditInitiator::of(&group_owned),
        OwnerAuditInitiator::Group(group.clone())
    );
    assert_eq!(
        OwnerAuditInitiator::of(&group_owned)
            .audit_principal()
            .expect("group audit principal")
            .as_str(),
        "group:eng-team"
    );
    assert_eq!(
        OwnerAuditInitiator::of(&group_owned).initiation_label(),
        "group"
    );
    assert_eq!(OwnerAuditInitiator::System.initiation_label(), "system");

    let operational_caller =
        ConversationCaller::owner_of(&group_owned, "gateway", "resume_owed").expect("group caller");
    assert_eq!(operational_caller.principal_id, creator);
    assert_ne!(operational_caller.principal_id.as_str(), "group:eng-team");
}
