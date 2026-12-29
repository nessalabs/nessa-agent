use crate::world::{by, settle, World, DESK, ME, PERSON};
use nessa_copies::application::CopiesStore;
use nessa_copies::domain::{LastStart, Phase};
use nessa_copies::infrastructure::{SqlCopies, SCHEMA};
use nessa_copies::stand_ins::StandInCloud;
use nessa_data::{Epoch, SqlSchema, SqlStore};
use std::sync::Arc;

const FIRST: SqlSchema = SqlSchema {
    sqlite: include_str!("saved/version-1.sql"),
    steps: &[],
    ..SCHEMA
};

fn upgraded() -> (tempfile::TempDir, SqlCopies) {
    let dir = tempfile::tempdir().unwrap();
    let private = dir.path().join("private");
    nessa_local_storage::create_directory(&private).unwrap();
    let path = private.join("copies.db");
    drop(SqlStore::sqlite(&path, FIRST, Epoch::new(1).unwrap()).unwrap());
    let store = SqlStore::sqlite(&path, SCHEMA, Epoch::new(2).unwrap()).unwrap();
    (dir, SqlCopies::new(store))
}

#[tokio::test]
async fn spec_copy_027_copies_made_by_an_older_nessa_are_sent_again() {
    let (dir, store) = upgraded();
    let standings = store.standings().await.unwrap();
    let phases: Vec<_> = standings
        .iter()
        .map(|one| (one.standing.account.as_str(), one.standing.phase))
        .collect();
    assert_eq!(phases, [(ME, Phase::Starting), ("other", Phase::Off)]);
    let LastStart::Unanswered {
        request,
        asked_at_ms,
    } = standings[0].standing.start.clone()
    else {
        panic!("no start is asked for");
    };
    assert_eq!(request.as_str().len(), "request_".len() + 32);
    assert_eq!(asked_at_ms, 9_007_199_254_740_991);

    let world = World::keeping((dir, store), Arc::new(StandInCloud::new(ME)), DESK);
    world.clock.advance(1_800_000_000_000);
    world.source.write(PERSON, "sent", vec![1]);
    world.source.write(PERSON, "kept_here", vec![2]);
    let copies = world.copies();
    settle(&copies).await;
    assert_eq!(world.says(DESK, "sent"), Some(1));
    assert_eq!(world.says(DESK, "kept_here"), None);

    copies
        .set_artifact(by(), "r1", "kept_here", true)
        .await
        .unwrap();
    settle(&copies).await;
    assert_eq!(world.says(DESK, "kept_here"), Some(1));
}
