use nessa_auth::domain::{
    GroupChange, GroupId, GroupName, GroupRefusal, GroupTree, MembershipId, OrganizationId,
    MAX_GROUP_DEPTH,
};

fn id(value: &str) -> GroupId {
    GroupId::new(value).unwrap()
}

fn member(value: &str) -> MembershipId {
    MembershipId::new(value).unwrap()
}

fn name(value: &str) -> GroupName {
    GroupName::new(value).unwrap()
}

fn tree() -> GroupTree {
    GroupTree::new(
        OrganizationId::new("org").unwrap(),
        id("root"),
        name("Everyone"),
    )
}

fn create(tree: &GroupTree, group: &str, parent: &str) -> GroupTree {
    tree.apply(&GroupChange::Create {
        id: id(group),
        parent: id(parent),
        name: name(group),
    })
    .unwrap()
}

/// root > a > b, root > c
fn sample() -> GroupTree {
    let tree = create(&tree(), "a", "root");
    let tree = create(&tree, "b", "a");
    create(&tree, "c", "root")
}

#[test]
fn names_are_bounded_and_unambiguous() {
    assert!(GroupName::new("Design").is_ok());
    assert!(GroupName::new("").is_err());
    assert!(GroupName::new(" Design").is_err());
    assert!(GroupName::new("De\nsign").is_err());
    assert!(GroupName::new("é".repeat(80)).is_ok());
    assert!(GroupName::new("é".repeat(81)).is_err());
}

#[test]
fn the_root_is_never_moved_or_deleted() {
    let tree = sample();
    assert_eq!(
        tree.apply(&GroupChange::Delete { id: id("root") }),
        Err(GroupRefusal::RootFixed)
    );
    assert_eq!(
        tree.apply(&GroupChange::Move {
            id: id("root"),
            parent: id("c"),
        }),
        Err(GroupRefusal::RootFixed)
    );
}

#[test]
fn a_move_that_makes_a_cycle_is_refused() {
    assert_eq!(
        sample().apply(&GroupChange::Move {
            id: id("a"),
            parent: id("b"),
        }),
        Err(GroupRefusal::Cycle)
    );
    assert_eq!(
        sample().apply(&GroupChange::Move {
            id: id("a"),
            parent: id("a"),
        }),
        Err(GroupRefusal::Cycle)
    );
}

#[test]
fn a_chain_deeper_than_the_cap_is_refused() {
    let mut tree = tree();
    let mut parent = "root".to_owned();
    for depth in 2..=MAX_GROUP_DEPTH {
        let group = format!("g{depth}");
        tree = create(&tree, &group, &parent);
        parent = group;
    }
    assert_eq!(
        tree.apply(&GroupChange::Create {
            id: id("deep"),
            parent: id(&parent),
            name: name("deep"),
        }),
        Err(GroupRefusal::TooDeep)
    );
    // Moving a subtree under the deepest group is checked the same way.
    let tree = create(&tree, "side", "root");
    assert_eq!(
        tree.apply(&GroupChange::Move {
            id: id("side"),
            parent: id(&parent),
        }),
        Err(GroupRefusal::TooDeep)
    );
}

#[test]
fn a_group_with_children_is_not_deleted_and_a_deleted_id_is_not_reused() {
    let tree = sample();
    assert_eq!(
        tree.apply(&GroupChange::Delete { id: id("a") }),
        Err(GroupRefusal::HasChildren)
    );
    let tree = tree
        .apply(&GroupChange::AddMember {
            id: id("b"),
            membership: member("m"),
        })
        .unwrap();
    let tree = tree.apply(&GroupChange::Delete { id: id("b") }).unwrap();
    assert!(
        tree.members().is_empty(),
        "a deleted group keeps no members"
    );
    assert_eq!(
        tree.apply(&GroupChange::Create {
            id: id("b"),
            parent: id("root"),
            name: name("b"),
        }),
        Err(GroupRefusal::IdTaken)
    );
    assert_eq!(
        tree.apply(&GroupChange::Move {
            id: id("c"),
            parent: id("b"),
        }),
        Err(GroupRefusal::ParentNotFound)
    );
    assert!(tree.apply(&GroupChange::Delete { id: id("a") }).is_ok());
}

#[test]
fn membership_changes_are_exact() {
    let tree = sample();
    let added = tree
        .apply(&GroupChange::AddMember {
            id: id("b"),
            membership: member("m"),
        })
        .unwrap();
    assert_eq!(
        added.apply(&GroupChange::AddMember {
            id: id("b"),
            membership: member("m"),
        }),
        Err(GroupRefusal::AlreadyMember)
    );
    assert_eq!(
        tree.apply(&GroupChange::RemoveMember {
            id: id("b"),
            membership: member("m"),
        }),
        Err(GroupRefusal::NotMember)
    );
}

#[test]
fn the_root_holds_everyone_so_its_members_never_change() {
    let tree = sample();
    for change in [
        GroupChange::AddMember {
            id: id("root"),
            membership: member("m"),
        },
        GroupChange::RemoveMember {
            id: id("root"),
            membership: member("m"),
        },
    ] {
        assert_eq!(tree.apply(&change), Err(GroupRefusal::RootFixed));
    }
}

#[test]
fn the_closure_is_direct_groups_their_ancestors_and_the_root() {
    let tree = sample()
        .apply(&GroupChange::AddMember {
            id: id("b"),
            membership: member("m"),
        })
        .unwrap();
    assert_eq!(
        tree.closure(&member("m")),
        vec![id("root"), id("b"), id("a")]
    );
    assert_eq!(tree.closure(&member("other")), vec![id("root")]);
}

/// Every sequence of up to three changes over a small tree, applied from
/// every reachable tree: whatever is accepted keeps the whole tree valid, the
/// closure holds each group's parent, and nothing refused changes anything.
#[test]
fn every_short_sequence_of_changes_keeps_the_tree_valid() {
    let groups = ["root", "a", "b", "c", "n"];
    let mut changes = vec![];
    for g in groups {
        changes.push(GroupChange::Delete { id: id(g) });
        changes.push(GroupChange::Rename {
            id: id(g),
            name: name("x"),
        });
        changes.push(GroupChange::AddMember {
            id: id(g),
            membership: member("m"),
        });
        changes.push(GroupChange::RemoveMember {
            id: id(g),
            membership: member("m"),
        });
        for p in groups {
            changes.push(GroupChange::Move {
                id: id(g),
                parent: id(p),
            });
            changes.push(GroupChange::Create {
                id: id(g),
                parent: id(p),
                name: name(g),
            });
        }
    }
    let mut frontier = vec![sample()];
    let mut seen = 0;
    for _ in 0..3 {
        let mut next = vec![];
        for tree in &frontier {
            for change in &changes {
                match tree.apply(change) {
                    Ok(after) => {
                        after.check().unwrap();
                        assert!(
                            after.members().iter().all(|(group, _)| after
                                .groups()
                                .iter()
                                .any(|each| &each.id == group && each.parent.is_some())),
                            "nobody is stored in the root, which holds every person"
                        );
                        let closure = after.closure(&member("m"));
                        for group in after.groups() {
                            if closure.contains(&group.id) {
                                if let Some(parent) = &group.parent {
                                    assert!(closure.contains(parent));
                                }
                            }
                        }
                        next.push(after);
                    }
                    Err(_) => tree.check().unwrap(),
                }
                seen += 1;
            }
        }
        next.dedup();
        frontier = next;
    }
    assert!(seen > 10_000, "the search covered {seen} applications");
}
