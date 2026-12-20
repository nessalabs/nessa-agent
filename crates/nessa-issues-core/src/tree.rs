pub const MAX_DEPTH: u32 = 8;
pub const WALK_LIMIT: u32 = 64;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(kani, derive(kani::Arbitrary))]
pub enum ParentRefusal {
    OtherProject,
    Cycle,
    TooDeep,
}

pub fn combined_depth(parent_depth: u32, subtree_height: u32) -> Option<u32> {
    parent_depth.checked_add(1)?.checked_add(subtree_height)
}

pub fn check_parent_placement(
    same_project: bool,
    loops: bool,
    parent_depth: u32,
    subtree_height: u32,
) -> Result<u32, ParentRefusal> {
    if !same_project {
        return Err(ParentRefusal::OtherProject);
    }
    if loops {
        return Err(ParentRefusal::Cycle);
    }
    match combined_depth(parent_depth, subtree_height) {
        Some(total) if total <= MAX_DEPTH => Ok(total),
        _ => Err(ParentRefusal::TooDeep),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn combined_depth_rejects_overflow_and_enforces_max_depth() {
        assert_eq!(combined_depth(u32::MAX, 0), None);
        assert_eq!(combined_depth(u32::MAX - 1, 1), None);
        assert_eq!(combined_depth(0, u32::MAX), None);
        assert_eq!(
            check_parent_placement(false, false, 1, 0),
            Err(ParentRefusal::OtherProject)
        );
        assert_eq!(
            check_parent_placement(true, true, 1, 0),
            Err(ParentRefusal::Cycle)
        );
        assert_eq!(
            check_parent_placement(true, false, u32::MAX, 0),
            Err(ParentRefusal::TooDeep)
        );
        assert_eq!(
            check_parent_placement(true, false, MAX_DEPTH, 0),
            Err(ParentRefusal::TooDeep)
        );
        assert_eq!(
            check_parent_placement(true, false, MAX_DEPTH - 1, 0),
            Ok(MAX_DEPTH)
        );
    }
}
