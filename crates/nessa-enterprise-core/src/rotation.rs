pub const SIGNATURE_BYTES: usize = 64;
pub const MAX_KEPT_ROTATIONS: usize = 8;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[cfg_attr(kani, derive(kani::Arbitrary))]
pub struct AuthorityRotationCore<K> {
    pub from: K,
    pub to: K,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct CheckedChainCore<'a, K> {
    pub rotations: &'a [(AuthorityRotationCore<K>, bool)],
    pub last_signed_view: bool,
}

pub fn can_rotate<K, P, D>(
    rotation: &AuthorityRotationCore<K>,
    is_pinned: P,
    is_dropped: D,
) -> bool
where
    P: Fn(&K) -> bool,
    D: Fn(&K) -> bool,
{
    is_pinned(&rotation.from) && !is_pinned(&rotation.to) && !is_dropped(&rotation.to)
}

pub fn is_behind_rotations<K: PartialEq, F>(chain: &CheckedChainCore<'_, K>, is_known: F) -> bool
where
    F: Fn(&K) -> bool,
{
    !chain.rotations.is_empty()
        && chain.last_signed_view
        && chain.rotations.iter().all(|(_, checks)| *checks)
        && chain
            .rotations
            .windows(2)
            .all(|pair| pair[0].0.to == pair[1].0.from)
        && chain
            .rotations
            .iter()
            .all(|(rotation, _)| !is_known(&rotation.from) && !is_known(&rotation.to))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rotation_rejects_self_unknown_and_dropped_targets() {
        let pinned = |k: &u8| *k == 2;
        let dropped = |k: &u8| *k == 1;
        assert!(can_rotate(
            &AuthorityRotationCore { from: 2, to: 3 },
            pinned,
            dropped
        ));
        assert!(!can_rotate(
            &AuthorityRotationCore { from: 2, to: 2 },
            pinned,
            dropped
        ));
        assert!(!can_rotate(
            &AuthorityRotationCore { from: 2, to: 1 },
            pinned,
            dropped
        ));
        assert!(!can_rotate(
            &AuthorityRotationCore { from: 1, to: 3 },
            pinned,
            dropped
        ));
        assert!(!can_rotate(
            &AuthorityRotationCore { from: 4, to: 5 },
            pinned,
            dropped
        ));
    }

    #[test]
    fn behind_rotations_requires_nonempty_linked_checked_unknown_chain() {
        let known = |k: &u8| *k == 1 || *k == 2;
        let good = [
            (AuthorityRotationCore { from: 3, to: 4 }, true),
            (AuthorityRotationCore { from: 4, to: 5 }, true),
        ];
        assert!(is_behind_rotations(
            &CheckedChainCore {
                rotations: &good,
                last_signed_view: true,
            },
            known
        ));
        assert!(!is_behind_rotations(
            &CheckedChainCore {
                rotations: &[],
                last_signed_view: true,
            },
            known
        ));
        assert!(!is_behind_rotations(
            &CheckedChainCore {
                rotations: &good,
                last_signed_view: false,
            },
            known
        ));
    }
}
