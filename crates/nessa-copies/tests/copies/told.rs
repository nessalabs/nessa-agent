use crate::world::{by, id, settle, turn_on, World, DESK, ME, PERSON};
use nessa_copies::application::CopiesStore;
use nessa_copies::domain::{LeaveOut, SignInProblem};
use nessa_copies::infrastructure::{SqlCopies, SCHEMA};
use nessa_data::{params, Epoch, SqlStore};
use nessa_telemetry::testing::{told_lines_in, Told};
use std::sync::Arc;
use std::time::Duration;

#[tokio::test]
async fn spec_devrun_010_copies_tell_what_became_of_them() {
    let told = told_lines_in(async {
        let world = World::new();
        world.source.write(PERSON, "a", vec![1]);
        world.source.write(PERSON, "empty", Vec::new());
        let copies = turn_on(&world).await;
        copies.set_artifact(by(), "r1", "a", false).await.unwrap();
        settle(&copies).await;
        copies.set_artifact(by(), "r1", "a", false).await.unwrap();
        copies.set_artifact(by(), "r2", "a", true).await.unwrap();
        copies
            .set_artifact(by(), "r3", "b", true)
            .await
            .unwrap_err();
        copies.set(by(), "r4", false).await.unwrap();
        settle(&copies).await;
        world.sign_ins.set(Err(SignInProblem::StorageUnavailable));
        copies.set(by(), "r5", true).await.unwrap_err();
    })
    .await;
    assert_eq!(
        told,
        [
            "copies.starting cause=asked",
            "copies.started cause=cloud_answered",
            "copies.copy_saved artifact=a change=1",
            "copies.copy_failed artifact=empty cause=too_large_or_empty",
            "copies.artifact_left_out artifact=a",
            "copies.copy_removed artifact=a cause=left_out",
            "copies.artifact_included artifact=a",
            "copies.change_refused asked=copy artifact=b cause=artifact_not_found",
            "copies.stopping cause=asked",
            "copies.stopped cause=cloud_answered",
            "copies.change_refused asked=on cause=storage_unavailable",
        ]
    );
}

#[tokio::test]
async fn spec_devrun_010_a_change_that_was_not_kept_is_not_told() {
    let dir = tempfile::tempdir().unwrap();
    let private = dir.path().join("private");
    nessa_local_storage::create_directory(&private).unwrap();
    let path = private.join("copies.db");
    let sql = SqlStore::sqlite(&path, SCHEMA, Epoch::new(1).unwrap()).unwrap();
    let copies = SqlCopies::new(sql.clone());
    let wish = |request: &str, left_out| LeaveOut {
        account: id(ME),
        artifact: id("a"),
        left_out,
        by: by(),
        request: request.into(),
        at_ms: 1,
    };
    let told = told_lines_in(async {
        copies.leave_out(wish("r1", true)).await.unwrap();
        let dropped = sql.write(|tx| tx.execute("DROP TABLE events", params![]));
        dropped.unwrap();
        copies.leave_out(wish("r2", false)).await.unwrap_err();
    })
    .await;
    assert_eq!(told, ["copies.artifact_left_out artifact=a"]);
}

#[tokio::test(start_paused = true)]
async fn spec_devrun_002_sending_by_itself_has_a_name() {
    let told = Told::of_process();
    let world = World::new();
    let copies = Arc::new(turn_on(&world).await);
    let running = tokio::spawn({
        let copies = copies.clone();
        async move { copies.run().await }
    });
    world.source.write(PERSON, "sent_by_itself", vec![1]);
    copies.artifacts_changed();
    for _ in 0..200 {
        if world.says(DESK, "sent_by_itself").is_some() {
            break;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    tokio::time::sleep(Duration::from_secs(1)).await;
    running.abort();
    let saved = "copies.copy_saved artifact=sent_by_itself change=1";
    assert_eq!(told.works("sent_by_itself"), [("copies", saved.to_owned())]);
}
