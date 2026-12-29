use crate::{next_lock_again_step, CopyLock, KeyVersionLock, LockAgain, LockAgainStep, Wanted};

const LATEST: u32 = 3;
const SKIPPED: u32 = 2;

fn any_account_key() -> u32 {
    let version: u32 = kani::any();
    kani::assume((1..=LATEST).contains(&version));
    version
}

fn any_lock(version: u32) -> KeyVersionLock {
    KeyVersionLock {
        version,
        has_servers: kani::any(),
        account_key_version: any_account_key(),
    }
}

fn left_to_do(
    newest: &KeyVersionLock,
    held_count: usize,
    copies: &[CopyLock<u8>; 2],
    wanted: &Wanted<'_>,
) -> usize {
    let is_old = newest.account_key_version != LATEST;
    let needs_new = newest.account_key_version == SKIPPED
        || (newest.has_servers && !wanted.server_access)
        || (is_old && wanted.new_key_for_new_account_key);
    let of_copy = |copy: &CopyLock<u8>| match copy.key_version == newest.version {
        false => 2,
        true => usize::from(copy.account_key_version != LATEST),
    };
    usize::from(needs_new) * 100
        + usize::from(is_old) * 20
        + of_copy(&copies[0])
        + of_copy(&copies[1])
        + held_count
        + usize::from(wanted.server_access && !newest.has_servers)
}

#[kani::proof]
#[kani::unwind(5)]
fn proof_acctkey_009_locking_again_ends_with_nothing_old_and_never_strands_a_copy() {
    let again = locks_again(&[]);
    kani::cover!(again.step.is_none());
    kani::cover!(again.step == Some(LockAgainStep::MakeKeyVersion));
    kani::cover!(matches!(
        again.step,
        Some(LockAgainStep::RemoveKeyVersion(_))
    ));
    kani::cover!(matches!(again.step, Some(LockAgainStep::UploadCopyAgain(_))) && again.older == 1);
    assert!(again.step.is_none() || again.left_after < again.left_before);
}

#[kani::proof]
#[kani::unwind(5)]
fn proof_acctkey_009_a_key_that_does_not_open_yet_strands_no_copy() {
    let again = locks_again(&[1]);
    kani::cover!(again.step.is_none());
    kani::cover!(again.step == Some(LockAgainStep::MakeKeyVersion));
    kani::cover!(matches!(
        again.step,
        Some(LockAgainStep::RemoveKeyVersion(_))
    ));
    kani::cover!(matches!(again.step, Some(LockAgainStep::UploadCopyAgain(_))) && again.older == 1);
    assert!(again.step.is_none() || again.left_after < again.left_before);
}

struct Again {
    older: usize,
    step: Option<LockAgainStep<u8>>,
    left_before: usize,
    left_after: usize,
}

fn locks_again(unread: &[u32]) -> Again {
    let is_unread = !unread.is_empty();
    let wanted = Wanted {
        account_key_version: LATEST,
        earlier_account_keys: &[1],
        unread_account_keys: unread,
        server_access: kani::any(),
        new_key_for_new_account_key: kani::any(),
    };
    let held = [any_lock(1), any_lock(2)];
    let mut held_count: usize = kani::any();
    kani::assume(held_count <= 2);
    let mut newest = any_lock(3);
    let mut copies = [0u8, 1].map(|artifact| {
        let key_version: u32 = kani::any();
        kani::assume(key_version == 3 || (1..=held_count as u32).contains(&key_version));
        CopyLock {
            artifact,
            key_version,
            account_key_version: any_account_key(),
        }
    });
    let is_lost = |copy: &CopyLock<u8>| {
        let lock = match copy.key_version {
            1 => held[0],
            2 => held[1],
            _ => newest,
        };
        copy.account_key_version == SKIPPED
            || lock.account_key_version == SKIPPED
            || (is_unread && copy.key_version != 3 && lock.account_key_version == 1)
    };
    let is_lost = [is_lost(&copies[0]), is_lost(&copies[1])];
    let older = held_count;
    let left_before = left_to_do(&newest, held_count, &copies, &wanted);

    let step = next_lock_again_step(&LockAgain {
        newest,
        older: &held[..held_count],
        copies: &copies,
        wanted,
    });

    match step {
        None => {
            assert_eq!(held_count, 0);
            assert_eq!(newest.has_servers, wanted.server_access);
            assert_eq!(newest.account_key_version, LATEST);
            assert!(copies[0].key_version == 3 && copies[0].account_key_version == LATEST);
            assert!(copies[1].key_version == 3 && copies[1].account_key_version == LATEST);
        }
        Some(LockAgainStep::MakeKeyVersion) => {
            held_count += 1;
            newest = KeyVersionLock {
                version: 4,
                has_servers: wanted.server_access && newest.has_servers,
                account_key_version: LATEST,
            };
        }
        Some(LockAgainStep::SignKeyAgain) => {
            assert!(newest.account_key_version != SKIPPED);
            newest.account_key_version = LATEST;
        }
        Some(LockAgainStep::SealCopyAgain(artifact)) => {
            let at = artifact as usize;
            assert!(!is_lost[at] && copies[at].key_version != newest.version);
            copies[at].key_version = newest.version;
            copies[at].account_key_version = LATEST;
        }
        Some(LockAgainStep::SignCopyAgain(artifact)) => {
            let at = artifact as usize;
            assert!(!is_lost[at] && copies[at].key_version == newest.version);
            copies[at].account_key_version = LATEST;
        }
        Some(LockAgainStep::UploadCopyAgain(artifact)) => {
            let at = artifact as usize;
            assert!(is_lost[at]);
            copies[at].key_version = newest.version;
            copies[at].account_key_version = LATEST;
        }
        Some(LockAgainStep::AddServers) => {
            assert!(wanted.server_access);
            newest.has_servers = true;
        }
        Some(LockAgainStep::RemoveKeyVersion(version)) => {
            assert!((1..=held_count as u32).contains(&version));
            assert!(copies[0].key_version != version && copies[1].key_version != version);
            held_count -= 1;
        }
    }
    Again {
        older,
        step,
        left_before,
        left_after: left_to_do(&newest, held_count, &copies, &wanted),
    }
}
