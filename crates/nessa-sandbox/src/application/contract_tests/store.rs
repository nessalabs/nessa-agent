use nessa_deployment::{application::Applied, Epoch, Fenced, StoreIncarnation};

use crate::{
    application::{ProviderKind, SandboxRecord, SandboxState, SandboxStore},
    domain::{Generation, InstanceNonce, SandboxId},
};

const A: &str = "0b7c2f4e-1a2b-4c3d-8e9f-a0b1c2d3e4f5";
const B: &str = "7e6d5c4b-3a29-4817-8f6e-5d4c3b2a1908";

fn record(conversation: &str, generation: u64, state: SandboxState) -> SandboxRecord {
    SandboxRecord {
        sandbox: SandboxId::for_conversation(conversation).unwrap(),
        conversation: conversation.to_owned(),
        store: StoreIncarnation::from_bytes([0x5a; 16]),
        generation: Generation::new(generation).unwrap(),
        state,
        snapshot: None,
        provider: ProviderKind::Memory,
        spec_digest: [7; 32],
        last_active_ms: 1_000 * generation,
    }
}

fn committed(applied: Applied) -> nessa_deployment::application::Revision {
    match applied {
        Applied::Committed(revision) => revision,
        other => panic!("expected a commit, got {other:?}"),
    }
}

pub fn sandbox_store_contract(first: &dyn SandboxStore, second: &dyn SandboxStore) {
    let one = Epoch::new(1).unwrap();
    let two = Epoch::new(2).unwrap();
    let three = Epoch::new(3).unwrap();
    let a = SandboxId::for_conversation(A).unwrap();
    let b = SandboxId::for_conversation(B).unwrap();

    assert_eq!(first.raise(one).unwrap(), Fenced::Holds);
    assert_eq!(first.load(&a).unwrap(), None);
    assert!(first.list().unwrap().is_empty());

    let asleep = record(A, 1, SandboxState::Asleep);
    let created = committed(first.apply(one, &a, None, &asleep).unwrap());
    assert_eq!(
        first.apply(one, &a, None, &asleep).unwrap(),
        Applied::Conflict,
        "a create over an existing record loses"
    );
    let waking = record(
        A,
        2,
        SandboxState::Waking {
            asked_at_ms: 5,
            attempt: 1,
        },
    );
    let woke = committed(first.apply(one, &a, Some(created), &waking).unwrap());
    assert!(woke > created);
    assert_eq!(
        first.apply(one, &a, Some(created), &asleep).unwrap(),
        Applied::Conflict,
        "a write at a stale revision loses"
    );
    let stored = second.load(&a).unwrap().expect("one database, two handles");
    assert_eq!((stored.revision, &stored.record), (woke, &waking));

    committed(
        second
            .apply(one, &b, None, &record(B, 1, SandboxState::Asleep))
            .unwrap(),
    );
    let mut listed: Vec<SandboxId> = first
        .list()
        .unwrap()
        .into_iter()
        .map(|stored| stored.record.sandbox)
        .collect();
    listed.sort();
    let mut expected = vec![a.clone(), b.clone()];
    expected.sort();
    assert_eq!(listed, expected);

    assert_eq!(second.raise(two).unwrap(), Fenced::Holds);
    let awake = record(
        A,
        2,
        SandboxState::Awake {
            instance: InstanceNonce([9; 16]),
            since_ms: 8,
        },
    );
    assert_eq!(
        first.apply(one, &a, Some(woke), &awake).unwrap(),
        Applied::Deposed,
        "the deposed writer's apply is refused below the fence"
    );
    assert_eq!(
        first.remove(one, &a, woke).unwrap(),
        Applied::Deposed,
        "the deposed writer's remove is refused below the fence"
    );
    assert_eq!(second.load(&a).unwrap().unwrap().record, waking);

    assert_eq!(
        first.raise(one).unwrap(),
        Fenced::Deposed,
        "a raise below the fence reports the writer deposed"
    );
    assert_eq!(
        second.apply(one, &a, Some(woke), &awake).unwrap(),
        Applied::Deposed,
        "a lower raise is a no-op: the fence stays at the higher epoch"
    );

    let adopted = committed(second.apply(two, &a, Some(woke), &awake).unwrap());
    assert_eq!(
        second.remove(two, &a, woke).unwrap(),
        Applied::Conflict,
        "a remove at a stale revision loses"
    );
    assert_eq!(
        second.remove(two, &a, adopted).unwrap(),
        Applied::Committed(adopted)
    );
    assert_eq!(second.load(&a).unwrap(), None);
    let recreated = committed(second.apply(two, &a, None, &asleep).unwrap());
    assert_ne!(
        recreated, created,
        "a recreated record never reuses a revision an older writer read"
    );
    assert!(
        recreated > adopted,
        "a new record's revision is above every revision handed out before"
    );
    assert_eq!(
        second.apply(two, &a, Some(adopted), &awake).unwrap(),
        Applied::Conflict,
        "the writer holding the removed record's last revision conflicts"
    );
    assert_eq!(
        second.apply(two, &a, Some(created), &awake).unwrap(),
        Applied::Conflict
    );

    let mut mismatched = record(A, 1, SandboxState::Asleep);
    mismatched.conversation = B.to_owned();
    assert!(
        matches!(
            second.apply(two, &a, Some(recreated), &mismatched),
            Err(crate::application::SandboxStoreError::Corrupt(_))
        ),
        "a record whose conversation is not its sandbox's is refused"
    );
    assert!(matches!(
        second.apply(two, &b, None, &record(A, 1, SandboxState::Asleep)),
        Err(crate::application::SandboxStoreError::Corrupt(_))
    ));

    assert_eq!(first.raise(three).unwrap(), Fenced::Holds);
    assert_eq!(
        second
            .apply(two, &b, None, &record(B, 1, SandboxState::Asleep))
            .unwrap(),
        Applied::Deposed
    );

    for round in 0..16u32 {
        let conversation = format!("{round:08x}-1a2b-4c3d-8e9f-a0b1c2d3e4f5");
        let sandbox = SandboxId::for_conversation(&conversation).unwrap();
        let created = record(&conversation, 1, SandboxState::Asleep);
        let answers: Vec<Applied> = std::thread::scope(|scope| {
            let racers = [first, second].map(|store| {
                let (sandbox, created) = (&sandbox, &created);
                scope.spawn(move || store.apply(three, sandbox, None, created).unwrap())
            });
            racers.map(|racer| racer.join().unwrap()).into()
        });
        let won = answers
            .iter()
            .filter(|answer| matches!(answer, Applied::Committed(_)))
            .count();
        assert_eq!(won, 1, "two first writes race to one commit: {answers:?}");
        assert!(
            answers.contains(&Applied::Conflict),
            "the loser conflicts: {answers:?}"
        );
    }
}
