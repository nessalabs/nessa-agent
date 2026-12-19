use crate::owner::{OwnerCore, OwnerRefCore};

#[kani::proof]
#[kani::unwind(8)]
fn proof_owner_core_accessors_and_kind() {
    let org: u8 = kani::any();
    let subject: OwnerRefCore<u8, u8> = kani::any();
    let owner = OwnerCore::new(org, subject.clone());

    assert_eq!(*owner.organization(), org);
    assert_eq!(owner.subject(), &subject);

    match &subject {
        OwnerRefCore::Person(p) => {
            assert_eq!(subject.kind(), "person");
            assert_eq!(OwnerCore::person(org, *p), owner);
            kani::cover!(true);
        }
        OwnerRefCore::Group(_) => {
            assert_eq!(subject.kind(), "group");
            kani::cover!(true);
        }
    }
}
