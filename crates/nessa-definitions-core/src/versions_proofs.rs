use crate::versions::{Refusal, Versions, MAX_VERSIONS};

fn any_versions() -> Versions {
    let (latest, in_use, archived): (u32, u32, bool) = kani::any();
    let versions = Versions::read(latest, in_use, archived);
    kani::assume(versions.is_some());
    versions.unwrap()
}

fn whole(versions: Versions) -> bool {
    Versions::read(versions.latest(), versions.in_use(), versions.archived()) == Some(versions)
}

#[kani::proof]
fn proof_defs_002_a_new_version_takes_the_next_number_and_leaves_the_one_in_use() {
    let before = any_versions();
    let seen: u32 = kani::any();
    match before.added(seen) {
        Ok(after) => {
            assert!(whole(after));
            assert!(after.latest() == before.latest() + 1);
            assert!(after.in_use() == before.in_use());
            assert!(seen == before.latest() && !before.archived());
            kani::cover!(after.in_use() < after.latest());
        }
        Err(Refusal::Moved { latest, .. }) => {
            assert!(seen != latest && latest == before.latest());
            kani::cover!(true);
        }
        Err(Refusal::Archived) => {
            assert!(before.archived());
            kani::cover!(true);
        }
        Err(Refusal::Full) => {
            assert!(before.latest() == MAX_VERSIONS);
            kani::cover!(true);
        }
        Err(Refusal::NoSuchVersion) => unreachable!(),
    }
}

#[kani::proof]
fn proof_defs_003_the_version_in_use_is_one_that_exists() {
    let before = any_versions();
    let (version, seen): (u32, u32) = kani::any();
    match before.used(version, seen) {
        Ok(after) => {
            assert!(whole(after));
            assert!(after.in_use() == version && before.has(version));
            assert!(after.latest() == before.latest());
            assert!(seen == before.in_use() && !before.archived());
            kani::cover!(version < before.in_use());
            kani::cover!(version > before.in_use());
        }
        Err(Refusal::NoSuchVersion) => {
            assert!(version == 0 || version > before.latest());
            kani::cover!(version == 0);
            kani::cover!(version > before.latest());
        }
        Err(Refusal::Moved { in_use, .. }) => {
            assert!(seen != in_use);
            kani::cover!(true);
        }
        Err(Refusal::Archived) => {
            assert!(before.archived());
            kani::cover!(true);
        }
        Err(Refusal::Full) => unreachable!(),
    }
}

#[kani::proof]
fn proof_defs_004_putting_away_and_back_changes_nothing_else() {
    let before = any_versions();
    let archived: bool = kani::any();
    let after = before.put_away(archived);
    assert!(whole(after));
    assert!(after.archived() == archived);
    assert!(after.latest() == before.latest() && after.in_use() == before.in_use());
    kani::cover!(before.archived() && !archived);
    kani::cover!(!before.archived() && archived);
}
