use crate::{next_lock_again_step, CopyLock, KeyVersionLock, LockAgain, LockAgainStep, Wanted};

#[kani::proof]
#[kani::unwind(10)]
fn proof_acctkey_009_locking_again_ends_with_nothing_old_and_never_strands_a_copy() {
    let wanted = Wanted {
        account_key_version: 2,
        server_access: kani::any(),
        new_key_for_new_account_key: kani::any(),
    };
    let account = |old: bool| if old { 1 } else { 2 };
    let older = KeyVersionLock {
        version: 1,
        has_servers: kani::any(),
        account_key_version: account(kani::any()),
    };
    let mut newest = KeyVersionLock {
        version: 2,
        has_servers: kani::any(),
        account_key_version: account(kani::any()),
    };
    let mut held = [older; 3];
    let mut held_count: usize = if kani::any() { 1 } else { 0 };
    let had_older = held_count == 1;
    let mut copies = [0u8, 1].map(|artifact| CopyLock {
        artifact,
        key_version: if had_older && kani::any() { 1 } else { 2 },
        account_key_version: account(kani::any()),
    });
    let mut done = false;
    let mut steps = 0;
    while steps < 8 {
        let step = next_lock_again_step(LockAgain {
            newest,
            older: &held[..held_count],
            copies: &copies,
            wanted,
        });
        match step {
            None => {
                done = true;
                break;
            }
            Some(LockAgainStep::MakeKeyVersion) => {
                held[held_count] = newest;
                held_count += 1;
                newest = KeyVersionLock {
                    version: newest.version + 1,
                    has_servers: wanted.server_access && newest.has_servers,
                    account_key_version: 2,
                };
            }
            Some(LockAgainStep::SignKeyAgain) => newest.account_key_version = 2,
            Some(LockAgainStep::SealCopyAgain(artifact)) => {
                let copy = &mut copies[artifact as usize];
                assert!(copy.key_version != newest.version);
                copy.key_version = newest.version;
                copy.account_key_version = 2;
            }
            Some(LockAgainStep::SignCopyAgain(artifact)) => {
                let copy = &mut copies[artifact as usize];
                assert_eq!(copy.key_version, newest.version);
                copy.account_key_version = 2;
            }
            Some(LockAgainStep::AddServers) => {
                assert!(wanted.server_access);
                newest.has_servers = true;
            }
            Some(LockAgainStep::RemoveKeyVersion(version)) => {
                assert!(version != newest.version);
                assert!(copies.iter().all(|one| one.key_version != version));
                assert_eq!(held[0].version, version);
                held[0] = held[1];
                held[1] = held[2];
                held_count -= 1;
            }
        }
        steps += 1;
    }
    kani::cover!(steps == 5);
    assert!(done);
    assert_eq!(held_count, 0);
    assert_eq!(newest.has_servers, wanted.server_access);
    assert_eq!(newest.account_key_version, 2);
    assert!(copies
        .iter()
        .all(|one| one.key_version == newest.version && one.account_key_version == 2));
}
