use super::super::tests::{bootstrap, member_issue, open_store, ready};
use crate::local::SignInStore;

fn group_store(store: &SignInStore) -> GroupStore {
    GroupStore::new(Arc::clone(store.file()))
}
use super::*;
use nessa_auth::application::group_admin::{
    GroupAdmin, GroupResources, OwnerWorkStores, WorkStore,
};
use nessa_auth::domain::MembershipRole;
use std::sync::{Arc, Mutex};

fn organization() -> OrganizationId {
    OrganizationId::new("org-1").unwrap()
}

fn id(value: &str) -> GroupId {
    GroupId::new(value).unwrap()
}

fn change(store: &SignInStore, base: u64, change: GroupChange) -> Result<u64, GroupAdminError> {
    change_with(store, base, change, &holding(empty()))
}

fn empty() -> WorkStore {
    WorkStore::Open(Arc::new(Owns(Mutex::new(vec![]))))
}

fn holding(issues: WorkStore) -> OwnerWorkStores {
    OwnerWorkStores {
        conversations: empty(),
        channels: empty(),
        issues,
        profiles: empty(),
        artifacts: empty(),
    }
}

fn change_with(
    store: &SignInStore,
    base: u64,
    change: GroupChange,
    resources: &OwnerWorkStores,
) -> Result<u64, GroupAdminError> {
    ready(group_store(store).change(
        GroupChangeRequest {
            organization: organization(),
            initiator: PrincipalId::new("owner").unwrap(),
            base_revision: base,
            change,
            at: 130,
        },
        resources,
    ))
    .map(|outcome| outcome.revision)
}

fn create(name: &str, parent: &GroupId) -> GroupChange {
    GroupChange::Create {
        id: id(name),
        parent: parent.clone(),
        name: GroupName::new(name).unwrap(),
    }
}

/// A bootstrapped store with a second member, "reader-membership".
fn store(directory: &tempfile::TempDir) -> (SignInStore, GroupId, u64) {
    let store = open_store(directory.path().join("auth/credentials.v1.json")).unwrap();
    store.bootstrap(bootstrap()).unwrap();
    store
        .issue_sync(member_issue("reader", "reader-credential"))
        .unwrap();
    let view = group_store(&store).groups_sync(&organization()).unwrap();
    assert_eq!(view.groups.len(), 1, "an organization starts with its root");
    let root = view.groups[0].id.clone();
    assert!(view.groups[0].parent.is_none());
    (store, root, view.revision)
}

#[test]
fn a_change_saves_once_and_a_second_from_the_same_revision_conflicts() {
    let directory = tempfile::tempdir().unwrap();
    let (store, root, base) = store(&directory);
    let saved = change(&store, base, create("design", &root)).unwrap();
    assert_eq!(saved, base + 1);
    assert_eq!(
        change(&store, base, create("research", &root)),
        Err(GroupAdminError::RevisionConflict { revision: saved })
    );
    let view = group_store(&store).groups_sync(&organization()).unwrap();
    assert_eq!(view.revision, saved);
    assert_eq!(view.groups.len(), 2);
    let registry = store.registry().unwrap();
    let transitions = &registry.as_ref().unwrap().group_transitions;
    assert_eq!(transitions.len(), 1);
    assert_eq!(transitions[0].revision, saved);
    assert!(matches!(
        &transitions[0].initiator,
        InitiatorDto::Principal { id } if id == "owner"
    ));
}

#[test]
fn groups_and_their_history_survive_reopen() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("auth/credentials.v1.json");
    let revision = {
        let (store, root, base) = store(&directory);
        let revision = change(&store, base, create("design", &root)).unwrap();
        change(
            &store,
            revision,
            GroupChange::AddMember {
                id: id("design"),
                membership: MembershipId::new("reader-membership").unwrap(),
            },
        )
        .unwrap()
    };
    let store = open_store(&path).unwrap();
    let view = group_store(&store).groups_sync(&organization()).unwrap();
    assert_eq!(view.revision, revision);
    let design: Vec<_> = view
        .members
        .iter()
        .filter(|member| member.group == id("design"))
        .collect();
    assert_eq!(design.len(), 1);
    assert_eq!(design[0].principal.as_str(), "reader");
}

#[test]
fn the_root_team_holds_every_person_in_the_organization() {
    let directory = tempfile::tempdir().unwrap();
    let (store, root, _) = store(&directory);
    let view = group_store(&store).groups_sync(&organization()).unwrap();
    let mut everyone: Vec<_> = view
        .members
        .iter()
        .filter(|member| member.group == root)
        .map(|member| member.principal.as_str().to_owned())
        .collect();
    everyone.sort();
    let reach =
        ready(group_store(&store).owners(&organization(), &PrincipalId::new("owner").unwrap()))
            .unwrap();
    let mut people: Vec<_> = reach
        .groups
        .iter()
        .find(|group| group.id == root)
        .unwrap()
        .people
        .iter()
        .map(|person| person.principal.as_str().to_owned())
        .collect();
    people.sort();
    assert!(!everyone.is_empty());
    assert_eq!(everyone, people, "the root lists exactly who reaches it");
}

#[test]
fn spec_group_011_a_member_has_their_organization_role_in_every_group() {
    let directory = tempfile::tempdir().unwrap();
    let (store, root, base) = store(&directory);
    let mut at = change(&store, base, create("design", &root)).unwrap();
    let view = group_store(&store).groups_sync(&organization()).unwrap();
    for membership in [
        view.members[0].membership.clone(),
        MembershipId::new("reader-membership").unwrap(),
    ] {
        let add = GroupChange::AddMember {
            id: id("design"),
            membership,
        };
        at = change(&store, at, add).unwrap();
    }
    let view = group_store(&store).groups_sync(&organization()).unwrap();
    let roles = |group: &GroupId| {
        let mut roles: Vec<_> = view
            .members
            .iter()
            .filter(|member| &member.group == group)
            .map(|member| (member.principal.as_str(), member.role))
            .collect();
        roles.sort_by_key(|(person, _)| *person);
        roles
    };
    let owner = ("owner", MembershipRole::Admin);
    assert_eq!(roles(&root), [owner]);
    assert_eq!(
        roles(&id("design")),
        [owner, ("reader", MembershipRole::Member)]
    );
}

#[test]
fn a_window_stands_for_its_person_in_every_group_reading() {
    let directory = tempfile::tempdir().unwrap();
    let (store, root, base) = store(&directory);
    store
        .provision_surface(
            "panel",
            "provision".into(),
            "panel".into(),
            vec!["sessions.history".into(), "artifacts.read".into()],
            105,
            Some(200),
        )
        .unwrap();
    let base = group_store(&store)
        .groups_sync(&organization())
        .unwrap()
        .revision
        .max(base);
    let revision = change(&store, base, create("design", &root)).unwrap();
    let window = MembershipId::new("surface:panel").unwrap();
    let revision = change(
        &store,
        revision,
        GroupChange::AddMember {
            id: id("design"),
            membership: window.clone(),
        },
    )
    .unwrap();
    let view = group_store(&store).groups_sync(&organization()).unwrap();
    let design: Vec<_> = view
        .members
        .iter()
        .filter(|member| member.group == id("design"))
        .map(|member| member.principal.as_str().to_owned())
        .collect();
    assert_eq!(
        design,
        vec!["owner".to_owned()],
        "the group holds the person"
    );
    assert!(view
        .members
        .iter()
        .all(|member| !member.principal.as_str().starts_with("surface:")));
    for (membership, adding) in [("surface:typo", true), ("surface:typo", false)] {
        let membership = MembershipId::new(membership).unwrap();
        let change_of = if adding {
            GroupChange::AddMember {
                id: id("design"),
                membership,
            }
        } else {
            GroupChange::RemoveMember {
                id: id("design"),
                membership,
            }
        };
        assert_eq!(
            change(&store, revision, change_of),
            Err(GroupAdminError::Refused(GroupRefusal::MemberNotFound)),
            "a surface the registry does not hold names nobody"
        );
    }
    let panel = PrincipalId::new("surface:panel").unwrap();
    for principal in [PrincipalId::new("owner").unwrap(), panel.clone()] {
        assert!(group_store(&store)
            .closure(&organization(), &principal)
            .unwrap()
            .groups
            .contains(&id("design")));
        let reach = ready(group_store(&store).owners(&organization(), &principal)).unwrap();
        let group = reach
            .groups
            .iter()
            .find(|group| group.id == id("design"))
            .unwrap();
        assert_eq!(group.people.len(), 1);
        assert!(group.people[0].you);
    }
    change(
        &store,
        revision,
        GroupChange::RemoveMember {
            id: id("design"),
            membership: window,
        },
    )
    .unwrap();
    assert!(!group_store(&store)
        .closure(&organization(), &panel)
        .unwrap()
        .groups
        .contains(&id("design")));
}

#[test]
fn a_saved_window_member_reads_as_its_person_after_reopen() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("auth/credentials.v1.json");
    let panel = PrincipalId::new("surface:panel").unwrap();
    let revision = {
        let (store, root, base) = store(&directory);
        store
            .provision_surface(
                "panel",
                "provision".into(),
                "panel".into(),
                vec!["sessions.history".into(), "artifacts.read".into()],
                105,
                Some(200),
            )
            .unwrap();
        let base = group_store(&store)
            .groups_sync(&organization())
            .unwrap()
            .revision
            .max(base);
        let revision = change(&store, base, create("design", &root)).unwrap();
        let mut slot = store.slot().unwrap();
        let mut next = slot.as_ref().unwrap().clone();
        next.group_members.push(StoredGroupMember {
            group_id: "design".into(),
            membership_id: "surface:panel".into(),
        });
        store.persist(&next).unwrap();
        *slot = Some(next.clone());
        store.publish_snapshot(next).unwrap();
        revision
    };
    let store = open_store(&path).unwrap();
    assert!(group_store(&store)
        .closure(&organization(), &panel)
        .unwrap()
        .groups
        .contains(&id("design")));
    let view = group_store(&store).groups_sync(&organization()).unwrap();
    let design: Vec<_> = view
        .members
        .iter()
        .filter(|member| member.group == id("design"))
        .map(|member| member.principal.as_str().to_owned())
        .collect();
    assert_eq!(design, vec!["owner".to_owned()]);
    change(
        &store,
        revision,
        GroupChange::RemoveMember {
            id: id("design"),
            membership: MembershipId::new("surface:panel").unwrap(),
        },
    )
    .unwrap();
    assert!(!group_store(&store)
        .closure(&organization(), &panel)
        .unwrap()
        .groups
        .contains(&id("design")));
}

struct Owns(Mutex<Vec<Owner>>);
impl GroupResources for Owns {
    fn keeps(&self, owner: &Owner) -> Result<Option<GroupRefusal>, AccessError> {
        Ok(self
            .0
            .lock()
            .unwrap()
            .contains(owner)
            .then_some(GroupRefusal::OwnsResources))
    }
}

struct SharedWith(Owner);
impl GroupResources for SharedWith {
    fn keeps(&self, owner: &Owner) -> Result<Option<GroupRefusal>, AccessError> {
        Ok((owner == &self.0).then_some(GroupRefusal::Shared))
    }
}

struct CannotTell;
impl GroupResources for CannotTell {
    fn keeps(&self, _: &Owner) -> Result<Option<GroupRefusal>, AccessError> {
        Err(AccessError::Unavailable)
    }
}

#[test]
fn a_group_that_owns_work_is_shared_or_has_children_is_not_deleted() {
    let directory = tempfile::tempdir().unwrap();
    let (store, root, base) = store(&directory);
    let revision = change(&store, base, create("design", &root)).unwrap();
    let revision = change(&store, revision, create("web", &id("design"))).unwrap();
    assert_eq!(
        change(&store, revision, GroupChange::Delete { id: id("design") }),
        Err(GroupAdminError::Refused(GroupRefusal::HasChildren))
    );
    let owner = Owner::new(organization(), OwnerRef::Group(id("web")));
    let owns = WorkStore::Open(Arc::new(Owns(Mutex::new(vec![owner]))));
    assert_eq!(
        change_with(
            &store,
            revision,
            GroupChange::Delete { id: id("web") },
            &holding(owns),
        ),
        Err(GroupAdminError::Refused(GroupRefusal::OwnsResources))
    );
    let shared = WorkStore::Open(Arc::new(SharedWith(Owner::new(
        organization(),
        OwnerRef::Group(id("web")),
    ))));
    assert_eq!(
        change_with(
            &store,
            revision,
            GroupChange::Delete { id: id("web") },
            &holding(shared),
        ),
        Err(GroupAdminError::Refused(GroupRefusal::Shared)),
        "a team a share names is kept until the share goes"
    );
    for unchecked in [WorkStore::Open(Arc::new(CannotTell)), WorkStore::NotOpened] {
        assert_eq!(
            change_with(
                &store,
                revision,
                GroupChange::Delete { id: id("web") },
                &holding(unchecked),
            ),
            Err(GroupAdminError::Unavailable),
            "a store that cannot answer, or was not opened, keeps the group"
        );
    }
    let revision = change_with(
        &store,
        revision,
        GroupChange::Delete { id: id("web") },
        &holding(empty()),
    )
    .unwrap();
    assert!(change(&store, revision, GroupChange::Delete { id: id("design") }).is_ok());
}

#[test]
fn the_closure_follows_membership_and_drops_a_disabled_one() {
    let directory = tempfile::tempdir().unwrap();
    let (store, root, base) = store(&directory);
    let revision = change(&store, base, create("design", &root)).unwrap();
    let revision = change(&store, revision, create("web", &id("design"))).unwrap();
    let revision = change(
        &store,
        revision,
        GroupChange::AddMember {
            id: id("web"),
            membership: MembershipId::new("reader-membership").unwrap(),
        },
    )
    .unwrap();
    let reader = PrincipalId::new("reader").unwrap();
    let closure = group_store(&store)
        .closure(&organization(), &reader)
        .unwrap();
    assert_eq!(closure.revision, revision);
    assert_eq!(closure.groups, vec![root.clone(), id("web"), id("design")]);
    assert_eq!(
        group_store(&store)
            .closure(&organization(), &PrincipalId::new("owner").unwrap())
            .unwrap()
            .groups,
        vec![root]
    );
    assert_eq!(
        group_store(&store).closure(&organization(), &PrincipalId::new("stranger").unwrap()),
        Err(AccessError::Denied)
    );
    {
        let mut slot = store.slot().unwrap();
        let mut next = slot.as_ref().unwrap().clone();
        next.memberships
            .iter_mut()
            .find(|membership| membership.id == "reader-membership")
            .unwrap()
            .state = MembershipStateDto::Disabled;
        next.revision += 1;
        store.persist(&next).unwrap();
        *slot = Some(next.clone());
        store.publish_snapshot(next).unwrap();
    }
    assert_eq!(
        group_store(&store).closure(&organization(), &reader),
        Err(AccessError::InactiveMembership)
    );
}

#[tokio::test]
async fn a_change_waits_for_held_effects() {
    let directory = tempfile::tempdir().unwrap();
    let (store, root, base) = store(&directory);
    let held = ready(nessa_auth::application::ports::AccessAdmission::hold(
        &store,
        &nessa_auth::domain::CredentialId::new("owner-credential").unwrap(),
    ))
    .unwrap();
    let request = GroupChangeRequest {
        organization: organization(),
        initiator: PrincipalId::new("owner").unwrap(),
        base_revision: base,
        change: create("design", &root),
        at: 130,
    };
    let stores = holding(empty());
    let groups = group_store(&store);
    let mut pending = groups.change(request, &stores);
    let waker = std::task::Waker::noop();
    let mut context = std::task::Context::from_waker(waker);
    assert!(pending.as_mut().poll(&mut context).is_pending());
    assert_eq!(
        group_store(&store)
            .groups_sync(&organization())
            .unwrap()
            .groups
            .len(),
        1
    );
    drop(held);
    assert!(matches!(
        pending.as_mut().poll(&mut context),
        std::task::Poll::Ready(Ok(_))
    ));
}

#[test]
fn a_schema_two_registry_is_given_its_root_and_keeps_its_identity() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("auth/credentials.v1.json");
    {
        let store = open_store(&path).unwrap();
        store.bootstrap(bootstrap()).unwrap();
    }
    let mut value: serde_json::Value =
        serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
    let object = value.as_object_mut().unwrap();
    object.insert("schemaVersion".into(), 2.into());
    object.remove("groups");
    object.remove("groupMembers");
    object.remove("groupTransitions");
    std::fs::write(&path, serde_json::to_vec(&value).unwrap()).unwrap();
    let root = {
        let store = open_store(&path).unwrap();
        assert_eq!(store.gateway_id().unwrap(), "gateway-1");
        group_store(&store)
            .groups_sync(&organization())
            .unwrap()
            .groups[0]
            .id
            .clone()
    };
    let store = open_store(&path).unwrap();
    assert_eq!(
        group_store(&store)
            .groups_sync(&organization())
            .unwrap()
            .groups[0]
            .id,
        root,
        "the root made on conversion is saved, not made again"
    );
}

#[test]
fn a_stored_registry_that_breaks_a_group_rule_is_refused() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("auth/credentials.v1.json");
    {
        let (store, root, base) = store(&directory);
        change(&store, base, create("design", &root)).unwrap();
    }
    let mut value: serde_json::Value =
        serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
    let groups = value["groups"].as_array_mut().unwrap();
    let root = groups[0]["id"].clone();
    groups[0]["parentId"] = groups[1]["id"].clone();
    groups[1]["parentId"] = root;
    std::fs::write(&path, serde_json::to_vec(&value).unwrap()).unwrap();
    assert!(matches!(
        open_store(&path),
        Err(LocalStoreError::InvalidRegistry {
            fault: CredentialRegistryFault::InvalidState(RegistryInvariant::Groups),
            ..
        })
    ));
}

#[test]
fn a_transition_keeps_the_group_before_and_after_and_the_members_a_delete_took() {
    let directory = tempfile::tempdir().unwrap();
    let (store, root, base) = store(&directory);
    let revision = change(&store, base, create("design", &root)).unwrap();
    let revision = change(&store, revision, create("research", &root)).unwrap();
    let revision = change(
        &store,
        revision,
        GroupChange::Rename {
            id: id("design"),
            name: GroupName::new("Product").unwrap(),
        },
    )
    .unwrap();
    let revision = change(
        &store,
        revision,
        GroupChange::Move {
            id: id("design"),
            parent: id("research"),
        },
    )
    .unwrap();
    let revision = change(
        &store,
        revision,
        GroupChange::AddMember {
            id: id("design"),
            membership: MembershipId::new("reader-membership").unwrap(),
        },
    )
    .unwrap();
    change(&store, revision, GroupChange::Delete { id: id("design") }).unwrap();
    let registry = store.registry().unwrap();
    let transitions = &registry.as_ref().unwrap().group_transitions;
    let json = |index: usize| serde_json::to_value(&transitions[index]).unwrap();
    assert_eq!(json(0)["before"], serde_json::Value::Null);
    assert_eq!(json(0)["after"]["name"], "design");
    assert_eq!(json(2)["before"]["name"], "design");
    assert_eq!(json(2)["after"]["name"], "Product");
    assert_eq!(json(3)["before"]["parentId"], root.as_str());
    assert_eq!(json(3)["after"]["parentId"], "research");
    assert_eq!(json(5)["before"]["deleted"], false);
    assert_eq!(json(5)["after"]["deleted"], true);
    assert_eq!(
        json(5)["change"]["membershipIds"],
        serde_json::json!(["reader-membership"])
    );
}

/// A surface id is the registry's binding to the owner, so only offline
/// provisioning mints one: an ordinary member issued under that prefix would
/// otherwise count as the owner and could never be put in a group.
#[test]
fn only_surface_provisioning_mints_a_surface_id() {
    let directory = tempfile::tempdir().unwrap();
    let (store, _, _) = store(&directory);
    let mut by_membership = member_issue("surface-member", "surface-member-credential");
    by_membership.principal.id = "surface-reader".into();
    by_membership.membership.principal_id = "surface-reader".into();
    by_membership.membership.id = "surface:reader".into();
    assert!(matches!(
        store.issue_sync(by_membership),
        Err(LocalStoreError::Conflict)
    ));
    let mut by_principal = member_issue("surface-principal", "surface-principal-credential");
    by_principal.principal.id = "surface:reader".into();
    by_principal.membership.principal_id = "surface:reader".into();
    by_principal.membership.id = "surface-reader-membership".into();
    assert!(matches!(
        store.issue_sync(by_principal),
        Err(LocalStoreError::Conflict)
    ));
}

/// Saved history is checked on open: each change's before and after must be
/// one its change can make, chain one to the next, end at the group as saved,
/// and name an organization and initiator the registry knows.
#[test]
fn saved_group_history_that_does_not_add_up_is_refused() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("auth/credentials.v1.json");
    {
        let (store, root, base) = store(&directory);
        let revision = change(&store, base, create("design", &root)).unwrap();
        change(
            &store,
            revision,
            GroupChange::Rename {
                id: id("design"),
                name: GroupName::new("Product").unwrap(),
            },
        )
        .unwrap();
    }
    let saved: serde_json::Value = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
    type Tamper = fn(&mut serde_json::Value);
    let tampered: [(&str, Tamper); 5] = [
        ("a rename's after says deleted", |value| {
            value["groupTransitions"][1]["after"]["deleted"] = true.into();
        }),
        ("a rename's after is not its name", |value| {
            value["groupTransitions"][1]["after"]["name"] = "Other".into();
        }),
        ("a change does not follow the one before", |value| {
            value["groupTransitions"][1]["before"]["name"] = "Other".into();
        }),
        ("an unknown initiator", |value| {
            value["groupTransitions"][1]["initiator"]["id"] = "stranger".into();
        }),
        ("an unknown organization", |value| {
            value["groupTransitions"][1]["organizationId"] = "org-2".into();
        }),
    ];
    for (case, tamper) in tampered {
        let mut value = saved.clone();
        tamper(&mut value);
        std::fs::write(&path, serde_json::to_vec(&value).unwrap()).unwrap();
        assert!(
            matches!(
                open_store(&path),
                Err(LocalStoreError::InvalidRegistry {
                    fault: CredentialRegistryFault::InvalidState(RegistryInvariant::Groups),
                    ..
                })
            ),
            "{case}"
        );
    }
    std::fs::write(&path, serde_json::to_vec(&saved).unwrap()).unwrap();
    assert!(open_store(&path).is_ok());
}

#[test]
fn a_surface_closure_names_the_active_owner_it_stands_for() {
    let directory = tempfile::tempdir().unwrap();
    let (store, _, _) = store(&directory);
    store
        .provision_surface(
            "nessa-panel",
            "provision".into(),
            "panel".into(),
            vec!["sessions.history".into(), "artifacts.read".into()],
            105,
            Some(200),
        )
        .unwrap();
    let panel = PrincipalId::new("surface:nessa-panel").unwrap();
    let owner = PrincipalId::new("owner").unwrap();

    let panel_closure = group_store(&store)
        .closure(&organization(), &panel)
        .unwrap();
    assert_eq!(panel_closure.stands_for, Some(owner.clone()));

    let owner_closure = group_store(&store)
        .closure(&organization(), &owner)
        .unwrap();
    assert_eq!(owner_closure.stands_for, None);

    {
        let mut slot = store.slot().unwrap();
        let mut next = slot.as_ref().unwrap().clone();
        for membership in &mut next.memberships {
            if membership.principal_id == owner.as_str() {
                membership.state = MembershipStateDto::Disabled;
            }
        }
        *slot = Some(next.clone());
        store.publish_snapshot(next).unwrap();
    }
    let disabled_owner_closure = group_store(&store)
        .closure(&organization(), &panel)
        .unwrap();
    assert_eq!(disabled_owner_closure.stands_for, None);
}
