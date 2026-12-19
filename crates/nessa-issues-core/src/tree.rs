//! Pure parent-child tree depth and cycle decisions.

pub const MAX_DEPTH: u32 = 8;
pub const WALK_LIMIT: u32 = 64;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(kani, derive(kani::Arbitrary))]
pub enum ParentRefusal {
    OwnParent,
    OtherProject,
    Cycle,
    TooDeep,
}

/// Computes `parent_depth + 1 + subtree_height` without overflowing `u32`.
pub fn combined_depth(parent_depth: u32, subtree_height: u32) -> Option<u32> {
    parent_depth.checked_add(1)?.checked_add(subtree_height)
}

/// Validates placing an issue (with `subtree_height` below it) under a parent at `parent_depth`.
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

/// Pure end-to-end parent-link validation given the ancestor chain of `parent`
/// (including `parent` itself).
pub fn validate_parent_link<Id: PartialEq>(
    child: Option<&Id>,
    parent: &Id,
    same_project: bool,
    ancestors: &[Id],
    subtree_height: u32,
) -> Result<u32, ParentRefusal> {
    if child == Some(parent) {
        return Err(ParentRefusal::OwnParent);
    }
    let loops = child.is_some_and(|c| ancestors.iter().any(|ancestor| ancestor == c));
    let parent_depth = u32::try_from(ancestors.len()).unwrap_or(u32::MAX);
    check_parent_placement(same_project, loops, parent_depth, subtree_height)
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

    #[test]
    fn validate_parent_link_checks_self_project_cycle_and_depth() {
        assert_eq!(
            validate_parent_link(Some(&1u8), &1u8, true, &[1], 0),
            Err(ParentRefusal::OwnParent)
        );
        assert_eq!(
            validate_parent_link(Some(&2u8), &1u8, false, &[1], 0),
            Err(ParentRefusal::OtherProject)
        );
        assert_eq!(
            validate_parent_link(Some(&2u8), &1u8, true, &[1, 3, 2], 0),
            Err(ParentRefusal::Cycle)
        );
        assert_eq!(
            validate_parent_link(Some(&2u8), &1u8, true, &[1, 3, 4], 2),
            Ok(6)
        );
        assert_eq!(
            validate_parent_link(Some(&2u8), &1u8, true, &[1, 3, 4], 5),
            Err(ParentRefusal::TooDeep)
        );
    }
}
