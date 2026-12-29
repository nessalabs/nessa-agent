use crate::world::{content, settle, signed_in, turn_on, World, DESK, LAPTOP, ME, PERSON};
use nessa_copies::application::{CopyRows, ReadProblem, MOST_READ_BYTES};
use nessa_copies::application::{SignedIn, Span};
use nessa_copies::domain::SignInProblem;
use nessa_copies::stand_ins::Fault;
use std::sync::Arc;

const MIB: usize = 1024 * 1024;

fn laptop(desk: &World) -> World {
    World::beside(desk.cloud.clone(), LAPTOP)
}

fn no_rows(unreadable: u32) -> CopyRows {
    CopyRows {
        rows: Vec::new(),
        unreadable,
        next: None,
    }
}

fn pattern(bytes: usize) -> Vec<u8> {
    (0..bytes).map(|at| (at % 251) as u8).collect()
}

#[tokio::test]
async fn another_computer_lists_and_reads_the_copies() {
    let desk = World::new();
    let long = pattern(9 * MIB + 3);
    desk.source.write(PERSON, "a", long.clone());
    desk.source.write(PERSON, "a", b"short".to_vec());
    desk.source.comment("a", b"[]");
    for name in ["b", "c"] {
        desk.source.write(PERSON, name, b"x".to_vec());
    }
    turn_on(&desk).await;
    let laptop = laptop(&desk);
    let reader = laptop.reader();
    let (computers, next) = reader.computers(None).await.unwrap();
    assert_eq!(
        (computers[0].computer.as_str(), computers[0].copies),
        (DESK, 3)
    );
    assert_eq!((computers.len(), next), (1, None));
    assert!(desk.reader().computers(None).await.unwrap().0.is_empty());
    let CopyRows { rows, next, .. } = reader.list(DESK, None).await.unwrap();
    assert_eq!(
        (rows.len(), rows[0].name.as_str(), rows[0].version),
        (2, "a.md", 2)
    );
    assert_eq!(rows[0].bytes, 5);
    let CopyRows { rows, next, .. } = reader.list(DESK, next.as_deref()).await.unwrap();
    assert_eq!((rows.len(), next), (1, None));
    assert_eq!(content(&reader, DESK, "a", 1).await, long);
    assert_eq!(content(&reader, DESK, "a", 2).await, b"short");
    let missing = reader.read(DESK, "a", 3, 0).await;
    assert_eq!(missing, Err(ReadProblem::CopyNotFound));
    let past_the_end = reader.read(DESK, "a", 2, 6).await;
    assert_eq!(past_the_end, Err(ReadProblem::InvalidRequest));
}

#[tokio::test]
async fn what_is_missing_has_its_own_answer() {
    let desk = World::new();
    turn_on(&desk).await;
    let laptop = laptop(&desk);
    let reader = laptop.reader();
    assert_eq!(reader.list(DESK, None).await, Ok(no_rows(0)));
    let nobody = reader.list("device_nobody", None).await;
    assert_eq!(nobody, Err(ReadProblem::ComputerNotFound));
    let nothing = reader.read(DESK, "a", 1, 0).await;
    assert_eq!(nothing, Err(ReadProblem::CopyNotFound));
    desk.cloud.faults.always(Fault::Refuse);
    let offline = reader.list(DESK, None).await;
    assert_eq!(offline, Err(ReadProblem::CloudUnavailable));
    desk.cloud.faults.heal();
    laptop.sign_ins.set(Ok(None));
    assert_eq!(
        reader.list(DESK, None).await,
        Err(ReadProblem::NotConnected)
    );
    laptop.sign_ins.set(Err(SignInProblem::VaultLocked));
    assert_eq!(reader.list(DESK, None).await, Err(ReadProblem::VaultLocked));
}

type Change = fn(&mut nessa_cloud_contract::Copy);

#[tokio::test]
async fn a_changed_copy_is_unreadable() {
    let desk = World::new();
    desk.source.write(PERSON, "a", b"x".to_vec());
    turn_on(&desk).await;
    let whole = desk.cloud.copy_at(DESK, "a").unwrap();
    let laptop = laptop(&desk);
    let changes: [(Change, usize); 3] = [
        (|copy| copy.parts.clear(), 1),
        (|copy| copy.details.files[0].parts = 2, 1),
        (|copy| copy.details.files.clear(), 0),
    ];
    for (change, rows) in changes {
        let mut copy = whole.clone();
        change(&mut copy);
        desk.cloud.put_back(copy);
        let read = laptop.reader().read(DESK, "a", 1, 0).await;
        assert_eq!(read, Err(ReadProblem::Unreadable));
        let list = laptop.reader().list(DESK, None).await.unwrap();
        assert_eq!((list.rows.len(), list.unreadable), (rows, 1 - rows as u32));
    }
    desk.cloud.put_back(whole.clone());
    desk.cloud.change_part(DESK, "a", &whole.parts[0].digest);
    let read = laptop.reader().read(DESK, "a", 1, 0).await;
    assert_eq!(read, Err(ReadProblem::Unreadable));
}

#[tokio::test]
async fn a_copy_older_than_one_already_seen_is_unreadable() {
    let desk = World::new();
    desk.source.write(PERSON, "a", b"old".to_vec());
    let copies = turn_on(&desk).await;
    let old = desk.cloud.copy_at(DESK, "a").unwrap();
    desk.source.write(PERSON, "a", b"new".to_vec());
    settle(&copies).await;
    let laptop = laptop(&desk);
    assert_eq!(content(&laptop.reader(), DESK, "a", 2).await, b"new");
    desk.cloud.put_back(old);
    let read = laptop.reader().read(DESK, "a", 1, 0).await;
    assert_eq!(read, Err(ReadProblem::Unreadable));
}

#[tokio::test]
async fn a_version_reads_the_same_while_its_copy_is_replaced() {
    let desk = World::new();
    let long = pattern(9 * MIB);
    desk.source.write(PERSON, "a", long.clone());
    let copies = turn_on(&desk).await;
    let laptop = laptop(&desk);
    let reader = laptop.reader();
    let mut read = reader.read(DESK, "a", 1, 0).await.unwrap();
    desk.source.write(PERSON, "a", b"newer".to_vec());
    settle(&copies).await;
    while read.len() < long.len() {
        let next = reader.read(DESK, "a", 1, read.len() as u64).await;
        read.extend(next.unwrap());
    }
    assert!(read == long);
    copies
        .departing(&signed_in(ME, DESK), crate::world::by())
        .await;
    laptop.clock.advance(10 * 1000);
    let gone = reader.read(DESK, "a", 1, 0).await;
    assert_eq!(gone, Err(ReadProblem::CopyNotFound));
}

#[tokio::test]
async fn reading_a_long_copy_asks_the_cloud_once_for_each_part() {
    let desk = World::new();
    let long = pattern(9 * MIB);
    desk.source.write(PERSON, "a", long.clone());
    let copies = turn_on(&desk).await;
    let laptop = laptop(&desk);
    let reader = laptop.reader();
    let calls = || desk.cloud.faults.calls();
    let before = calls();
    assert!(content(&reader, DESK, "a", 1).await == long);
    assert_eq!(calls() - before, 3);
    desk.source.write(PERSON, "a", b"newer".to_vec());
    settle(&copies).await;
    assert_eq!(content(&reader, DESK, "a", 2).await, b"newer");
}

#[tokio::test]
async fn a_piece_is_only_short_at_the_end_of_the_file() {
    let desk = World::new();
    let long = pattern(8 * MIB + 20_000);
    desk.source.write(PERSON, "a", long.clone());
    turn_on(&desk).await;
    let laptop = laptop(&desk);
    let reader = laptop.reader();
    for (offset, bytes) in [
        (0, MOST_READ_BYTES),
        (8 * MIB - 100, 20_100),
        (8 * MIB - 20_000, MOST_READ_BYTES),
        (8 * MIB, 20_000),
        (long.len(), 0),
    ] {
        let piece = reader.read(DESK, "a", 1, offset as u64).await.unwrap();
        assert!(piece == long[offset..offset + bytes], "{offset}");
    }
}

#[tokio::test(start_paused = true)]
async fn a_read_under_way_puts_nothing_back_after_forgetting() {
    let desk = World::new();
    desk.source.write(PERSON, "a", b"x".to_vec());
    turn_on(&desk).await;
    let laptop = laptop(&desk);
    let reader = Arc::new(laptop.reader());
    let seen = laptop.store.faults.calls();
    desk.cloud
        .faults
        .break_next(1, Fault::Slow(std::time::Duration::from_secs(30)));
    let reading = tokio::spawn({
        let reader = reader.clone();
        async move { reader.read(DESK, "a", 1, 0).await }
    });
    tokio::time::sleep(std::time::Duration::from_secs(1)).await;
    assert_eq!(laptop.store.faults.calls(), seen);
    reader.forget();
    assert_eq!(reading.await.unwrap().unwrap(), b"x");
    for calls in [2, 0] {
        let before = desk.cloud.faults.calls();
        reader.read(DESK, "a", 1, 0).await.unwrap();
        assert_eq!(desk.cloud.faults.calls() - before, calls);
    }
}

#[tokio::test(start_paused = true)]
async fn a_read_under_way_shows_nothing_after_the_sign_in_or_the_vault_went() {
    for (now, answer) in [
        (Ok(None), ReadProblem::NotConnected),
        (Err(SignInProblem::VaultLocked), ReadProblem::VaultLocked),
        (
            Ok(Some(signed_in("another", LAPTOP))),
            ReadProblem::NotConnected,
        ),
        (Ok(again(0, 1)), ReadProblem::NotConnected),
        (Ok(again(1, 0)), ReadProblem::VaultLocked),
    ] {
        let desk = World::new();
        desk.source.write(PERSON, "a", b"x".to_vec());
        turn_on(&desk).await;
        let laptop = laptop(&desk);
        let reader = Arc::new(laptop.reader());
        reader.read(DESK, "a", 1, 0).await.unwrap();
        reader.forget();
        let slow = Fault::Slow(std::time::Duration::from_secs(30));
        desk.cloud.faults.break_next(1, slow);
        let reading = tokio::spawn({
            let reader = reader.clone();
            async move { reader.read(DESK, "a", 1, 0).await }
        });
        tokio::time::sleep(std::time::Duration::from_secs(1)).await;
        laptop.sign_ins.set(now);
        reader.forget();
        assert_eq!(reading.await.unwrap(), Err(answer));
    }
}

#[tokio::test(start_paused = true)]
async fn computers_asked_for_before_a_switch_are_not_shown_after_it() {
    let desk = World::new();
    desk.source.write(PERSON, "a", b"x".to_vec());
    turn_on(&desk).await;
    let laptop = laptop(&desk);
    let reader = Arc::new(laptop.reader());
    assert_eq!(reader.computers(None).await.unwrap().0.len(), 1);
    let slow = Fault::Slow(std::time::Duration::from_secs(30));
    desk.cloud.faults.break_next(1, slow);
    let asked = tokio::spawn({
        let reader = reader.clone();
        async move { reader.computers(None).await }
    });
    tokio::time::sleep(std::time::Duration::from_secs(1)).await;
    let another = signed_in("another", LAPTOP);
    laptop.sign_ins.set(Ok(Some(another)));
    let answer = asked.await.unwrap();
    assert_eq!(answer.err(), Some(ReadProblem::NotConnected));
}

fn again(vault: u64, sign_in: u64) -> Option<SignedIn> {
    Some(SignedIn {
        span: Span { vault, sign_in },
        ..signed_in(crate::world::ME, LAPTOP)
    })
}
