use crate::{has_release, Known};

const VERSIONS: usize = 4;
const KNOWN: usize = 3;

#[kani::proof]
#[kani::unwind(6)]
fn proof_pagebuild_001_has_release_only_through_versions_edited_from_it() {
    let versions: [u8; VERSIONS] = kani::any();
    let known: [Known<u8>; KNOWN] = kani::any();
    let release: Option<u8> = kani::any();
    let has = has_release(versions, release.as_ref(), &known);
    let taken = |digest: u8| known.iter().any(|one| one.taken && one.digest == digest);

    let mut expected = false;
    for at in 0..VERSIONS {
        let mut reached = true;
        for newer in 0..at {
            reached &= !taken(versions[newer]) && Some(versions[newer]) != release;
        }
        expected |= reached && Some(versions[at]) == release;
    }
    assert_eq!(has, expected);
    if release.is_none() {
        assert!(!has);
    }
    if taken(versions[0]) && Some(versions[0]) != release {
        assert!(!has);
    }
    kani::cover!(has && Some(versions[0]) != release);
    kani::cover!(!has && versions.iter().any(|one| Some(*one) == release));
    kani::cover!(!has && release.is_some() && !versions.iter().any(|one| Some(*one) == release));
}
