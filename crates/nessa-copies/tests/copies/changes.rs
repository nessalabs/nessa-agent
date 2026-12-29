use crate::world::{by, settle, signed_in, turn_on, World, DESK, ME, PERSON};
use nessa_copies::application::{ChangeProblem, CopiesState, CopiesStore, StatusProblem};
use nessa_copies::domain::{CopyEvent, KeyProblem};
use nessa_copies::stand_ins::Fault;
use std::sync::{Arc, Mutex};

#[tokio::test]
async fn turning_off_stops_and_every_change_is_recorded() {
    let world = World::new();
    world.source.write(PERSON, "a", vec![1]);
    let copies = turn_on(&world).await;
    copies.set_artifact(by(), "r1", "a", false).await.unwrap();
    let status = copies.set(by(), "r2", false).await.unwrap();
    assert_eq!(status.state, CopiesState::Stopping);
    settle(&copies).await;
    assert_eq!(copies.status().await.unwrap().state, CopiesState::Off);
    assert!(!world.cloud.is_open(DESK));
    assert_eq!(
        world.causes().await,
        [
            "copies: off -> starting (asked)",
            "copies: starting -> on (cloud_answered)",
            "a: included -> left_out (asked)",
            "copies: on -> stopping (asked)",
            "copies: stopping -> off (cloud_answered)",
        ]
    );
    let events = nessa_copies::application::CopiesStore::events(&*world.store, ME);
    let events = events.await.unwrap();
    assert_eq!(events[0].principal.as_deref(), Some(PERSON));
    assert_eq!(events[1].principal, None);
}

#[tokio::test]
async fn the_same_request_gives_the_same_answer_and_a_reused_one_is_refused() {
    let world = World::new();
    world.source.write(PERSON, "a", vec![1]);
    let copies = turn_on(&world).await;
    copies.set(by(), "request-on", true).await.unwrap();
    let reused = copies.set(by(), "request-on", false).await;
    assert_eq!(reused, Err(ChangeProblem::RequestReused));
    let reused = copies.set_artifact(by(), "request-on", "a", false).await;
    assert_eq!(reused, Err(ChangeProblem::RequestReused));
    copies.set_artifact(by(), "r1", "a", false).await.unwrap();
    copies.set_artifact(by(), "r2", "a", true).await.unwrap();
    let status = copies.set_artifact(by(), "r1", "a", false).await.unwrap();
    assert_eq!(status.only_here, 0);
}

#[tokio::test]
async fn a_request_id_as_long_as_the_contract_allows_is_remembered_whole() {
    let world = World::new();
    world.source.write(PERSON, "a", vec![1]);
    let copies = world.copies();
    let long = |last: &str| format!("{}{last}", "x".repeat(255));
    for _ in 0..2 {
        copies.set(by(), &long("1"), true).await.unwrap();
        let request = long("2");
        let left_out = copies.set_artifact(by(), &request, "a", false).await;
        left_out.unwrap();
    }
    let reused = copies.set(by(), &long("1"), false).await;
    assert_eq!(reused, Err(ChangeProblem::RequestReused));
}

#[tokio::test]
async fn turning_on_says_what_is_missing() {
    let world = World::new();
    let copies = world.copies();
    world.keys.answer_with(Some(KeyProblem::Missing));
    let answer = copies.set(by(), "r", true).await;
    assert_eq!(answer, Err(ChangeProblem::AccountKeyMissing));
    world.keys.answer_with(None);
    let missing = copies.set_artifact(by(), "r", "nothing", false).await;
    assert_eq!(missing, Err(ChangeProblem::ArtifactNotFound));
    world.sign_ins.set(Ok(None));
    let answer = copies.set(by(), "r", true).await;
    assert_eq!(answer, Err(ChangeProblem::NotConnected));
    world.sign_ins.set(Err(KeyProblem::VaultLocked));
    let answer = copies.set(by(), "r", true).await;
    assert_eq!(answer, Err(ChangeProblem::VaultLocked));
}

#[tokio::test]
async fn a_refused_change_is_recorded_with_who_asked_for_what() {
    let world = World::new();
    world.source.write(PERSON, "a", vec![1]);
    let copies = world.copies();
    world.keys.answer_with(Some(KeyProblem::Missing));
    copies.set(by(), "r1", true).await.unwrap_err();
    world.keys.answer_with(None);
    let missing = copies.set_artifact(by(), "r2", "nothing", false).await;
    missing.unwrap_err();
    copies.set_artifact(by(), "r3", "a", false).await.unwrap();
    copies.set(by(), "r3", false).await.unwrap_err();
    world.sign_ins.set(Ok(None));
    copies.set(by(), "r4", false).await.unwrap_err();
    world.sign_ins.set(Err(KeyProblem::VaultLocked));
    copies
        .set_artifact(by(), "r5", "a", true)
        .await
        .unwrap_err();
    assert_eq!(
        world.causes().await,
        [
            "copies: off -> off (account_key_missing)",
            "nothing: included -> included (artifact_not_found)",
            "a: included -> left_out (asked)",
            "copies: off -> off (request_conflict)",
            "copies: unknown -> unknown (not_connected)",
            "a: unknown -> unknown (vault_locked)",
        ]
    );
    let events = world.events().await;
    let said: Vec<_> = events
        .iter()
        .map(|event| (event.account.as_deref(), event.asked.as_deref()))
        .collect();
    assert_eq!(
        said,
        [
            (Some(ME), Some("on")),
            (Some(ME), Some("leave_out")),
            (Some(ME), None),
            (Some(ME), Some("off")),
            (None, Some("off")),
            (None, Some("copy")),
        ]
    );
    let is_mine = |event: &CopyEvent| event.principal.as_deref() == Some(PERSON);
    assert!(events.iter().all(is_mine));
}

#[tokio::test]
async fn a_change_that_cannot_be_recorded_is_not_made() {
    let world = World::new();
    let copies = world.copies();
    world.store.faults.always(Fault::Refuse);
    let answer = copies.set(by(), "r", true).await;
    assert_eq!(answer, Err(ChangeProblem::StorageUnavailable));
    world.store.faults.heal();
    assert_eq!(world.causes().await, Vec::<String>::new());
    assert_eq!(copies.status().await.unwrap().state, CopiesState::Off);
}

#[tokio::test]
async fn nothing_is_there_after_signing_out_even_when_requests_arrive_late() {
    let world = World::new();
    world.source.write(PERSON, "a", vec![1]);
    let copies = turn_on(&world).await;
    world.source.write(PERSON, "a", vec![2]);
    world.cloud.faults.always(Fault::ArriveLate);
    copies.work().await;
    world.cloud.faults.heal();
    world.signs_out(&copies).await;
    world.cloud.late_requests_arrive();
    settle(&copies).await;
    assert_eq!(world.cloud.copies_held(), 0);
    assert!(!world.cloud.is_open(DESK));
}

#[tokio::test(start_paused = true)]
async fn signing_out_drops_the_work_in_hand() {
    let world = World::new();
    world.source.write(PERSON, "a", vec![1]);
    let copies = Arc::new(turn_on(&world).await);
    world.source.write(PERSON, "a", vec![2]);
    let calls = 3;
    world.cloud.faults.break_call(calls, Fault::HangAfter);
    let working = tokio::spawn({
        let copies = copies.clone();
        async move { copies.work().await }
    });
    while world.cloud.faults.calls() <= calls {
        tokio::task::yield_now().await;
    }
    copies.departing(&signed_in(ME, DESK), by()).await;
    working.await.unwrap();
    assert_eq!(world.cloud.copies_held(), 0);
    assert_eq!(copies.status().await.unwrap().state, CopiesState::Off);
}

#[tokio::test(start_paused = true)]
async fn an_offline_sign_out_finishes_and_the_stop_waits_for_the_same_account() {
    for fault in [Fault::Refuse, Fault::HangBefore] {
        let world = World::new();
        world.source.write(PERSON, "a", vec![1]);
        let copies = turn_on(&world).await;
        world.cloud.faults.always(fault);
        let before = tokio::time::Instant::now();
        copies.departing(&signed_in(ME, DESK), by()).await;
        assert!(before.elapsed() <= std::time::Duration::from_secs(10));
        world.cloud.faults.heal();
        world.signs_in(&copies, Some(signed_in("account_you", DESK)));
        settle(&copies).await;
        assert_eq!(world.says(DESK, "a"), Some(1));
        assert_eq!(copies.status().await.unwrap().state, CopiesState::Off);
        world.signs_in(&copies, Some(signed_in(ME, DESK)));
        settle(&copies).await;
        assert_eq!(world.cloud.copies_held(), 0);
        assert_eq!(copies.status().await.unwrap().state, CopiesState::Off);
    }
}

#[tokio::test]
async fn signing_out_deletes_this_computers_copies_and_keeps_the_originals() {
    let world = World::new();
    world.source.write(PERSON, "a", b"one".to_vec());
    let copies = turn_on(&world).await;
    assert_eq!(world.cloud.copies_held(), 1);
    copies.departing(&signed_in(ME, DESK), by()).await;
    assert_eq!(world.cloud.copies_held(), 0);
    let original = world.ports.source.read("a", 1, 0, 10).await.unwrap();
    assert_eq!(original, b"one");
    assert_eq!(copies.status().await.unwrap().state, CopiesState::Off);
}

#[tokio::test]
async fn a_sign_out_that_cannot_be_written_down_is_owed_once_it_can() {
    for same_person_at_once in [false, true] {
        an_unwritten_sign_out(same_person_at_once).await;
    }
}

async fn an_unwritten_sign_out(same_person_at_once: bool) {
    let world = World::new();
    world.source.write(PERSON, "a", vec![1]);
    let copies = turn_on(&world).await;
    world.store.faults.always(Fault::Refuse);
    copies.departing(&signed_in(ME, DESK), by()).await;
    world.store.faults.heal();
    if same_person_at_once {
        world.signs_in(&copies, Some(signed_in(ME, DESK)));
        copies.set(by(), "on-again", true).await.unwrap();
        assert_eq!(world.cloud.copies_held(), 0);
        copies.set(by(), "off-again", false).await.unwrap();
    } else {
        world.signs_in(&copies, None);
        settle(&copies).await;
    }
    let events = nessa_copies::application::CopiesStore::events(&*world.store, ME).await;
    let events = events.unwrap();
    let owed = events.iter().find(|one| one.cause == "signed_out").unwrap();
    assert_eq!(
        (owed.before.as_str(), owed.after.as_str()),
        ("on", "stopping")
    );
    assert_eq!(owed.principal.as_deref(), Some(PERSON));
    world.signs_in(&copies, Some(signed_in(ME, DESK)));
    settle(&copies).await;
    assert_eq!(world.cloud.copies_held(), 0);
    assert_eq!(copies.status().await.unwrap().state, CopiesState::Off);
}

#[tokio::test(start_paused = true)]
async fn turning_off_drops_the_work_in_hand() {
    let world = World::new();
    world.source.write(PERSON, "a", vec![1]);
    let copies = Arc::new(turn_on(&world).await);
    world.source.write(PERSON, "a", vec![2]);
    world.cloud.faults.break_call(3, Fault::HangAfter);
    let working = tokio::spawn({
        let copies = copies.clone();
        async move { copies.work().await }
    });
    while world.cloud.faults.calls() <= 3 {
        tokio::task::yield_now().await;
    }
    copies.set(by(), "off", false).await.unwrap();
    working.await.unwrap();
    settle(&copies).await;
    assert_eq!(world.cloud.copies_held(), 0);
}

#[tokio::test]
async fn signing_in_as_somebody_else_leaves_a_stop_that_is_owed() {
    let world = World::new();
    world.source.write(PERSON, "a", vec![1]);
    let copies = turn_on(&world).await;
    let calls = world.cloud.faults.calls();
    world.sign_ins.set(Ok(Some(signed_in("account_you", DESK))));
    settle(&copies).await;
    assert_eq!(world.cloud.faults.calls(), calls);
    let owed = "copies: on -> stopping (other_account)";
    assert_eq!(world.causes().await.last().unwrap(), owed);
    world.sign_ins.set(Ok(Some(signed_in(ME, DESK))));
    settle(&copies).await;
    assert_eq!(world.cloud.copies_held(), 0);
}

#[tokio::test]
async fn signing_out_while_starting_leaves_no_open_shelf() {
    for fault in [Fault::ArriveLate, Fault::LoseAnswer, Fault::Refuse] {
        let world = World::new();
        let copies = world.copies();
        copies.set(by(), "r", true).await.unwrap();
        world.cloud.faults.always(fault);
        copies.work().await;
        world.cloud.faults.heal();
        copies.departing(&signed_in(ME, DESK), by()).await;
        world.cloud.late_requests_arrive();
        assert_eq!(copies.status().await.unwrap().state, CopiesState::Off);
        assert!(!world.cloud.is_open(DESK));
    }
}

#[tokio::test]
async fn a_start_too_old_to_repeat_is_learned_from_the_shelf() {
    for stopped_elsewhere in [true, false] {
        let world = World::new();
        let copies = world.copies();
        copies.set(by(), "r", true).await.unwrap();
        world.cloud.faults.always(Fault::LoseAnswer);
        copies.work().await;
        world.cloud.faults.heal();
        if stopped_elsewhere {
            let service = &world.ports.service;
            let desk = signed_in(ME, DESK);
            service
                .stop_copies(&desk, &desk.gateway, 1, "stop-it")
                .await
                .unwrap();
        }
        world.clock.advance(8 * 24 * 60 * 60 * 1000);
        world.cloud.forget_requests();
        settle(&copies).await;
        assert_eq!(world.cloud.is_open(DESK), !stopped_elsewhere);
        let state = copies.status().await.unwrap().state;
        let expected = if stopped_elsewhere {
            CopiesState::Off
        } else {
            CopiesState::UpToDate
        };
        assert_eq!(state, expected);
    }
}

#[tokio::test]
async fn turning_on_again_while_stopping_stops_first() {
    let world = World::new();
    world.source.write(PERSON, "a", vec![1]);
    let copies = turn_on(&world).await;
    copies.set(by(), "r1", false).await.unwrap();
    copies.set(by(), "r2", true).await.unwrap();
    assert_eq!(world.cloud.copies_held(), 0);
    settle(&copies).await;
    assert_eq!(world.says(DESK, "a"), Some(2));
}

#[tokio::test]
async fn copies_turn_on_only_where_artifacts_can_be_read() {
    let world = World::new();
    let copies = world.copies();
    world.source.faults.always(Fault::Refuse);
    let refused = copies.set(by(), "r", true).await;
    assert_eq!(refused, Err(ChangeProblem::StorageUnavailable));
    world.source.faults.heal();
    assert_eq!(copies.status().await.unwrap().state, CopiesState::Off);
}

#[tokio::test]
async fn a_change_that_was_made_is_answered_when_the_status_cannot_be_read() {
    let world = World::new();
    world.source.write(PERSON, "a", vec![1]);
    let copies = world.copies();
    world.source.faults.break_from(1, Fault::Refuse);
    let status = copies.set(by(), "on", true).await.unwrap();
    assert_eq!(status.state, CopiesState::Starting);
    world.source.faults.always(Fault::Refuse);
    let status = copies.set(by(), "off", false).await.unwrap();
    assert_eq!(status.state, CopiesState::Stopping);
    settle(&copies).await;
    world.source.faults.heal();
    world.source.faults.break_from(1, Fault::Refuse);
    let status = copies.set_artifact(by(), "one", "a", false).await.unwrap();
    assert_eq!(status.state, CopiesState::Off);
}

#[tokio::test]
async fn spec_copy_025_a_change_admitted_for_one_account_never_lands_in_another() {
    let world = World::new();
    world.source.write(PERSON, "a", vec![1]);
    let copies = world.copies();
    let for_another = || nessa_copies::domain::ByPerson {
        account: Some("another account".into()),
        ..by()
    };
    let on = copies.set(for_another(), "on", true).await;
    assert_eq!(on, Err(ChangeProblem::NotConnected));
    assert_eq!(copies.status().await.unwrap().state, CopiesState::Off);
    let left_out = copies.set_artifact(for_another(), "one", "a", false).await;
    assert_eq!(left_out, Err(ChangeProblem::NotConnected));
    world.sign_ins.set(Ok(None));
    copies.set(for_another(), "on", true).await.unwrap_err();
    let kept = world.store.store.events("another account").await.unwrap();
    let kept: Vec<_> = kept
        .iter()
        .map(|one| {
            (
                one.account.as_deref(),
                one.asked.as_deref(),
                one.cause.as_str(),
            )
        })
        .collect();
    let another = Some("another account");
    assert_eq!(
        kept,
        [
            (another, Some("on"), "not_connected"),
            (another, Some("leave_out"), "not_connected"),
            (another, Some("on"), "not_connected"),
        ]
    );
    world.sign_ins.set(Ok(Some(signed_in(ME, DESK))));
    copies.set(by(), "mine", true).await.unwrap();
    assert!(copies.set(for_another(), "off", false).await.is_err());
    settle(&copies).await;
    assert_eq!(copies.status().await.unwrap().copied, 1);
}

#[tokio::test]
async fn an_artifact_of_somebody_else_is_not_chosen_while_copies_are_on_for_another() {
    let world = World::new();
    world.source.write(PERSON, "a", vec![1]);
    world.source.write("somebody else", "theirs", vec![1]);
    let copies = turn_on(&world).await;
    let somebody = nessa_copies::domain::ByPerson {
        principal: "somebody else".into(),
        ..by()
    };
    let refused = copies.set_artifact(somebody, "r", "theirs", true).await;
    assert_eq!(refused, Err(ChangeProblem::NotCopyable));
    let causes = world.causes().await;
    assert!(
        causes.last().unwrap().contains("not_copyable"),
        "{causes:?}"
    );
}

#[tokio::test]
async fn a_sign_in_that_cannot_be_read_is_not_called_a_locked_vault() {
    let world = World::new();
    let copies = turn_on(&world).await;
    for (problem, answer) in [
        (KeyProblem::VaultLocked, StatusProblem::VaultLocked),
        (
            KeyProblem::StorageUnavailable,
            StatusProblem::StorageUnavailable,
        ),
    ] {
        world.sign_ins.set(Err(problem));
        assert_eq!(copies.status().await, Err(answer));
    }
}

#[derive(Clone, Default)]
struct Log(Arc<Mutex<Vec<u8>>>);

impl std::io::Write for Log {
    fn write(&mut self, line: &[u8]) -> std::io::Result<usize> {
        self.0.lock().unwrap().write(line)
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

#[tokio::test]
async fn a_refusal_that_cannot_be_recorded_goes_to_the_log() {
    let log = Log::default();
    let writer = log.clone();
    let lines = tracing_subscriber::fmt()
        .with_ansi(false)
        .with_writer(move || writer.clone())
        .finish();
    let _logs = tracing::subscriber::set_default(lines);
    let world = World::new();
    let copies = world.copies();
    world.store.faults.always(Fault::Refuse);
    let answer = copies.set(by(), "r", true).await;
    assert_eq!(answer, Err(ChangeProblem::StorageUnavailable));
    let log = String::from_utf8(log.0.lock().unwrap().clone()).unwrap();
    let line = log
        .lines()
        .find(|line| line.contains("a refusal was not recorded"));
    let line = line.unwrap();
    assert!(
        line.contains("cause=\"storage_unavailable\"") && line.contains("asked=\"on\""),
        "{line}"
    );
}
