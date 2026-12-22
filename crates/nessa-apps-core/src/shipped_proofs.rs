use crate::shipped::{is_shipped, ShippedVersion};

const MOST: usize = 3;

#[kani::proof]
#[kani::unwind(4)]
fn proof_plugin_018_shipped_only_for_its_listed_digest() {
    let apps: [u8; MOST] = kani::any();
    let digests: [u8; MOST] = kani::any();
    let count: usize = kani::any();
    kani::assume(count <= MOST);
    let list = [0, 1, 2].map(|index| ShippedVersion {
        app: apps[index],
        digest: digests[index],
        name: "",
        description: "",
    });
    let list = &list[..count];
    let app: u8 = kani::any();
    let digest: u8 = kani::any();
    let shipped = is_shipped(list, &app, &digest);
    kani::cover!(shipped);
    kani::cover!(!shipped && list.iter().any(|version| version.app == app));
    let mut listed = false;
    let mut index = 0;
    while index < count {
        listed |= apps[index] == app && digests[index] == digest;
        index += 1;
    }
    assert_eq!(shipped, listed);
}
