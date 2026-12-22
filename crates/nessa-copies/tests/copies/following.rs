use crate::world::{by, content, settle, signed_in, turn_on, World, DESK, LAPTOP, ME, PERSON};
use nessa_copies::application::{
    ArtifactCopyState, CopiesState, CopiesStore, CopySource, OwnedArtifact, SourceArtifact, Turn,
};
use nessa_copies::domain::{Item, KeyProblem, SourceProblem};
use nessa_copies::stand_ins::{Fault, MemorySource};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::Duration;

const MIB: usize = 1024 * 1024;

#[tokio::test]
async fn nothing_is_sent_before_the_person_turns_copies_on() {
    let world = World::new();
    world.source.write(PERSON, "a", b"one".to_vec());
    let copies = world.copies();
    settle(&copies).await;
    assert_eq!(copies.status().await.unwrap().state, CopiesState::Off);
    assert_eq!((world.cloud.faults.calls(), world.keys.count()), (0, 0));
}

#[tokio::test]
async fn catches_up_with_each_change_and_removes_what_is_deleted() {
    let world = World::new();
    world.source.write(PERSON, "a", b"one".to_vec());
    world.source.write(PERSON, "b", b"two".to_vec());
    world.source.write("somebody else", "c", b"three".to_vec());
    let copies = turn_on(&world).await;
    assert_eq!(world.says(DESK, "a"), Some(1));
    assert_eq!(world.says(DESK, "b"), Some(1));
    assert_eq!(world.says(DESK, "c"), None);
    world.source.write(PERSON, "a", b"one more".to_vec());
    world.source.delete("b");
    settle(&copies).await;
    assert_eq!(world.says(DESK, "a"), Some(2));
    assert_eq!(world.says(DESK, "b"), None);
    assert_eq!(world.keys.count(), 1);
    let status = copies.status().await.unwrap();
    assert_eq!(status.state, CopiesState::UpToDate);
    assert_eq!((status.copied, status.waiting), (1, 0));
    assert_eq!(status.last_copied_at_ms, Some(1_000));
}

#[tokio::test]
async fn many_artifacts_are_followed_page_by_page() {
    let world = World::new();
    for number in 0..401 {
        world.source.write(PERSON, &format!("{number:04}"), vec![1]);
    }
    let copies = turn_on(&world).await;
    assert_eq!(world.cloud.copies_held(), 401);
    for number in 100..350 {
        world.source.delete(&format!("{number:04}"));
    }
    settle(&copies).await;
    assert_eq!(world.cloud.copies_held(), 151);
}

#[tokio::test]
async fn given_away_and_left_out_artifacts_have_no_copy() {
    let world = World::new();
    world.source.write(PERSON, "a", b"one".to_vec());
    world.source.write(PERSON, "b", b"two".to_vec());
    let copies = turn_on(&world).await;
    world.source.give("a", "somebody else");
    let status = copies.set_artifact(by(), "r1", "b", false).await.unwrap();
    assert_eq!((status.state, status.only_here), (CopiesState::Copying, 1));
    settle(&copies).await;
    assert_eq!(world.cloud.copies_held(), 0);
    assert_eq!(world.state(&copies, "a").await, None);
    world.source.share("a", PERSON);
    let not_theirs = Some(ArtifactCopyState::NotCopyable);
    assert_eq!(world.state(&copies, "a").await, not_theirs);
    let causes = world.causes().await;
    for removed in [
        "a: leaving -> only_here (artifact_gone)",
        "b: leaving -> only_here (left_out)",
    ] {
        assert!(causes.iter().any(|one| one == removed), "{causes:?}");
    }
    assert_eq!(
        world.state(&copies, "b").await,
        Some(ArtifactCopyState::OnlyHere)
    );
    copies.set_artifact(by(), "r2", "b", true).await.unwrap();
    settle(&copies).await;
    assert_eq!(
        world.state(&copies, "b").await,
        Some(ArtifactCopyState::Copied)
    );
}

#[tokio::test]
async fn a_new_version_sends_only_the_new_parts() {
    let world = World::new();
    world.source.write(PERSON, "a", vec![1; 9 * MIB]);
    let copies = turn_on(&world).await;
    assert_eq!(world.cloud.parts_sent(), 2);
    world.source.write(PERSON, "a", vec![2; 5]);
    settle(&copies).await;
    assert_eq!(world.cloud.parts_sent(), 3);
    world.source.comment("a", b"[]");
    settle(&copies).await;
    assert_eq!(world.cloud.parts_sent(), 4);
    settle(&copies).await;
    assert_eq!(world.cloud.parts_sent(), 4);
    assert_eq!(world.cloud.copy_at(DESK, "a").unwrap().parts.len(), 4);
}

#[tokio::test]
async fn the_limit_leaves_out_older_versions_and_then_whole_artifacts() {
    let world = World::new();
    world.source.write(PERSON, "a", vec![1; 5_000]);
    world.source.write(PERSON, "a", vec![2; 1_000]);
    world.source.write(PERSON, "b", vec![3; 5_000]);
    world.source.write(PERSON, "c", vec![4; 100]);
    world.cloud.allow_bytes(2_000);
    let copies = turn_on(&world).await;
    assert_eq!(world.cloud.copy_at(DESK, "a").unwrap().parts.len(), 1);
    assert_eq!(world.says(DESK, "b"), None);
    assert_eq!(world.says(DESK, "c"), Some(1));
    let status = copies.status().await.unwrap();
    assert_eq!((status.state, status.waiting), (CopiesState::Full, 1));
    world.cloud.allow_bytes(u64::MAX);
    world.clock.advance(7 * 60 * 60 * 1000);
    settle(&copies).await;
    assert_eq!(copies.status().await.unwrap().state, CopiesState::UpToDate);
}

#[tokio::test]
async fn an_empty_or_huge_newest_version_fails() {
    let world = World::new();
    world.source.write(PERSON, "empty", Vec::new());
    world.source.write(PERSON, "huge", vec![0; 64 * MIB + 1]);
    world.source.write(PERSON, "was empty", Vec::new());
    world.source.write(PERSON, "was empty", vec![1]);
    let copies = turn_on(&world).await;
    let failed = Some(ArtifactCopyState::Failed);
    assert_eq!(world.state(&copies, "empty").await, failed);
    assert_eq!(world.state(&copies, "huge").await, failed);
    let copied = Some(ArtifactCopyState::Copied);
    assert_eq!(world.state(&copies, "was empty").await, copied);
    assert_eq!(copies.status().await.unwrap().failed, 2);
    let events = world.causes().await.len();
    for _ in 0..3 {
        world.clock.advance(7 * 60 * 60 * 1000);
        settle(&copies).await;
    }
    assert_eq!(copies.status().await.unwrap().failed, 2);
    assert_eq!(world.causes().await.len(), events);
}

#[tokio::test]
async fn a_copy_may_be_there_from_before_the_first_request() {
    let world = World::new();
    let copies = turn_on(&world).await;
    world.source.write(PERSON, "a", vec![1]);
    world.cloud.faults.always(Fault::Refuse);
    copies.work().await;
    let item = nessa_copies::application::CopiesStore::item(&*world.store, ME, "a");
    let there = item.await.unwrap().fact.there;
    assert_eq!(there, nessa_copies_core::artifact::There::Maybe);
}

#[tokio::test]
async fn offline_waits_grow_and_it_goes_on_afterwards() {
    let world = World::new();
    let copies = turn_on(&world).await;
    world.source.write(PERSON, "a", vec![1]);
    world.cloud.faults.always(Fault::Refuse);
    assert_eq!(copies.work().await, Turn::Wait(Duration::from_secs(2)));
    assert_eq!(copies.work().await, Turn::Wait(Duration::from_secs(4)));
    assert_eq!(copies.status().await.unwrap().state, CopiesState::Waiting);
    for _ in 0..20 {
        copies.work().await;
    }
    assert_eq!(copies.work().await, Turn::Wait(Duration::from_secs(300)));
    world.cloud.faults.heal();
    settle(&copies).await;
    assert_eq!(copies.status().await.unwrap().state, CopiesState::UpToDate);
}

#[tokio::test]
async fn a_locked_vault_or_a_missing_key_only_waits() {
    for problem in [
        KeyProblem::VaultLocked,
        KeyProblem::Missing,
        KeyProblem::Changing,
    ] {
        let world = World::new();
        let copies = turn_on(&world).await;
        world.source.write(PERSON, "a", vec![1]);
        world.keys.answer_with(Some(problem));
        assert!(matches!(copies.work().await, Turn::Wait(_)));
        assert_eq!(copies.status().await.unwrap().state, CopiesState::Waiting);
        world.keys.answer_with(None);
        settle(&copies).await;
        assert_eq!(world.says(DESK, "a"), Some(1));
    }
}

#[tokio::test]
async fn one_refused_artifact_does_not_hold_up_the_others() {
    let world = World::new();
    world.source.write(PERSON, "a", vec![1]);
    world.source.write(PERSON, "b", vec![2]);
    let copies = turn_on(&world).await;
    world.source.write(PERSON, "a", vec![3]);
    world.source.write(PERSON, "b", vec![4]);
    world.keys.answer_with(Some(KeyProblem::NotTrusted));
    settle(&copies).await;
    assert_eq!(copies.status().await.unwrap().failed, 2);
    world.keys.answer_with(None);
    world.source.write(PERSON, "b", vec![5]);
    settle(&copies).await;
    assert_eq!(
        world.state(&copies, "a").await,
        Some(ArtifactCopyState::Failed)
    );
    assert_eq!(
        world.state(&copies, "b").await,
        Some(ArtifactCopyState::Copied)
    );
}

#[tokio::test]
async fn a_key_the_cloud_lost_is_replaced() {
    let world = World::new();
    world.source.write(PERSON, "a", vec![1]);
    let copies = turn_on(&world).await;
    let lost = world.cloud.copy_at(DESK, "a").unwrap().key;
    world.keys.lose(&lost.key);
    world.source.write(PERSON, "a", vec![2]);
    settle(&copies).await;
    let copy = world.cloud.copy_at(DESK, "a").unwrap();
    assert_ne!(copy.key.key, lost.key);
    assert_eq!(copy.parts.len(), 2);
}

#[tokio::test]
async fn copies_stopped_from_another_device_turn_off_here() {
    let world = World::new();
    world.source.write(PERSON, "a", vec![1]);
    let copies = turn_on(&world).await;
    let laptop = World::beside(world.cloud.clone(), world.keys.clone(), DESK);
    laptop
        .ports
        .service
        .stop_copies(&signed_in(ME, DESK), 1, "stop-it")
        .await
        .unwrap();
    world.source.write(PERSON, "a", vec![2]);
    settle(&copies).await;
    assert_eq!(copies.status().await.unwrap().state, CopiesState::Off);
    assert_eq!(world.cloud.copies_held(), 0);
    assert!(!world.cloud.is_open(DESK));
    let causes = world.causes().await;
    assert_eq!(
        causes.last().unwrap(),
        "copies: on -> off (stopped_elsewhere)"
    );
}

#[tokio::test]
async fn a_stop_from_another_device_is_noticed_when_nothing_changes_here() {
    for artifacts in [0, 1] {
        let world = World::new();
        for number in 0..artifacts {
            world
                .source
                .write(PERSON, &format!("a{number}"), vec![number]);
        }
        let copies = turn_on(&world).await;
        let desk = signed_in(ME, DESK);
        let service = &world.ports.service;
        service.stop_copies(&desk, 1, "stop-it").await.unwrap();
        world.clock.advance(7 * 60 * 60 * 1000);
        settle(&copies).await;
        assert_eq!(copies.status().await.unwrap().state, CopiesState::Off);
        assert!(!world.cloud.is_open(DESK));
        assert_eq!(
            world.causes().await.last().unwrap(),
            "copies: on -> off (stopped_elsewhere)"
        );
    }
}

#[tokio::test]
async fn a_run_started_again_elsewhere_is_taken_over() {
    let world = World::new();
    world.source.write(PERSON, "a", vec![1]);
    let copies = turn_on(&world).await;
    let service = &world.ports.service;
    let desk = signed_in(ME, DESK);
    service.start_copies(&desk, "another-start").await.unwrap();
    world.source.write(PERSON, "a", vec![2]);
    settle(&copies).await;
    assert_eq!(copies.status().await.unwrap().state, CopiesState::UpToDate);
    assert_eq!(world.says(DESK, "a"), Some(2));
}

#[tokio::test]
async fn a_missing_copy_is_sent_again_and_a_stray_one_removed() {
    let world = World::new();
    world.source.write(PERSON, "a", vec![1]);
    world.source.write(PERSON, "b", vec![1]);
    let copies = turn_on(&world).await;
    let mut stray = world.cloud.copy_at(DESK, "b").unwrap();
    stray.artifact = "gone".into();
    world.cloud.put_back(stray);
    world.cloud.lose_copy(DESK, "a");
    world.clock.advance(7 * 60 * 60 * 1000);
    settle(&copies).await;
    assert_eq!(world.says(DESK, "a"), Some(2));
    assert_eq!(world.says(DESK, "gone"), None);
    assert_eq!(world.cloud.copies_held(), 2);
}

#[tokio::test]
async fn each_computer_has_its_own_copies() {
    let world = World::new();
    world.source.write(PERSON, "a", vec![1]);
    let copies = turn_on(&world).await;
    let laptop = World::beside(world.cloud.clone(), world.keys.clone(), LAPTOP);
    laptop.source.write(PERSON, "a", vec![1]);
    turn_on(&laptop).await;
    copies.departing(&signed_in(ME, DESK), by()).await;
    assert_eq!(world.says(DESK, "a"), None);
    assert_eq!(world.says(LAPTOP, "a"), Some(1));
}

#[tokio::test(start_paused = true)]
async fn the_loop_follows_hints() {
    let world = World::new();
    let copies = std::sync::Arc::new(turn_on(&world).await);
    let running = tokio::spawn({
        let copies = copies.clone();
        async move { copies.run().await }
    });
    tokio::time::sleep(Duration::from_secs(1)).await;
    world.source.write(PERSON, "a", vec![1]);
    copies.artifacts_changed();
    for _ in 0..200 {
        if world.says(DESK, "a").is_some() {
            break;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    assert_eq!(world.says(DESK, "a"), Some(1));
    world.source.write(PERSON, "a", vec![2]);
    tokio::time::sleep(Duration::from_secs(20 * 60)).await;
    assert_eq!(world.says(DESK, "a"), Some(2));
    running.abort();
}

struct ChangesWhileRead {
    source: Arc<MemorySource>,
    left: AtomicUsize,
}

#[async_trait::async_trait]
impl CopySource for ChangesWhileRead {
    async fn owned(
        &self,
        person: &str,
        after: Option<&str>,
        limit: usize,
    ) -> Result<Vec<OwnedArtifact>, SourceProblem> {
        self.source.owned(person, after, limit).await
    }

    async fn change_of(&self, person: &str, artifact: &str) -> Result<Option<u64>, SourceProblem> {
        self.source.change_of(person, artifact).await
    }

    async fn sees(&self, person: &str, artifact: &str) -> Result<bool, SourceProblem> {
        self.source.sees(person, artifact).await
    }

    async fn artifact(
        &self,
        person: &str,
        artifact: &str,
    ) -> Result<SourceArtifact, SourceProblem> {
        self.source.artifact(person, artifact).await
    }

    async fn read(
        &self,
        artifact: &str,
        version: u32,
        offset: u64,
        most: usize,
    ) -> Result<Vec<u8>, SourceProblem> {
        let read = self.source.read(artifact, version, offset, most).await;
        if self.left.fetch_sub(1, Ordering::SeqCst) > 1 {
            self.source.write(PERSON, artifact, vec![9]);
        } else {
            self.left.store(1, Ordering::SeqCst);
        }
        read
    }
}

#[tokio::test]
async fn a_change_made_while_sending_is_sent_next() {
    let mut world = World::new();
    world.source.write(PERSON, "a", vec![1]);
    world.ports.source = Arc::new(ChangesWhileRead {
        source: world.source.clone(),
        left: AtomicUsize::new(4),
    });
    let copies = world.copies();
    copies.set(by(), "on", true).await.unwrap();
    copies.work().await;
    let state = world.state(&copies, "a").await;
    assert_eq!(state, Some(ArtifactCopyState::Waiting));
    for _ in 0..3 {
        settle(&copies).await;
    }
    assert_eq!(world.cloud.copy_at(DESK, "a").unwrap().parts.len(), 4);
    let state = world.state(&copies, "a").await;
    assert_eq!(state, Some(ArtifactCopyState::Copied));
}

#[tokio::test]
async fn artifacts_that_cannot_be_read_do_not_hold_up_the_others() {
    let world = World::new();
    let broken = ["a", "b", "c", "d", "e"];
    for name in broken {
        world.source.write(PERSON, name, vec![1]);
        world.source.make_readable(name, false);
    }
    world.source.write(PERSON, "f", vec![1]);
    let copies = world.copies();
    copies.set(by(), "on", true).await.unwrap();
    for _ in 0..4 {
        copies.work().await;
    }
    assert_eq!(world.says(DESK, "f"), Some(1));
    for name in ["a", "b", "c", "d"] {
        world.source.delete(name);
    }
    world.source.write(PERSON, "g", vec![1]);
    assert!(matches!(copies.work().await, Turn::Later(_)));
    assert_eq!(world.says(DESK, "g"), Some(1));
    let status = copies.status().await.unwrap();
    assert_eq!((status.state, status.waiting), (CopiesState::Copying, 1));
    world.source.make_readable("e", true);
    settle(&copies).await;
    assert_eq!(world.says(DESK, "e"), Some(1));
}

#[tokio::test]
async fn copies_restored_from_a_backup_are_brought_up_to_date() {
    for missed in [1, 2] {
        restored_after(missed).await;
    }
}

async fn restored_after(missed: usize) {
    let world = World::new();
    world.source.write(PERSON, "a", b"one".to_vec());
    let copies = turn_on(&world).await;
    let backup = world.cloud.backup();
    for _ in 0..missed {
        world.source.write(PERSON, "a", b"next".to_vec());
        settle(&copies).await;
    }
    assert_eq!(world.says(DESK, "a"), Some(1 + missed as u64));
    let laptop = World::beside(world.cloud.clone(), world.keys.clone(), LAPTOP);
    let newest = 1 + missed as u32;
    let read = content(&laptop.reader(), DESK, "a", newest).await;
    assert_eq!(read, b"next");
    let revision = world.cloud.copy_at(DESK, "a").unwrap().revision;
    world.cloud.restore(backup);
    world.clock.advance(7 * 60 * 60 * 1000);
    settle(&copies).await;
    let read = content(&laptop.reader(), DESK, "a", newest).await;
    assert_eq!(read, b"next");
    let copy = world.cloud.copy_at(DESK, "a").unwrap();
    assert_eq!(
        (copy.revision, copy.parts.len()),
        (revision + 1, 1 + missed)
    );
    let calls = world.cloud.parts_sent();
    world.clock.advance(7 * 60 * 60 * 1000);
    settle(&copies).await;
    assert_eq!(world.cloud.parts_sent(), calls);
}

#[tokio::test]
async fn a_removal_that_fails_is_recorded_once() {
    let world = World::new();
    world.source.write(PERSON, "a", vec![1]);
    let copies = turn_on(&world).await;
    let before = world.causes().await.len();
    world.source.delete("a");
    world.cloud.faults.always(Fault::Refuse);
    for _ in 0..3 {
        copies.work().await;
        copies.artifacts_changed();
    }
    world.cloud.faults.heal();
    settle(&copies).await;
    assert_eq!(world.cloud.copies_held(), 0);
    assert_eq!(
        world.causes().await[before..],
        [
            "a: leaving -> not_removed (cloud_unavailable)",
            "a: not_removed -> only_here (artifact_gone)",
        ]
    );
}

#[tokio::test]
async fn a_key_is_removed_when_its_artifact_went_while_copies_were_off() {
    let world = World::new();
    world.source.write(PERSON, "a", vec![1]);
    world.source.write(PERSON, "b", vec![1]);
    let copies = turn_on(&world).await;
    copies.set(by(), "off", false).await.unwrap();
    settle(&copies).await;
    world.source.delete("a");
    copies.set(by(), "on", true).await.unwrap();
    settle(&copies).await;
    assert_eq!((world.keys.count(), world.cloud.copies_held()), (1, 1));
}

#[tokio::test]
async fn a_clock_that_steps_back_changes_nothing() {
    let world = World::new();
    let copies = world.copies();
    copies.set(by(), "on", true).await.unwrap();
    world.clock.step_back(5);
    settle(&copies).await;
    assert_eq!(copies.status().await.unwrap().state, CopiesState::UpToDate);
}

#[tokio::test]
async fn a_full_account_keeps_the_newest_version_when_saving_all_is_too_much() {
    let world = World::new();
    world.source.write(PERSON, "a", vec![1; 3_000]);
    let copies = turn_on(&world).await;
    world.cloud.allow_bytes(4_000);
    world.source.write(PERSON, "a", vec![2; 3_000]);
    settle(&copies).await;
    assert_eq!(world.cloud.copy_at(DESK, "a").unwrap().parts.len(), 1);
    let copied = Some(ArtifactCopyState::Copied);
    assert_eq!(world.state(&copies, "a").await, copied);
}

#[tokio::test(start_paused = true)]
async fn a_first_copy_that_arrives_during_its_removal_is_refused() {
    for nth in 0..6 {
        let world = World::new();
        let copies = turn_on(&world).await;
        world.source.write(PERSON, "a", vec![1]);
        world.cloud.faults.break_from(nth, Fault::ArriveLate);
        copies.work().await;
        world.cloud.faults.heal();
        world.source.delete("a");
        let slow = Fault::Slow(Duration::from_secs(30));
        world.keys.faults.break_next(1, slow);
        tokio::join!(settle(&copies), async {
            tokio::time::sleep(Duration::from_secs(10)).await;
            world.cloud.late_requests_arrive();
        });
        assert_eq!(world.cloud.copies_held(), 0, "{nth}");
    }
}

#[tokio::test]
async fn many_deleted_artifacts_are_removed_a_page_at_a_time() {
    let world = World::new();
    let copies = turn_on(&world).await;
    for number in 0..450 {
        let mut item = Item::new(&format!("a{number:03}"));
        item.fact = item.fact.before_saving();
        let written = world.store.write_item(ME, 1, &item, None, None).await;
        written.unwrap();
    }
    for number in (0..450).step_by(50) {
        world
            .source
            .write(PERSON, &format!("a{number:03}"), vec![1]);
    }
    let status = copies.status().await.unwrap();
    assert_eq!((status.state, status.waiting), (CopiesState::Copying, 9));
    world.clock.advance(7 * 60 * 60 * 1000);
    settle(&copies).await;
    let status = copies.status().await.unwrap();
    assert_eq!((status.state, status.copied), (CopiesState::UpToDate, 9));
    assert_eq!(world.cloud.copies_held(), 9);
    assert_eq!(world.store.items(ME, None, 1_000).await.unwrap().len(), 9);
}

#[tokio::test]
async fn no_page_of_what_is_kept_here_is_larger_than_200() {
    let world = World::new();
    let copies = turn_on(&world).await;
    for number in 0..450 {
        let mut item = Item::new(&format!("a{number:03}"));
        item.fact = item.fact.before_saving();
        let written = world.store.write_item(ME, 1, &item, None, None).await;
        written.unwrap();
    }
    world.clock.advance(7 * 60 * 60 * 1000);
    copies.status().await.unwrap();
    settle(&copies).await;
    assert_eq!(world.store.largest_page.load(Ordering::Relaxed), 200);
}
