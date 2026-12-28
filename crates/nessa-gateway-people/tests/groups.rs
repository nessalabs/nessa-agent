use std::collections::BTreeMap;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use nessa_auth::{
    application::group_admin::GroupAdmin, application::group_admin::GroupAdminError,
    application::group_admin::GroupChangeOutcome, application::group_admin::GroupChangeRequest,
    application::group_admin::GroupMember, application::group_admin::GroupResources,
    application::group_admin::GroupsView, application::group_admin::OwnerReach,
    application::group_admin::OwnerWorkStores, application::group_admin::WorkStore,
};
use nessa_auth::{
    application::people_admin::PersonAdmin, application::people_admin::PersonAdminError,
    application::people_admin::PersonRenameRequest,
};
use nessa_auth::{
    application::ports::AccessError, application::ports::Clock, application::ports::PortFuture,
};
use nessa_auth::{
    domain::Group, domain::GroupChange, domain::GroupId, domain::GroupName, domain::GroupRefusal,
    domain::GroupStatus, domain::MembershipId, domain::MembershipRole, domain::OrganizationId,
    domain::Owner, domain::PersonName, domain::PrincipalId,
};
use nessa_contract_people::methods::{
    GroupsAddMember, GroupsCreate, GroupsDelete, GroupsList, GroupsListMembers,
    GroupsListMembersError, GroupsMove, GroupsRemoveMember, GroupsRename,
};
use nessa_contract_people::shapes::{GroupChangeResult, GroupsListMembersResult, GroupsListResult};
use nessa_gateway_frame::testing::{owner, person};
use nessa_gateway_frame::{Handle, Refused};
use nessa_gateway_people::{GroupsArea, WhoReaches};
use nessa_product_values::{ErrorCode, Method, SharedRefusal};
use serde_json::json;

#[derive(Default)]
struct Registry {
    fails: Mutex<Option<GroupAdminError>>,
    changed: Mutex<Vec<GroupChangeRequest>>,
}

impl GroupAdmin for Registry {
    fn owners<'a>(
        &'a self,
        _: &'a OrganizationId,
        _: &'a PrincipalId,
    ) -> PortFuture<'a, OwnerReach, AccessError> {
        Box::pin(async { Err(AccessError::Denied) })
    }

    fn groups<'a>(
        &'a self,
        organization: &'a OrganizationId,
    ) -> PortFuture<'a, GroupsView, GroupAdminError> {
        Box::pin(async move {
            assert_eq!(organization.as_str(), "acme");
            if let Some(error) = *self.fails.lock().unwrap() {
                return Err(error);
            }
            let named = |id: &str, parent: Option<&str>, name: &str| Group {
                id: group(id),
                organization: OrganizationId::new("acme").unwrap(),
                status: GroupStatus::Active,
                parent: parent.map(group),
                name: GroupName::new(name).unwrap(),
            };
            Ok(GroupsView {
                revision: 7,
                groups: vec![
                    named("design", Some("root"), "Design"),
                    named("root", None, "All"),
                ],
                members: vec![
                    member("ada-here", "ada", "Ada", MembershipRole::Admin),
                    member("ben-here", "ben", "Ben", MembershipRole::Member),
                ],
            })
        })
    }

    fn change<'a>(
        &'a self,
        request: GroupChangeRequest,
        _: &'a OwnerWorkStores,
    ) -> PortFuture<'a, GroupChangeOutcome, GroupAdminError> {
        Box::pin(async move {
            let revision = request.base_revision + 1;
            self.changed.lock().unwrap().push(request);
            match *self.fails.lock().unwrap() {
                Some(error) => Err(error),
                None => Ok(GroupChangeOutcome { revision }),
            }
        })
    }
}

#[derive(Default)]
struct Names(Option<(BTreeMap<&'static str, &'static str>, Option<u64>)>);

impl PersonAdmin for Names {
    fn rename<'a>(&'a self, _: PersonRenameRequest) -> PortFuture<'a, u64, PersonAdminError> {
        Box::pin(async { Err(PersonAdminError::Unavailable) })
    }

    fn names<'a>(
        &'a self,
        organization: &'a OrganizationId,
        people: &'a [PrincipalId],
    ) -> PortFuture<'a, BTreeMap<PrincipalId, PersonName>, PersonAdminError> {
        Box::pin(async move { Ok(self.names_with_revision(organization, people).await?.0) })
    }

    fn names_with_revision<'a>(
        &'a self,
        organization: &'a OrganizationId,
        people: &'a [PrincipalId],
    ) -> PortFuture<'a, (BTreeMap<PrincipalId, PersonName>, Option<u64>), PersonAdminError> {
        Box::pin(async move {
            assert_eq!(organization.as_str(), "acme");
            let (names, revision) = self.0.as_ref().ok_or(PersonAdminError::Unavailable)?;
            let named = |person: &PrincipalId| {
                let name = PersonName::new(*names.get(person.as_str())?).unwrap();
                Some((person.clone(), name))
            };
            Ok((people.iter().filter_map(named).collect(), *revision))
        })
    }
}

struct At(u64);

impl Clock for At {
    fn unix_seconds(&self) -> u64 {
        self.0
    }

    fn unix_milliseconds(&self) -> u64 {
        self.0 * 1_000
    }
}

#[derive(Default)]
struct Told(AtomicUsize);

impl WhoReaches for Told {
    fn may_have_changed(&self) {
        self.0.fetch_add(1, Ordering::SeqCst);
    }
}

struct OwnsNothing;

impl GroupResources for OwnsNothing {
    fn keeps(&self, _: &Owner) -> Result<Option<GroupRefusal>, AccessError> {
        Ok(None)
    }
}

struct World {
    registry: Arc<Registry>,
    told: Arc<Told>,
    area: GroupsArea,
}

fn world(names: Names) -> World {
    let (registry, told) = (Arc::new(Registry::default()), Arc::new(Told::default()));
    let nothing = || WorkStore::Open(Arc::new(OwnsNothing));
    World {
        area: GroupsArea {
            groups: registry.clone(),
            owned_work: OwnerWorkStores {
                conversations: nothing(),
                channels: nothing(),
                issues: nothing(),
                profiles: nothing(),
                artifacts: nothing(),
            },
            people: Arc::new(names),
            clock: Arc::new(At(50)),
            reaches: told.clone(),
        },
        registry,
        told,
    }
}

impl World {
    async fn ask<M: Method>(
        &self,
        params: serde_json::Value,
    ) -> Result<M::Answer, Refused<M::Error>>
    where
        GroupsArea: Handle<M>,
    {
        let caller = owner(person("ada", "acme"));
        let params = serde_json::from_value(params).unwrap();
        self.area.handle(&caller, params).await
    }

    async fn refuses<M: Method>(&self, params: serde_json::Value) -> Option<Refused<M::Error>>
    where
        GroupsArea: Handle<M>,
    {
        self.ask::<M>(params).await.err()
    }

    fn told(&self) -> usize {
        self.told.0.load(Ordering::SeqCst)
    }
}

fn group(id: &str) -> GroupId {
    GroupId::new(id).unwrap()
}

fn member(membership: &str, principal: &str, name: &str, role: MembershipRole) -> GroupMember {
    GroupMember {
        group: group("design"),
        membership: MembershipId::new(membership).unwrap(),
        principal: PrincipalId::new(principal).unwrap(),
        name: Some(PersonName::new(name).unwrap()),
        role,
    }
}

fn invalid<E>() -> Option<Refused<E>> {
    Some(Refused::Shared(SharedRefusal::InvalidRequest))
}

#[test]
fn every_group_method_has_its_handler() {
    let routes = world(Names::default()).area.routes();
    for name in nessa_contract_people::methods::names::ALL {
        assert_eq!(routes.answers(name), name.starts_with("groups."), "{name}");
    }
    assert!(routes.answers(nessa_contract_people::methods::names::GROUPS_LIST));
}

#[tokio::test]
async fn groups_are_listed_root_first_with_their_member_counts() {
    let world = world(Names::default());
    let listed: GroupsListResult = world.ask::<GroupsList>(json!({})).await.unwrap();
    assert_eq!(listed.revision, 7);
    let seen: Vec<_> = listed
        .items
        .iter()
        .map(|group| (group.group_id.as_str(), group.member_count))
        .collect();
    assert_eq!(seen, [("root", 0), ("design", 2)]);
}

#[tokio::test]
async fn members_carry_the_names_people_have_now() {
    let now = |revision| Names(Some((BTreeMap::from([("ben", "Ben K")]), revision)));
    for (names, revision, expected) in [
        (now(Some(9)), 9, ["Ada", "Ben K"]),
        (now(None), 7, ["Ada", "Ben K"]),
        (Names::default(), 7, ["Ada", "Ben"]),
    ] {
        let page: GroupsListMembersResult = world(names)
            .ask::<GroupsListMembers>(json!({ "groupId": "design" }))
            .await
            .unwrap();
        let seen: Vec<_> = page
            .items
            .iter()
            .map(|member| member.display_name.as_deref().unwrap())
            .collect();
        assert_eq!((page.revision, seen), (revision, expected.to_vec()));
    }
}

#[tokio::test]
async fn spec_group_011_members_carry_their_role() {
    let page: GroupsListMembersResult = world(Names::default())
        .ask::<GroupsListMembers>(json!({ "groupId": "design" }))
        .await
        .unwrap();
    let seen = serde_json::to_value(page).unwrap();
    assert_eq!(seen["items"][0]["role"], "admin");
    assert_eq!(seen["items"][1]["role"], "member");
}

#[tokio::test]
async fn an_empty_group_and_a_group_that_is_gone_are_told_apart() {
    let world = world(Names::default());
    let page = world
        .ask::<GroupsListMembers>(json!({ "groupId": "root" }))
        .await
        .unwrap();
    assert!(page.items.is_empty());
    assert_eq!(
        world
            .refuses::<GroupsListMembers>(json!({ "groupId": "gone" }))
            .await,
        Some(Refused::Because(GroupsListMembersError::GroupNotFound))
    );
}

#[tokio::test]
async fn each_change_reaches_the_registry_as_its_caller_asked_it() {
    let world = world(Names::default());
    let member = json!({ "ifRevision": 3, "groupId": "design", "membershipId": "ada-here" });
    let renamed: GroupChangeResult = world
        .ask::<GroupsRename>(json!({ "ifRevision": 3, "groupId": "design", "name": "Research" }))
        .await
        .unwrap();
    assert_eq!((renamed.revision, renamed.group_id.as_str()), (4, "design"));
    world
        .ask::<GroupsMove>(json!({ "ifRevision": 3, "groupId": "design", "parentId": "root" }))
        .await
        .unwrap();
    world
        .ask::<GroupsDelete>(json!({ "ifRevision": 3, "groupId": "design" }))
        .await
        .unwrap();
    world.ask::<GroupsAddMember>(member.clone()).await.unwrap();
    world.ask::<GroupsRemoveMember>(member).await.unwrap();
    let id = || group("design");
    let membership = || MembershipId::new("ada-here").unwrap();
    let asked = world.registry.changed.lock().unwrap();
    let changes: Vec<_> = asked.iter().map(|request| request.change.clone()).collect();
    assert_eq!(
        changes,
        [
            GroupChange::Rename {
                id: id(),
                name: GroupName::new("Research").unwrap()
            },
            GroupChange::Move {
                id: id(),
                parent: group("root")
            },
            GroupChange::Delete { id: id() },
            GroupChange::AddMember {
                id: id(),
                membership: membership()
            },
            GroupChange::RemoveMember {
                id: id(),
                membership: membership()
            },
        ]
    );
    assert!(asked.iter().all(|request| {
        (request.organization.as_str(), request.initiator.as_str()) == ("acme", "ada")
            && (request.base_revision, request.at) == (3, 50)
    }));
}

#[tokio::test]
async fn each_new_group_gets_an_id_of_its_own() {
    let world = world(Names::default());
    let params = json!({ "ifRevision": 3, "parentId": "root", "name": "Design" });
    let first = world.ask::<GroupsCreate>(params.clone()).await.unwrap();
    let second = world.ask::<GroupsCreate>(params).await.unwrap();
    assert_ne!(first.group_id, second.group_id);
    let asked = world.registry.changed.lock().unwrap();
    let expected = GroupChange::Create {
        id: group(&first.group_id),
        parent: group("root"),
        name: GroupName::new("Design").unwrap(),
    };
    assert_eq!(asked[0].change, expected);
}

#[tokio::test]
async fn an_id_or_a_name_no_group_holds_reaches_no_registry() {
    let world = world(Names::default());
    let change = |field: &str, value: &str| {
        let mut params = json!({ "ifRevision": 3, "groupId": "design" });
        params[field] = value.into();
        params
    };
    assert_eq!(
        world
            .refuses::<GroupsListMembers>(json!({ "groupId": "" }))
            .await,
        invalid()
    );
    assert_eq!(
        world
            .refuses::<GroupsRename>(change("name", " padded"))
            .await,
        invalid()
    );
    assert_eq!(
        world.refuses::<GroupsMove>(change("parentId", "")).await,
        invalid()
    );
    assert_eq!(
        world.refuses::<GroupsDelete>(change("groupId", "")).await,
        invalid()
    );
    assert_eq!(
        world
            .refuses::<GroupsAddMember>(change("membershipId", ""))
            .await,
        invalid()
    );
    assert_eq!(
        world
            .refuses::<GroupsRemoveMember>(change("membershipId", ""))
            .await,
        invalid()
    );
    let create = json!({ "ifRevision": 3, "parentId": "", "name": "Design" });
    assert_eq!(world.refuses::<GroupsCreate>(create).await, invalid());
    assert!(world.registry.changed.lock().unwrap().is_empty());
}

#[tokio::test]
async fn spec_livedoc_015_a_change_that_may_be_saved_asks_who_reaches_what() {
    let world = world(Names::default());
    let delete = || json!({ "ifRevision": 3, "groupId": "design" });
    world.ask::<GroupsList>(json!({})).await.unwrap();
    assert_eq!(world.told(), 0);
    world.ask::<GroupsDelete>(delete()).await.unwrap();
    assert_eq!(world.told(), 1);
    *world.registry.fails.lock().unwrap() = Some(GroupAdminError::Capacity);
    world.refuses::<GroupsDelete>(delete()).await.unwrap();
    assert_eq!(world.told(), 1);
    *world.registry.fails.lock().unwrap() = Some(GroupAdminError::Unavailable);
    world.refuses::<GroupsDelete>(delete()).await.unwrap();
    assert_eq!(world.told(), 2);
}

async fn ends<M: Method>(params: serde_json::Value, rules: &[(GroupRefusal, &str)])
where
    GroupsArea: Handle<M>,
    M::Error: PartialEq,
{
    let world = world(Names::default());
    let fails = |error| *world.registry.fails.lock().unwrap() = Some(error);
    let because = |refused: Option<Refused<M::Error>>| match refused {
        Some(Refused::Because(error)) => error.code(),
        Some(Refused::Shared(SharedRefusal::Unavailable)) => "unavailable",
        other => panic!("{} answered {other:?}", M::NAME),
    };
    for refusal in EVERY_RULE {
        let known = rules.iter().find(|(rule, _)| *rule == refusal);
        fails(GroupAdminError::Refused(refusal));
        assert_eq!(
            because(world.refuses::<M>(params.clone()).await),
            known.map_or("unavailable", |(_, code)| code),
            "{} {refusal:?}",
            M::NAME
        );
    }
    fails(GroupAdminError::Capacity);
    assert_eq!(
        because(world.refuses::<M>(params.clone()).await),
        "group_limit_reached"
    );
    fails(GroupAdminError::RevisionConflict { revision: 9 });
    let moved = Some(Refused::Shared(SharedRefusal::RevisionMoved {
        revision: Some(9),
    }));
    assert_eq!(world.refuses::<M>(params.clone()).await, moved);
    fails(GroupAdminError::Unavailable);
    match world.refuses::<M>(params).await {
        Some(Refused::UnknownShared(SharedRefusal::Unavailable)) => {}
        other => panic!("{} answered {other:?}", M::NAME),
    }
}

const EVERY_RULE: [GroupRefusal; 12] = [
    GroupRefusal::NotFound,
    GroupRefusal::ParentNotFound,
    GroupRefusal::RootFixed,
    GroupRefusal::Cycle,
    GroupRefusal::TooDeep,
    GroupRefusal::HasChildren,
    GroupRefusal::OwnsResources,
    GroupRefusal::Shared,
    GroupRefusal::MemberNotFound,
    GroupRefusal::AlreadyMember,
    GroupRefusal::NotMember,
    GroupRefusal::IdTaken,
];

#[tokio::test]
async fn spec_gwcall_002_a_group_refusal_says_whether_it_happened() {
    let gone = (GroupRefusal::NotFound, "group_not_found");
    let no_parent = (GroupRefusal::ParentNotFound, "group_parent_not_found");
    let root = (GroupRefusal::RootFixed, "group_root_fixed");
    let deep = (GroupRefusal::TooDeep, "group_too_deep");
    let nobody = (GroupRefusal::MemberNotFound, "group_member_not_found");
    let member = json!({ "ifRevision": 3, "groupId": "design", "membershipId": "ada-here" });
    ends::<GroupsCreate>(
        json!({ "ifRevision": 3, "parentId": "root", "name": "Design" }),
        &[no_parent, deep, nobody],
    )
    .await;
    ends::<GroupsRename>(
        json!({ "ifRevision": 3, "groupId": "design", "name": "Research" }),
        &[gone, nobody],
    )
    .await;
    let cycle = (GroupRefusal::Cycle, "group_cycle");
    ends::<GroupsMove>(
        json!({ "ifRevision": 3, "groupId": "design", "parentId": "root" }),
        &[gone, no_parent, root, cycle, deep, nobody],
    )
    .await;
    ends::<GroupsDelete>(
        json!({ "ifRevision": 3, "groupId": "design" }),
        &[
            gone,
            root,
            (GroupRefusal::HasChildren, "group_has_children"),
            (GroupRefusal::OwnsResources, "group_owns_resources"),
            (GroupRefusal::Shared, "group_has_shares"),
            nobody,
        ],
    )
    .await;
    let already = (GroupRefusal::AlreadyMember, "group_member_exists");
    ends::<GroupsAddMember>(member.clone(), &[gone, root, already, nobody]).await;
    let not_in_it = (GroupRefusal::NotMember, "group_not_member");
    ends::<GroupsRemoveMember>(member, &[gone, root, not_in_it, nobody]).await;
}

#[tokio::test]
async fn a_read_that_fails_says_the_store_is_unavailable() {
    let world = world(Names::default());
    *world.registry.fails.lock().unwrap() = Some(GroupAdminError::Unavailable);
    assert_eq!(
        world.refuses::<GroupsList>(json!({})).await,
        Some(Refused::Shared(SharedRefusal::Unavailable))
    );
    assert_eq!(
        world
            .refuses::<GroupsListMembers>(json!({ "groupId": "design" }))
            .await,
        Some(Refused::Shared(SharedRefusal::Unavailable))
    );
}
