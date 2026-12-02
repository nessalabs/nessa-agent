//! Each transition of docs/state/services/gateway/app-package-transfer.md,
//! against the store itself and a clock the test moves.
use std::sync::Arc;
use std::time::Duration;

use tokio::time::Instant;

use sha2::{Digest, Sha256};

use super::*;

/// One connection's transfers, in a room of its own.
fn store() -> Transfers {
    Transfers::new(Arc::default())
}

fn digest(bytes: &[u8]) -> String {
    hex::encode(Sha256::digest(bytes))
}

fn begun(transfers: &mut Transfers, bytes: &[u8], now: Instant) -> String {
    transfers
        .begin(bytes.len() as u64, &digest(bytes), now)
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
        let written = transfers.write(&id, offset, part, last, now).unwrap();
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
        transfers.write(&id, offset, b"x", true, now),
        Err(TransferError::Mismatch),
        "a part after the last is refused",
    );
    assert_eq!(
        transfers.take(&id, now).unwrap(),
        bytes,
        "and changed nothing"
    );
    assert_eq!(
        transfers.take(&id, now),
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
    let held = transfers.hold(bytes.clone(), now).unwrap();
    assert_eq!(held.size, bytes.len() as u64);
    assert_eq!(held.digest, digest(&bytes));
    let mut read = transfers
        .read(&held.transfer_id, 0, MAX_TRANSFER_PART_BYTES, now)
        .unwrap();
    assert_eq!(
        transfers.read(&held.transfer_id, 0, 2, now).unwrap(),
        bytes[..2],
        "a range short of the end can be read again",
    );
    read.extend(
        transfers
            .read(
                &held.transfer_id,
                read.len() as u64,
                MAX_TRANSFER_PART_BYTES,
                now,
            )
            .unwrap(),
    );
    assert_eq!(read, bytes);
    assert_eq!(
        transfers.read(&held.transfer_id, 0, 2, now),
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
            transfers.write(&id, offset, part, false, now),
            Err(TransferError::Mismatch)
        );
        assert_eq!(
            transfers.write(&id, 0, b"abc", true, now),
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
        transfers.write(&id, 0, b"abd", true, now),
        Err(TransferError::Mismatch)
    );
    assert_eq!(transfers.take(&id, now), Err(TransferError::NotFound));
    let id = begun(&mut transfers, b"abc", now);
    assert_eq!(
        transfers.write(&id, 0, b"ab", true, now),
        Err(TransferError::Mismatch)
    );
    assert_eq!(transfers.take(&id, now), Err(TransferError::NotFound));
}

#[test]
fn only_its_connection_names_a_transfer_and_only_once_complete() {
    let now = Instant::now();
    let room = Arc::new(TransferRoom::default());
    let mut mine = Transfers::new(Arc::clone(&room));
    let mut other = Transfers::new(Arc::clone(&room));
    let id = begun(&mut mine, b"abc", now);
    assert_eq!(
        mine.take(&id, now),
        Err(TransferError::NotFound),
        "still receiving",
    );
    assert_eq!(
        other.write(&id, 0, b"abc", true, now),
        Err(TransferError::NotFound)
    );
    mine.write(&id, 0, b"abc", true, now).unwrap();
    assert_eq!(other.take(&id, now), Err(TransferError::NotFound));
    assert_eq!(other.read(&id, 0, 3, now), Err(TransferError::NotFound));
    assert_eq!(mine.take(&id, now).unwrap(), b"abc");
}

#[test]
fn a_connection_holds_only_its_share_of_the_room() {
    let now = Instant::now();
    let mut transfers = store();
    let ids: Vec<_> = (0..MAX_CONNECTION_TRANSFERS)
        .map(|_| begun(&mut transfers, b"abc", now))
        .collect();
    assert_eq!(
        transfers.begin(3, &digest(b"abc"), now),
        Err(TransferError::Capacity)
    );
    assert_eq!(
        transfers.hold(b"abc".to_vec(), now),
        Err(TransferError::Capacity)
    );
    transfers.write(&ids[0], 0, b"abc", true, now).unwrap();
    transfers.take(&ids[0], now).unwrap();
    assert!(
        transfers.begin(3, &digest(b"abc"), now).is_ok(),
        "a use frees it"
    );
}

#[test]
fn the_room_is_the_gateways_and_freed_by_a_use_idleness_or_a_closed_connection() {
    let start = Instant::now();
    let room = Arc::new(TransferRoom::default());
    let mut connections: Vec<_> = (0..MAX_TRANSFERS / MAX_CONNECTION_TRANSFERS)
        .map(|_| Transfers::new(Arc::clone(&room)))
        .collect();
    let ids: Vec<Vec<_>> = connections
        .iter_mut()
        .map(|transfers| {
            (0..MAX_CONNECTION_TRANSFERS)
                .map(|_| begun(transfers, b"abc", start))
                .collect()
        })
        .collect();
    assert_eq!(room.holding().0, MAX_TRANSFERS);
    let mut late = Transfers::new(Arc::clone(&room));
    assert_eq!(
        late.begin(3, &digest(b"abc"), start),
        Err(TransferError::Capacity),
        "the gateway is full though this connection holds nothing",
    );

    // A use gives its share back at once.
    connections[0]
        .write(&ids[0][0], 0, b"abc", true, start)
        .unwrap();
    connections[0].take(&ids[0][0], start).unwrap();
    let freed = begun(&mut late, b"abc", start);

    // A closed connection gives back all of its shares.
    connections.remove(0);
    assert_eq!(
        room.holding().0,
        MAX_TRANSFERS - MAX_CONNECTION_TRANSFERS + 1
    );

    // Touched just before the others go idle, one stays.
    let later = start + TRANSFER_IDLE - Duration::from_secs(1);
    late.write(&freed, 0, b"abc", true, later).unwrap();
    let idle = start + TRANSFER_IDLE;
    assert!(connections[0].begin(3, &digest(b"abc"), idle).is_ok());
    assert_eq!(late.take(&freed, idle).unwrap(), b"abc");
    assert_eq!(
        connections[0].write(&ids[1][1], 0, b"abc", true, idle),
        Err(TransferError::NotFound)
    );
}

#[test]
fn refuses_malformed_requests_without_holding_anything() {
    let now = Instant::now();
    let mut transfers = store();
    assert_eq!(
        transfers.begin(0, &digest(b""), now),
        Err(TransferError::Invalid)
    );
    assert_eq!(transfers.begin(3, "ABC", now), Err(TransferError::Invalid));
    assert_eq!(
        transfers.begin(3, &digest(b"abc").to_uppercase(), now),
        Err(TransferError::Invalid)
    );
    assert_eq!(
        transfers.begin(MAX_TRANSFER_BYTES + 1, &digest(b"abc"), now),
        Err(TransferError::TooLarge)
    );
    let id = begun(&mut transfers, b"abc", now);
    assert_eq!(
        transfers.write(&id, 0, b"", false, now),
        Err(TransferError::Invalid)
    );
    assert_eq!(
        transfers.write(&id, 0, &vec![0; MAX_TRANSFER_PART_BYTES + 1], false, now),
        Err(TransferError::Invalid)
    );
    assert!(transfers.write(&id, 0, b"abc", true, now).is_ok());
    assert_eq!(transfers.read(&id, 0, 0, now), Err(TransferError::Invalid));
}

#[test]
fn transfers_left_idle_on_open_connections_give_their_room_to_another() {
    let start = Instant::now();
    let room = Arc::new(TransferRoom::default());
    let mut idle: Vec<_> = (0..MAX_TRANSFERS / MAX_CONNECTION_TRANSFERS)
        .map(|_| Transfers::new(Arc::clone(&room)))
        .collect();
    let abandoned: Vec<Vec<_>> = idle
        .iter_mut()
        .map(|transfers| {
            (0..MAX_CONNECTION_TRANSFERS)
                .map(|_| {
                    let id = begun(transfers, b"abc", start);
                    transfers.write(&id, 0, b"ab", false, start).unwrap();
                    id
                })
                .collect()
        })
        .collect();
    assert!(
        room.holding().1 >= MAX_TRANSFERS * 2,
        "their parts are kept"
    );
    let mut another = Transfers::new(Arc::clone(&room));
    assert_eq!(
        another.begin(
            3,
            &digest(b"abc"),
            start + TRANSFER_IDLE - Duration::from_secs(1)
        ),
        Err(TransferError::Capacity),
    );
    // Nothing touches the open connections; their transfers still go idle.
    let id = begun(&mut another, b"abc", start + TRANSFER_IDLE);
    assert_eq!(
        room.holding(),
        (1, 0),
        "every idle transfer ended with its bytes, though its connection is open",
    );
    another
        .write(&id, 0, b"abc", true, start + TRANSFER_IDLE)
        .unwrap();
    assert_eq!(
        idle[0].write(&abandoned[0][0], 0, b"abc", true, start + TRANSFER_IDLE),
        Err(TransferError::NotFound),
        "a reclaimed transfer has ended on its own connection too",
    );
    drop(idle);
    assert_eq!(room.holding().0, 1, "ending them gives back nothing twice");
}
