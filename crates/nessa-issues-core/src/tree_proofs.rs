use crate::tree::{
    check_parent_placement, combined_depth, validate_parent_link, ParentRefusal, MAX_DEPTH,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, kani::Arbitrary)]
struct NodeId(u8);

#[kani::proof]
fn proof_tree_depth_never_overflows_and_enforces_max_depth() {
    let same_project: bool = kani::any();
    let loops: bool = kani::any();
    let parent_depth: u32 = kani::any();
    let subtree_height: u32 = kani::any();

    let res = check_parent_placement(same_project, loops, parent_depth, subtree_height);
    match res {
        Ok(total) => {
            assert!(same_project);
            assert!(!loops);
            assert!(total >= 1 && total <= MAX_DEPTH);
            assert_eq!(combined_depth(parent_depth, subtree_height), Some(total));
            kani::cover!(total == MAX_DEPTH);
            kani::cover!(total < MAX_DEPTH);
        }
        Err(ParentRefusal::OtherProject) => {
            assert!(!same_project);
            kani::cover!(true);
        }
        Err(ParentRefusal::Cycle) => {
            assert!(same_project && loops);
            kani::cover!(true);
        }
        Err(ParentRefusal::TooDeep) => {
            assert!(same_project && !loops);
            match combined_depth(parent_depth, subtree_height) {
                None => kani::cover!(parent_depth == u32::MAX),
                Some(total) => {
                    assert!(total > MAX_DEPTH);
                    kani::cover!(total == MAX_DEPTH + 1);
                }
            }
        }
        Err(ParentRefusal::OwnParent) => unreachable!(),
    }
}

#[kani::proof]
#[kani::unwind(5)]
fn proof_validate_parent_link_rejects_self_and_cycles() {
    let child: Option<NodeId> = kani::any();
    let parent: NodeId = kani::any();
    let same_project: bool = kani::any();
    let ancestor_count: usize = kani::any();
    kani::assume(ancestor_count >= 1 && ancestor_count <= 3);
    let mut ancestors = [NodeId(0); 3];
    ancestors[0] = parent;
    for slot in ancestors.iter_mut().take(ancestor_count).skip(1) {
        *slot = kani::any();
    }
    let subtree_height: u32 = kani::any();

    let slice = &ancestors[..ancestor_count];
    let res = validate_parent_link(child.as_ref(), &parent, same_project, slice, subtree_height);

    if child == Some(parent) {
        assert_eq!(res, Err(ParentRefusal::OwnParent));
        kani::cover!(true);
    } else if !same_project {
        assert_eq!(res, Err(ParentRefusal::OtherProject));
    } else if let Some(c) = child {
        if slice.iter().any(|a| a == &c) {
            assert_eq!(res, Err(ParentRefusal::Cycle));
            kani::cover!(true);
        } else if let Ok(total) = res {
            assert!(total <= MAX_DEPTH);
            kani::cover!(true);
        }
    } else if let Ok(total) = res {
        assert!(total <= MAX_DEPTH);
        kani::cover!(true);
    }
}
