//! Each transition of docs/state/services/gateway/app-package-transfer.md,
//! against the store itself and a clock the test moves.
use std::time::Duration;

use tokio::time::Instant;

use sha2::{Digest, Sha256};

use std::sync::Arc;

use super::*;
use crate::installed_apps::infrastructure::CedarTransferPolicyEvaluator;

fn owner(principal: &str) -> TransferOwner {
    TransferOwner {
        organization_id: "org".into(),
        principal_id: principal.into(),
    }
}

/// The store as composition builds it: every ownership check goes through
/// the Cedar policy.
fn store() -> Transfers {
    Transfers::new(Arc::new(CedarTransferPolicyEvaluator::new().unwrap()))
}

/// A policy that cannot answer.
struct Unavailable;

impl TransferPolicyEvaluator for Unavailable {
    fn may_use(
        &self,
        _caller: &TransferOwner,
        _owner: &TransferOwner,
    ) -> Result<TransferAnswer, TransferPolicyUnavailable> {
        Err(TransferPolicyUnavailable)
    }
}

fn digest(bytes: &[u8]) -> String {
    hex::encode(Sha256::digest(bytes))
}

fn begun(transfers: &mut Transfers, bytes: &[u8], now: Instant) -> String {
    transfers
        .begin(owner("a"), bytes.len() as u64, &digest(bytes), now)
        .unwrap()
}

#[test]
fn parts_in_order_complete_and_are_used_once() {
    let now = Instant::now();
    let mut transfers = store();
    let bytes: Vec<u8> = (0..(MAX_TRANSFER_PART_BYTES * 2 + 7))
        .map(|index| index as u8)
        .collect();
    let id = begun(&mut transfers, &bytes, now);
    let mut offset = 0;
    for part in bytes.chunks(MAX_TRANSFER_PART_BYTES) {
        let last = offset as usize + part.len() == bytes.len();
        let written = transfers
            .write(&owner("a"), &id, offset, part, last, now)
            .unwrap();
        offset += part.len() as u64;
        assert_eq!(
            written,
            Written {
                received: offset,
                complete: last
            }
        );
    }
    assert_eq!(
        transfers.write(&owner("a"), &id, offset, b"x", true, now),
        Err(TransferError::Mismatch),
        "a part after the last is refused",
    );
    assert_eq!(
        transfers.take(&owner("a"), &id, now).unwrap(),
        bytes,
        "and changed nothing"
    );
    assert_eq!(
        transfers.take(&owner("a"), &id, now),
        Err(TransferError::NotFound),
        "its one use ended it",
    );
}

#[test]
fn a_held_answer_reads_back_whole_and_ends_at_its_last_range() {
    let now = Instant::now();
    let mut transfers = store();
    let bytes: Vec<u8> = (0..(MAX_TRANSFER_PART_BYTES + 5))
        .map(|index| index as u8)
        .collect();
    let held = transfers.hold(owner("a"), bytes.clone(), now).unwrap();
    assert_eq!(held.size, bytes.len() as u64);
    assert_eq!(held.digest, digest(&bytes));
    let mut read = transfers
        .read(
            &owner("a"),
            &held.transfer_id,
            0,
            MAX_TRANSFER_PART_BYTES,
            now,
        )
        .unwrap();
    assert_eq!(
        transfers
            .read(&owner("a"), &held.transfer_id, 0, 2, now)
            .unwrap(),
        bytes[..2],
        "a range short of the end can be read again",
    );
    read.extend(
        transfers
            .read(
                &owner("a"),
                &held.transfer_id,
                read.len() as u64,
                MAX_TRANSFER_PART_BYTES,
                now,
            )
            .unwrap(),
    );
    assert_eq!(read, bytes);
    assert_eq!(
        transfers.read(&owner("a"), &held.transfer_id, 0, 2, now),
        Err(TransferError::NotFound),
        "the last range ended it",
    );
}

#[test]
fn a_part_out_of_order_or_past_the_size_ends_the_transfer() {
    let now = Instant::now();
    let mut transfers = store();
    for (offset, part) in [(1, &b"bc"[..]), (0, &b"abcd"[..])] {
        let id = begun(&mut transfers, b"abc", now);
        assert_eq!(
            transfers.write(&owner("a"), &id, offset, part, false, now),
            Err(TransferError::Mismatch)
        );
        assert_eq!(
            transfers.write(&owner("a"), &id, 0, b"abc", true, now),
            Err(TransferError::NotFound),
            "it ended",
        );
    }
}

#[test]
fn a_whole_of_another_digest_or_size_ends_the_transfer() {
    let now = Instant::now();
    let mut transfers = store();
    let id = begun(&mut transfers, b"abc", now);
    assert_eq!(
        transfers.write(&owner("a"), &id, 0, b"abd", true, now),
        Err(TransferError::Mismatch)
    );
    assert_eq!(
        transfers.take(&owner("a"), &id, now),
        Err(TransferError::NotFound)
    );
    let id = begun(&mut transfers, b"abc", now);
    assert_eq!(
        transfers.write(&owner("a"), &id, 0, b"ab", true, now),
        Err(TransferError::Mismatch)
    );
    assert_eq!(
        transfers.take(&owner("a"), &id, now),
        Err(TransferError::NotFound)
    );
}

#[test]
fn only_its_owner_reaches_a_transfer_and_only_once_complete() {
    let now = Instant::now();
    let mut transfers = store();
    let id = begun(&mut transfers, b"abc", now);
    assert_eq!(
        transfers.take(&owner("a"), &id, now),
        Err(TransferError::NotFound),
        "still receiving",
    );
    assert_eq!(
        transfers.write(&owner("b"), &id, 0, b"abc", true, now),
        Err(TransferError::NotFound)
    );
    transfers
        .write(&owner("a"), &id, 0, b"abc", true, now)
        .unwrap();
    assert_eq!(
        transfers.take(&owner("b"), &id, now),
        Err(TransferError::NotFound)
    );
    assert_eq!(
        transfers.read(&owner("b"), &id, 0, 3, now),
        Err(TransferError::NotFound)
    );
    let other_org = TransferOwner {
        organization_id: "other".into(),
        principal_id: "a".into(),
    };
    assert_eq!(
        transfers.take(&other_org, &id, now),
        Err(TransferError::NotFound)
    );
    assert_eq!(transfers.take(&owner("a"), &id, now).unwrap(), b"abc");
}

#[test]
fn room_is_bounded_and_freed_by_a_use_or_by_idleness() {
    let start = Instant::now();
    let mut transfers = store();
    let ids: Vec<_> = (0..MAX_TRANSFERS)
        .map(|_| begun(&mut transfers, b"abc", start))
        .collect();
    assert_eq!(
        transfers.begin(owner("a"), 3, &digest(b"abc"), start),
        Err(TransferError::Capacity)
    );
    assert_eq!(
        transfers.hold(owner("a"), b"abc".to_vec(), start),
        Err(TransferError::Capacity)
    );
    transfers
        .write(&owner("a"), &ids[0], 0, b"abc", true, start)
        .unwrap();
    transfers.take(&owner("a"), &ids[0], start).unwrap();
    let freed = begun(&mut transfers, b"abc", start);
    // Touched just before the others go idle, one stays.
    let later = start + TRANSFER_IDLE - Duration::from_secs(1);
    transfers
        .write(&owner("a"), &freed, 0, b"abc", true, later)
        .unwrap();
    let idle = start + TRANSFER_IDLE;
    assert!(transfers
        .begin(owner("a"), 3, &digest(b"abc"), idle)
        .is_ok());
    assert_eq!(transfers.take(&owner("a"), &freed, idle).unwrap(), b"abc");
    assert_eq!(
        transfers.write(&owner("a"), &ids[1], 0, b"abc", true, idle),
        Err(TransferError::NotFound)
    );
}

#[test]
fn refuses_malformed_requests_without_holding_anything() {
    let now = Instant::now();
    let mut transfers = store();
    assert_eq!(
        transfers.begin(owner("a"), 0, &digest(b""), now),
        Err(TransferError::Invalid)
    );
    assert_eq!(
        transfers.begin(owner("a"), 3, "ABC", now),
        Err(TransferError::Invalid)
    );
    assert_eq!(
        transfers.begin(owner("a"), 3, &digest(b"abc").to_uppercase(), now),
        Err(TransferError::Invalid)
    );
    assert_eq!(
        transfers.begin(owner("a"), MAX_TRANSFER_BYTES + 1, &digest(b"abc"), now),
        Err(TransferError::TooLarge)
    );
    let id = begun(&mut transfers, b"abc", now);
    assert_eq!(
        transfers.write(&owner("a"), &id, 0, b"", false, now),
        Err(TransferError::Invalid)
    );
    assert_eq!(
        transfers.write(
            &owner("a"),
            &id,
            0,
            &vec![0; MAX_TRANSFER_PART_BYTES + 1],
            false,
            now
        ),
        Err(TransferError::Invalid)
    );
    assert!(transfers
        .write(&owner("a"), &id, 0, b"abc", true, now)
        .is_ok());
    assert_eq!(
        transfers.read(&owner("a"), &id, 0, 0, now),
        Err(TransferError::Invalid)
    );
}

#[test]
fn a_policy_that_cannot_answer_refuses_even_the_owner() {
    let now = Instant::now();
    let mut transfers = Transfers::new(Arc::new(Unavailable));
    let id = begun(&mut transfers, b"abc", now);
    assert_eq!(
        transfers.write(&owner("a"), &id, 0, b"abc", true, now),
        Err(TransferError::NotFound)
    );
}
