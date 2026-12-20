use crate::org_rule::{DirectoryListing, OrganizationRule};

#[kani::proof]
fn proof_org_rule_listing_and_sharing_invariants() {
    let a: OrganizationRule = kani::any();
    let b: OrganizationRule = kani::any();

    assert!(DirectoryListing::Listed < DirectoryListing::Hidden);
    assert_eq!(
        a == b,
        a.directory == b.directory
            && a.sharing_out == b.sharing_out
            && a.sharing_in == b.sharing_in
    );

    kani::cover!(a.directory == DirectoryListing::Listed && a.sharing_out && !a.sharing_in);
    kani::cover!(a.directory == DirectoryListing::Hidden && !a.sharing_out && a.sharing_in);
    kani::cover!(a == b);
    kani::cover!(a != b);
}
