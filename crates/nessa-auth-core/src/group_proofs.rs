use crate::group::{
    check_group_members, check_group_structure, group_depth, GroupCore, GroupRefusal, GroupStatus,
};

#[kani::proof]
#[kani::unwind(4)]
fn proof_check_group_structure_enforces_root_uniqueness_and_acyclicity() {
    let org: u8 = kani::any();
    let max_depth: usize = kani::any();
    kani::assume(max_depth == 1 || max_depth == 2);

    let g0: GroupCore<u8, u8, ()> = kani::any();
    let g1: GroupCore<u8, u8, ()> = kani::any();
    let groups = [g0, g1];

    match check_group_structure(&org, &groups, max_depth) {
        Ok(()) => {
            assert_eq!(groups[0].organization, org);
            assert_eq!(groups[1].organization, org);
            assert_ne!(groups[0].id, groups[1].id);

            let r0 = groups[0].parent.is_none();
            let r1 = groups[1].parent.is_none();
            assert_eq!(usize::from(r0) + usize::from(r1), 1);

            if r0 {
                assert_eq!(groups[0].status, GroupStatus::Active);
            }
            if r1 {
                assert_eq!(groups[1].status, GroupStatus::Active);
            }

            // No active self-loops or 2-cycles.
            if groups[0].status == GroupStatus::Active {
                assert_ne!(groups[0].parent, Some(groups[0].id));
            }
            if groups[1].status == GroupStatus::Active {
                assert_ne!(groups[1].parent, Some(groups[1].id));
            }
            if groups[0].status == GroupStatus::Active && groups[1].status == GroupStatus::Active {
                assert!(!(groups[0].parent == Some(groups[1].id)
                    && groups[1].parent == Some(groups[0].id)));
            }

            kani::cover!(
                max_depth == 2
                    && groups[0].status == GroupStatus::Active
                    && groups[1].status == GroupStatus::Active
            );
            kani::cover!(
                groups[0].status == GroupStatus::Deleted
                    || groups[1].status == GroupStatus::Deleted
            );
        }
        Err(refusal) => {
            kani::cover!(refusal == GroupRefusal::RootFixed);
            kani::cover!(refusal == GroupRefusal::IdTaken);
            kani::cover!(refusal == GroupRefusal::ParentNotFound);
            kani::cover!(refusal == GroupRefusal::Cycle);
            kani::cover!(refusal == GroupRefusal::TooDeep);
        }
    }
}

#[kani::proof]
#[kani::unwind(4)]
fn proof_group_depth_counts_ancestors_to_root() {
    let org: u8 = 0;
    let g0 = GroupCore {
        id: 0u8,
        organization: org,
        parent: None,
        name: (),
        status: GroupStatus::Active,
    };
    let g1 = GroupCore {
        id: 1u8,
        organization: org,
        parent: Some(0u8),
        name: (),
        status: GroupStatus::Active,
    };
    let g2_parent: u8 = kani::any();
    kani::assume(g2_parent == 0 || g2_parent == 1);
    let g2 = GroupCore {
        id: 2u8,
        organization: org,
        parent: Some(g2_parent),
        name: (),
        status: GroupStatus::Active,
    };
    let groups = [g0, g1, g2];

    assert_eq!(group_depth(&groups, &0), 0);
    assert_eq!(group_depth(&groups, &1), 1);
    let d2 = group_depth(&groups, &2);
    assert_eq!(d2, if g2_parent == 0 { 1 } else { 2 });

    kani::cover!(d2 == 1);
    kani::cover!(d2 == 2);
}

#[kani::proof]
#[kani::unwind(4)]
fn proof_check_group_members_requires_active_group() {
    let g0: GroupCore<u8, u8, ()> = kani::any();
    let g1: GroupCore<u8, u8, ()> = kani::any();
    kani::assume(g0.id != g1.id);
    let groups = [g0, g1];

    let target_group: u8 = kani::any();
    let member_id: u8 = kani::any();
    let members = [(target_group, member_id)];

    let expected_active = (groups[0].id == target_group && groups[0].status == GroupStatus::Active)
        || (groups[1].id == target_group && groups[1].status == GroupStatus::Active);

    match check_group_members(&groups, &members) {
        Ok(()) => {
            assert!(expected_active);
            kani::cover!(true);
        }
        Err(GroupRefusal::NotFound) => {
            assert!(!expected_active);
            let is_deleted = (groups[0].id == target_group
                && groups[0].status == GroupStatus::Deleted)
                || (groups[1].id == target_group && groups[1].status == GroupStatus::Deleted);
            kani::cover!(is_deleted);
            kani::cover!(!is_deleted);
        }
        Err(_) => panic!("unexpected refusal"),
    }
}
