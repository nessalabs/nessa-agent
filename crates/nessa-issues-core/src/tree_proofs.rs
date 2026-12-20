use crate::tree::{check_parent_placement, combined_depth, ParentRefusal, MAX_DEPTH};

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
    }
}
