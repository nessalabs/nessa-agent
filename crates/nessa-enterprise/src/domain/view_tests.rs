use super::*;
use crate::domain::{
    ClientId, EnterpriseName, EnterpriseOfOne, Issuer, MembershipSource, SIGNATURE_BYTES,
};

fn key(seed: u8) -> DeviceKey {
    DeviceKey::new([seed; DeviceKey::LENGTH])
}

fn enterprise(name: &str) -> EnterpriseId {
    EnterpriseId::new(name).unwrap()
}

fn org(name: &str) -> OrganizationId {
    OrganizationId::new(name).unwrap()
}

fn view_at(revision: u64, issued_at_ms: u64) -> EnterpriseView {
    let record = EnterpriseRecord::of_one(EnterpriseOfOne {
        id: enterprise("ent-e"),
        name: EnterpriseName::new("o1").unwrap(),
        identity: IdentitySource {
            issuer: Issuer::new("https://sign-in.example").unwrap(),
            client: ClientId::new("nessa").unwrap(),
            membership: MembershipSource::TokenClaim,
        },
        organization: org("o1"),
        organization_name: OrgName::new("o1").unwrap(),
        keys: OrgKeys::new(vec![key(9)]).unwrap(),
        origin: None,
    });
    let mut parts = view_for(&record, &org("o1"), issued_at_ms, DEFAULT_MAX_AGE_MS)
        .unwrap()
        .into_parts();
    parts.revision = Revision::new(revision).unwrap();
    EnterpriseView::new(parts)
}

fn changed(view: EnterpriseView, change: impl FnOnce(&mut ViewParts)) -> EnterpriseView {
    let mut parts = view.into_parts();
    change(&mut parts);
    EnterpriseView::new(parts)
}

fn signed(from: u8, to: u8) -> SignedRotation {
    SignedRotation {
        rotation: AuthorityRotation {
            from: key(from),
            to: key(to),
        },
        signature: [0; SIGNATURE_BYTES],
    }
}

#[test]
fn an_organization_applies_only_a_newer_view_under_a_pinned_key() {
    let pinned = PinnedKeys::new(enterprise("ent-e"), org("o1"), [key(1)]);
    let held = view_at(5, 100);
    let applied = |incoming: &EnterpriseView, signer: u8| {
        apply_view(Some(&held), incoming, &key(signer), &pinned)
    };
    assert_eq!(
        applied(&view_at(6, 50), 2),
        ViewApplied::Dropped(Dropped::UnknownKey)
    );
    assert_eq!(
        applied(&view_at(4, 500), 1),
        ViewApplied::Dropped(Dropped::Older)
    );
    assert_eq!(
        applied(&view_at(5, 100), 1),
        ViewApplied::Dropped(Dropped::NotNewer)
    );
    assert!(matches!(
        applied(&view_at(5, 101), 1),
        ViewApplied::Applied(_)
    ));
    assert!(matches!(
        applied(&view_at(6, 1), 1),
        ViewApplied::Applied(_)
    ));
    let other = changed(view_at(6, 200), |parts| {
        parts.enterprise = enterprise("ent-other");
    });
    assert_eq!(
        applied(&other, 1),
        ViewApplied::Dropped(Dropped::OtherEnterprise)
    );
    assert!(matches!(
        apply_view(None, &view_at(1, 1), &key(1), &pinned),
        ViewApplied::Applied(_)
    ));
    let first_of_other_enterprise = changed(view_at(1, 1), |parts| {
        parts.enterprise = enterprise("ent-other");
    });
    assert_eq!(
        apply_view(None, &first_of_other_enterprise, &key(1), &pinned),
        ViewApplied::Dropped(Dropped::OtherEnterprise)
    );
    let sibling = changed(view_at(1, 1), |parts| parts.organization = org("o2"));
    assert_eq!(
        apply_view(None, &sibling, &key(1), &pinned),
        ViewApplied::Dropped(Dropped::OtherOrganization)
    );
}

#[test]
fn a_rotation_replaces_the_pinned_keys_only_from_a_pinned_key() {
    let pinned = PinnedKeys::new(enterprise("ent-e"), org("o1"), [key(1)]);
    let rotated = pinned.rotated(&signed(1, 2).rotation).unwrap();
    assert!(rotated.contains(&key(2)));
    assert!(!rotated.contains(&key(1)));
    assert_eq!(rotated.dropped().copied().collect::<Vec<_>>(), [key(1)]);
    assert_eq!(rotated.enterprise(), pinned.enterprise());
    assert_eq!(rotated.organization(), pinned.organization());
    assert_eq!(pinned.rotated(&signed(3, 4).rotation), None);
    assert_eq!(rotated.rotated(&signed(1, 5).rotation), None);
    assert_eq!(rotated.rotated(&signed(2, 1).rotation), None);
}

#[test]
fn a_dropped_key_is_never_pinned_again() {
    let restored = PinnedKeys::restored(enterprise("ent-e"), org("o1"), [key(1), key(2)], [key(1)]);
    assert!(!restored.contains(&key(1)));
    assert!(restored.contains(&key(2)));
}

#[test]
fn an_organization_is_behind_only_past_a_checked_linked_chain_that_names_no_key_it_knows() {
    let pinned = PinnedKeys::new(enterprise("ent-e"), org("o1"), [key(1)])
        .rotated(&signed(1, 2).rotation)
        .unwrap();
    let chain = |pairs: &[(u8, u8, bool)]| -> Vec<(AuthorityRotation, bool)> {
        pairs
            .iter()
            .map(|&(from, to, checks)| (signed(from, to).rotation, checks))
            .collect()
    };
    let judge = |rotations: &[(AuthorityRotation, bool)], last_signed_view: bool| {
        pinned.behind(&CheckedChain {
            rotations,
            last_signed_view,
        })
    };
    assert!(judge(&chain(&[(3, 4, true), (4, 5, true)]), true));
    assert!(!judge(&[], true));
    assert!(!judge(&chain(&[(3, 4, true), (4, 5, true)]), false));
    assert!(!judge(&chain(&[(3, 4, false), (4, 5, true)]), true));
    assert!(!judge(&chain(&[(3, 4, true), (5, 6, true)]), true));
    assert!(!judge(&chain(&[(2, 3, true)]), true));
    assert!(!judge(&chain(&[(1, 3, true)]), true));
    assert!(!judge(&chain(&[(3, 1, true)]), true));
}
