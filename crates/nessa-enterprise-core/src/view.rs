use crate::revision::Revision;

pub const DEFAULT_MAX_AGE_MS: u64 = 10 * 60 * 1000;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[cfg_attr(kani, derive(kani::Arbitrary))]
pub enum Dropped {
    UnknownKey,
    OtherEnterprise,
    OtherOrganization,
    Older,
    NotNewer,
    BehindRotations,
}

impl Dropped {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::UnknownKey => "view_unknown_key",
            Self::OtherEnterprise => "view_other_enterprise",
            Self::OtherOrganization => "view_other_organization",
            Self::Older => "view_older",
            Self::NotNewer => "view_not_newer",
            Self::BehindRotations => "view_behind_rotations",
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[cfg_attr(kani, derive(kani::Arbitrary))]
pub struct HeldRevision {
    pub revision: Revision,
    pub issued_at_ms: u64,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[cfg_attr(kani, derive(kani::Arbitrary))]
pub struct ViewStamp<E, O> {
    pub enterprise: E,
    pub organization: O,
    pub revision: Revision,
    pub issued_at_ms: u64,
}

pub const fn is_fresh(issued_at_ms: u64, max_age_ms: u64, now_ms: u64) -> bool {
    now_ms.saturating_sub(issued_at_ms) <= max_age_ms
}

pub fn is_not_modified<E: PartialEq>(
    held_enterprise: &E,
    held_revision: Revision,
    held_issued_at_ms: u64,
    current_enterprise: &E,
    current_revision: Revision,
    now_ms: u64,
    max_age_ms: u64,
) -> bool {
    held_enterprise == current_enterprise
        && held_revision == current_revision
        && now_ms.saturating_sub(held_issued_at_ms) < max_age_ms / 2
}

pub fn check_view_acceptance<E: PartialEq, O: PartialEq>(
    held: Option<HeldRevision>,
    incoming: &ViewStamp<E, O>,
    signer_pinned: bool,
    pinned_enterprise: &E,
    pinned_organization: &O,
) -> Result<(), Dropped> {
    if !signer_pinned {
        return Err(Dropped::UnknownKey);
    }
    if incoming.enterprise != *pinned_enterprise {
        return Err(Dropped::OtherEnterprise);
    }
    if incoming.organization != *pinned_organization {
        return Err(Dropped::OtherOrganization);
    }
    if let Some(held) = held {
        if incoming.revision < held.revision {
            return Err(Dropped::Older);
        }
        if incoming.revision == held.revision && incoming.issued_at_ms <= held.issued_at_ms {
            return Err(Dropped::NotNewer);
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rev(value: u64) -> Revision {
        Revision::new(value).unwrap()
    }

    #[test]
    fn freshness_boundary_and_u64_max() {
        assert!(is_fresh(100, 50, 150));
        assert!(!is_fresh(100, 50, 151));
        assert!(is_fresh(100, 50, 50));
        assert!(is_fresh(u64::MAX, u64::MAX, u64::MAX));
        assert!(is_fresh(0, u64::MAX, u64::MAX));
        assert!(!is_fresh(0, u64::MAX - 1, u64::MAX));
    }

    #[test]
    fn view_acceptance_fences_revisions_and_identity() {
        let held = Some(HeldRevision {
            revision: rev(5),
            issued_at_ms: 100,
        });
        let stamp = |e: u8, o: u8, r: u64, t: u64| ViewStamp {
            enterprise: e,
            organization: o,
            revision: rev(r),
            issued_at_ms: t,
        };
        assert_eq!(
            check_view_acceptance(held, &stamp(1, 2, 6, 50), false, &1, &2),
            Err(Dropped::UnknownKey)
        );
        assert_eq!(
            check_view_acceptance(held, &stamp(9, 2, 6, 50), true, &1, &2),
            Err(Dropped::OtherEnterprise)
        );
        assert_eq!(
            check_view_acceptance(held, &stamp(1, 9, 6, 50), true, &1, &2),
            Err(Dropped::OtherOrganization)
        );
        assert_eq!(
            check_view_acceptance(held, &stamp(1, 2, 4, 500), true, &1, &2),
            Err(Dropped::Older)
        );
        assert_eq!(
            check_view_acceptance(held, &stamp(1, 2, 5, 100), true, &1, &2),
            Err(Dropped::NotNewer)
        );
        assert_eq!(
            check_view_acceptance(held, &stamp(1, 2, 5, 101), true, &1, &2),
            Ok(())
        );
        assert_eq!(
            check_view_acceptance(held, &stamp(1, 2, 6, 1), true, &1, &2),
            Ok(())
        );
    }
}
