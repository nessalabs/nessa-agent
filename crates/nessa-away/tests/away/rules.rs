use crate::support::*;
use nessa_agent_domain::agent_execution::{executions::MessageKind, tools::ToolStatus};
use nessa_agent_ports::agent_execution::executions::ExecutionUpdate;
use nessa_away::{
    application::{AwayRecords, Place, ThreadStands, Turn},
    domain::AwayError,
};
use nessa_away_core::{Away, Machine, Site, Stands, Work};
use serde_json::json;
use std::{path::Path, sync::Arc, time::Duration};
use tokio::sync::watch;

fn their() -> Place {
    Place::Machine(THEIRS.into())
}

#[tokio::test]
async fn spec_away_007_an_unknown_place_names_the_known_ones() {
    let world = World::new();
    let ask = world.ask(THREAD, Place::Machine("nowhere".into()));
    let told = world.aways.admit(ask).await.unwrap_err();
    assert!(matches!(told, AwayError::UnknownPlace(_)));
    assert!(told.to_string().contains(THEIRS), "{told}");
    assert_eq!(world.records().list().unwrap().records, []);
    assert_eq!(git(&world.project, &["branch", "--list", "nessa/*"]), "");
}

#[tokio::test]
async fn spec_away_007_a_folder_without_git_is_refused() {
    let world = World::new();
    let plain = tempfile::tempdir().unwrap();
    let mut ask = world.ask(THREAD, Place::New);
    ask.folder = Some(plain.path().into());
    assert_eq!(world.aways.admit(ask).await, Err(AwayError::NotGit));
    let mut ask = world.ask(THREAD, Place::New);
    ask.folder = None;
    assert_eq!(world.aways.admit(ask).await, Err(AwayError::NoProject));
    git(plain.path(), &["init", "-q"]);
    let mut ask = world.ask(THREAD, Place::New);
    ask.folder = Some(plain.path().into());
    assert_eq!(world.aways.admit(ask).await, Err(AwayError::NoCommit));
    assert_eq!(world.records().list().unwrap().records, []);
}

#[tokio::test]
async fn spec_away_007_a_project_around_the_folder_is_not_looked_for_past_the_ceiling() {
    let world = World::new();
    let ceiling = world.project.canonicalize().unwrap();
    let inside = ceiling.join("inside");
    std::fs::create_dir(&inside).unwrap();
    std::env::set_var("GIT_CEILING_DIRECTORIES", &ceiling);
    let mut ask = world.ask(THREAD, Place::New);
    ask.folder = Some(inside);
    assert_eq!(world.aways.admit(ask).await, Err(AwayError::NotGit));
}

#[tokio::test]
async fn spec_away_007_no_cloud_is_refused() {
    let world = World::new();
    let no = AwayError::NoCloud("connect one".into());
    *world.cloud.refuses.lock().unwrap() = Some(no.clone());
    let told = world.aways.admit(world.ask(THREAD, Place::New)).await;
    assert_eq!(told, Err(no));
    world.aways.admit(world.ask(THREAD, their())).await.unwrap();
}

#[tokio::test]
async fn spec_away_007_past_the_maximum_is_refused() {
    let world = World::new();
    let (first, second) = tokio::join!(
        world.aways.admit(world.ask("one-thread", Place::New)),
        world.aways.admit(world.ask("two-threads", Place::New)),
    );
    let refused = [first, second]
        .into_iter()
        .filter(|told| *told == Err(AwayError::TooMany(1)))
        .count();
    assert_eq!(refused, 1);
    assert_eq!(world.records().list().unwrap().records.len(), 1);
    assert!(world.cloud.log().is_empty());
}

#[tokio::test]
async fn spec_away_009_a_turn_works_on_the_project_as_it_is_and_brings_its_work_home() {
    let world = World::new();
    std::fs::write(world.project.join("app/a.txt"), "two\n").unwrap();
    std::fs::write(world.project.join("staged.txt"), "staged\n").unwrap();
    git(&world.project, &["add", "staged.txt"]);
    std::fs::write(world.project.join("new.txt"), "new\n").unwrap();
    std::fs::write(world.project.join("ignored"), "x").unwrap();
    std::fs::write(world.project.join(".env"), "KEY=1").unwrap();
    std::fs::write(world.project.join("app/.env.local"), "KEY=2").unwrap();
    let before = git(&world.project, &["status", "--porcelain"]);

    let mut ask = world.ask(THREAD, Place::New);
    ask.folder = Some(world.project.join("app"));
    let placed = world.aways.admit(ask).await.unwrap();
    assert_eq!(placed.branch, "nessa/11111111");
    assert_eq!(placed.folder, world.home().join("app"));
    assert_eq!(git(&world.project, &["status", "--porcelain"]), before);
    assert_eq!(git(&world.project, &["branch", "--show-current"]), "main");

    *world.cloud.far.writes.lock().unwrap() = vec![("made.txt".into(), "there")];
    let (ended, heard) = world.turn("one").await;
    assert_eq!(ended, Ok("Completed".into()));
    let there = world.cloud.root.join(&world.record().machine.id);
    let there = there.join(world.record().far_root());
    assert_eq!(std::fs::read(there.join("app/a.txt")).unwrap(), b"two\n");
    assert_eq!(
        std::fs::read(there.join("staged.txt")).unwrap(),
        b"staged\n"
    );
    assert_eq!(std::fs::read(there.join("new.txt")).unwrap(), b"new\n");
    assert!(!there.join("ignored").exists());
    assert_eq!(std::fs::read(there.join(".env")).unwrap(), b"KEY=1");
    assert_eq!(
        std::fs::read(there.join("app/.env.local")).unwrap(),
        b"KEY=2"
    );
    let told = heard.steps();
    assert!(
        !told.iter().any(|(_, _, said)| said.contains(".env")),
        "{told:?}"
    );

    assert_eq!(
        std::fs::read(placed.folder.join("made.txt")).unwrap(),
        b"there"
    );
    assert_eq!(std::fs::read(world.home().join(".env")).unwrap(), b"KEY=1");
    assert_eq!(world.record().away.work(), Work::Home);
    assert_eq!(git(&world.project, &["status", "--porcelain"]), before);
}

#[tokio::test]
async fn spec_away_010_a_turn_arrives_once() {
    let world = World::new();
    world
        .aways
        .admit(world.ask(THREAD, Place::New))
        .await
        .unwrap();
    world.cloud.far.does([Does::Answers("Hello from there")]);
    *world.cloud.far.lost.lock().unwrap() = 3;
    let (ended, heard) = world.turn("one").await;
    assert_eq!(ended, Ok("Completed".into()));
    assert_eq!(heard.text(), "Hello from there");
    let ends_with_its_reply = {
        let told = heard.0.lock().unwrap();
        let is_tool = |update: &ExecutionUpdate| matches!(update, ExecutionUpdate::Tool(_));
        let is_text = |update: &ExecutionUpdate| matches!(update, ExecutionUpdate::Message(chunk) if chunk.kind() == MessageKind::Text);
        told.iter().rposition(is_tool) < told.iter().rposition(is_text)
    };
    assert!(ends_with_its_reply, "{:?}", heard.0);
    let (ended, _) = world.turn("two").await;
    assert_eq!(ended, Ok("Completed".into()));
    let far = &world.cloud.far;
    assert_eq!(far.asked("sessions.create").len(), 1);
    assert_eq!(far.asked("sessions.send")[1]["text"], "Do two");
    assert_eq!(world.cloud.log(), ["make"]);
}

#[tokio::test]
async fn spec_away_010_stop_reaches_the_other_machine() {
    let world = World::new();
    world
        .aways
        .admit(world.ask(THREAD, Place::New))
        .await
        .unwrap();
    world.cloud.far.does([Does::Runs]);
    let heard = Heard::default();
    let (stop, stopped) = watch::channel(false);
    let asked = turn("one");
    let (ended, ()) = tokio::join!(world.aways.turn(&asked, &heard, stopped), async {
        while heard.text().is_empty() {
            tokio::time::sleep(Duration::from_millis(1)).await;
        }
        stop.send_replace(true);
    });
    assert_eq!(format!("{:?}", ended.unwrap()), "Cancelled");
    assert_eq!(world.cloud.far.asked("turns.stop").len(), 1);
    assert_eq!(world.record().away.work(), Work::Home);
}

#[tokio::test]
async fn spec_away_010_a_failure_there_is_told() {
    let world = World::new();
    world
        .aways
        .admit(world.ask(THREAD, Place::New))
        .await
        .unwrap();
    world.cloud.far.does([Does::Fails("Sign in to Claude")]);
    let (ended, _) = world.turn("one").await;
    assert_eq!(
        ended,
        Err(AwayError::TurnFailed("Sign in to Claude".into()))
    );
    assert_eq!(world.record().away.work(), Work::Home);
}

#[tokio::test]
async fn spec_away_010_a_turn_that_is_sent_again_there_is_still_the_same_turn() {
    for first in ["failed", "cancelled", "unresolved"] {
        let world = placed(World::new()).await;
        let far = &world.cloud.far;
        far.does([Does::EndsFirst(first, Box::new(Does::Answers("done")))]);
        let (ended, heard) = world.turn("one").await;
        assert_eq!(ended, Ok("Completed".into()), "{first}");
        let text = heard.text();
        assert!(
            text.starts_with("begun") && text.ends_with("done"),
            "{text}"
        );
        assert_eq!(far.asked("sessions.send").len(), 1);
        assert_eq!(world.record().running, None);
        assert_eq!(world.record().away.work(), Work::Home);
    }
}

#[tokio::test]
async fn spec_away_010_stop_ends_the_try_that_runs_there() {
    let world = placed(World::new()).await;
    let far = &world.cloud.far;
    far.does([Does::EndsFirst("failed", Box::new(Does::Runs))]);
    let working = |text: &str| text.contains("working");
    let ended = stopped_once(&world, working).await;
    assert_eq!(format!("{:?}", ended.unwrap()), "Cancelled");
    let stops = far.asked("turns.stop");
    assert_eq!(stops.len(), 1);
    assert_ne!(stops[0]["turnId"], far.asked("sessions.send")[0]["turnId"]);
    assert_eq!(world.record().away.work(), Work::Home);
}

#[tokio::test]
async fn spec_away_013_a_restart_stops_the_try_that_runs_there() {
    let mut world = placed(World::new()).await;
    let does = Does::EndsFirst("cancelled", Box::new(Does::Runs));
    world.cloud.far.does([does]);
    let aways = world.aways.clone();
    let heard = Arc::new(Heard::default());
    let told = heard.clone();
    let (_stop, stopped) = watch::channel(false);
    let running = tokio::spawn(async move { aways.turn(&turn("one"), &*told, stopped).await });
    while heard.text().is_empty() {
        tokio::time::sleep(Duration::from_millis(1)).await;
    }
    running.abort();
    let _ = running.await;
    world.again(|_| {});
    world.aways.look().await;
    assert_eq!(world.record().away.work(), Work::Home);
    world.turn("two").await.0.unwrap();
}

async fn stopped_once(
    world: &World,
    heard_it: impl Fn(&str) -> bool,
) -> Result<nessa_agent_domain::agent_execution::executions::ExecutionOutcome, AwayError> {
    let heard = Heard::default();
    let (stop, stopped) = watch::channel(false);
    let asked = turn("one");
    let running = async {
        tokio::join!(world.aways.turn(&asked, &heard, stopped), async {
            while !heard_it(&heard.text()) {
                tokio::time::sleep(Duration::from_millis(1)).await;
            }
            stop.send_replace(true);
        })
        .0
    };
    tokio::time::timeout(Duration::from_secs(10), running)
        .await
        .expect("the turn ends")
}

#[tokio::test]
async fn spec_away_011_a_review_is_declined_and_said() {
    let world = World::new();
    world
        .aways
        .admit(world.ask(THREAD, Place::New))
        .await
        .unwrap();
    world.cloud.far.does([Does::Asks]);
    let (ended, heard) = world.turn("one").await;
    assert_eq!(ended, Ok("Completed".into()));
    let answers = world.cloud.far.asked("reviews.answer");
    assert_eq!(answers.len(), 1);
    assert_eq!(answers[0]["optionId"], "no");
    assert!(heard.text().contains("Delete it"), "{}", heard.text());
}

#[tokio::test]
async fn spec_away_012_files_that_stay_are_told_and_come_later() {
    let world = World::new();
    world
        .aways
        .admit(world.ask(THREAD, Place::New))
        .await
        .unwrap();
    world.cloud.far.does([Does::Runs]);
    *world.cloud.far.writes.lock().unwrap() = vec![("made.txt".into(), "there")];
    let heard = Heard::default();
    let (stop, stopped) = watch::channel(false);
    let asked = turn("one");
    let (ended, ()) = tokio::join!(world.aways.turn(&asked, &heard, stopped), async {
        while heard.text().is_empty() {
            tokio::time::sleep(Duration::from_millis(1)).await;
        }
        *world.cloud.far.folders_lost.lock().unwrap() = true;
        stop.send_replace(true);
    });
    ended.unwrap();
    assert!(heard.text().contains("still on the other machine"));
    assert!(!world.home().join("made.txt").exists());
    world.aways.look().await;
    assert_ne!(world.record().away.work(), Work::Home);

    *world.cloud.far.folders_lost.lock().unwrap() = false;
    world.aways.look().await;
    assert_eq!(world.record().away.work(), Work::Home);
    assert_eq!(world.record().trouble, None);
    assert_eq!(
        std::fs::read(world.home().join("made.txt")).unwrap(),
        b"there"
    );
}

#[tokio::test]
async fn spec_away_012_a_change_made_here_meanwhile_is_never_written_over() {
    let world = World::new();
    world
        .aways
        .admit(world.ask(THREAD, Place::New))
        .await
        .unwrap();
    world.cloud.far.does([Does::Runs]);
    *world.cloud.far.writes.lock().unwrap() = vec![("made.txt".into(), "there")];
    let heard = Heard::default();
    let (stop, stopped) = watch::channel(false);
    let asked = turn("one");
    let mine = world.home().join("mine.txt");
    let (ended, ()) = tokio::join!(world.aways.turn(&asked, &heard, stopped), async {
        while heard.text().is_empty() {
            tokio::time::sleep(Duration::from_millis(1)).await;
        }
        std::fs::write(&mine, "mine").unwrap();
        stop.send_replace(true);
    });
    ended.unwrap();
    assert!(heard.text().contains("mine.txt"), "{}", heard.text());
    assert!(world.aways.files_home(THREAD).await.is_err());
    assert_eq!(std::fs::read(&mine).unwrap(), b"mine");

    std::fs::rename(&mine, world.project.join("mine.txt")).unwrap();
    world.aways.files_home(THREAD).await.unwrap();
    assert_eq!(world.record().away.work(), Work::Home);
    assert_eq!(
        std::fs::read(world.home().join("made.txt")).unwrap(),
        b"there"
    );
}

#[tokio::test]
async fn spec_away_013_a_restart_brings_the_files_home() {
    let mut world = World::new();
    world
        .aways
        .admit(world.ask(THREAD, Place::New))
        .await
        .unwrap();
    world.cloud.far.does([Does::Runs]);
    *world.cloud.far.writes.lock().unwrap() = vec![("made.txt".into(), "there")];
    let aways = world.aways.clone();
    let heard = Arc::new(Heard::default());
    let told = heard.clone();
    let (_stop, stopped) = watch::channel(false);
    let running = tokio::spawn(async move { aways.turn(&turn("one"), &*told, stopped).await });
    while heard.text().is_empty() {
        tokio::time::sleep(Duration::from_millis(1)).await;
    }
    running.abort();
    assert!(running.await.is_err());
    assert_eq!(world.record().away.work(), Work::There);
    assert_eq!(world.record().running.as_deref(), Some("one"));

    world.again(|settings| settings.idle = Duration::ZERO);
    world.aways.look().await;
    assert_eq!(world.cloud.far.asked("turns.stop").len(), 1);
    assert_eq!(
        std::fs::read(world.home().join("made.txt")).unwrap(),
        b"there"
    );
    assert_eq!(world.record().running, None);
    assert_eq!(world.cloud.log(), ["make", "stop"]);
}

#[tokio::test]
async fn spec_away_005_an_idle_machine_is_stopped_once_and_the_next_turn_wakes_it() {
    let mut world = World::new();
    world
        .aways
        .admit(world.ask(THREAD, Place::New))
        .await
        .unwrap();
    world.turn("one").await.0.unwrap();
    world.aways.look().await;
    assert_eq!(world.cloud.log(), ["make"]);
    world.again(|settings| settings.idle = Duration::ZERO);
    world.aways.look().await;
    world.aways.look().await;
    assert_eq!(world.cloud.log(), ["make", "stop"]);
    world.turn("two").await.0.unwrap();
    assert_eq!(world.cloud.log(), ["make", "stop"]);
    assert_eq!(world.cloud.far.asked("sessions.create").len(), 1);
}

#[tokio::test]
async fn spec_away_003_a_closed_thread_leaves_no_machine_and_a_new_message_takes_a_new_one() {
    let world = World::new();
    world
        .aways
        .admit(world.ask(THREAD, Place::New))
        .await
        .unwrap();
    world.turn("one").await.0.unwrap();
    let first = world.record().machine.id;
    *world.threads.0.lock().unwrap() = ThreadStands::Closed;
    world.aways.look().await;
    assert_eq!(world.cloud.log(), ["make", "delete"]);
    assert_eq!(world.record().away.machine(), Machine::NotHeld);
    assert!(world.home().exists());
    world
        .aways
        .admit(world.ask("another-thread", Place::New))
        .await
        .unwrap();
    world.records().remove("another-thread").unwrap();

    *world.threads.0.lock().unwrap() = ThreadStands::Open;
    world.turn("two").await.0.unwrap();
    assert_ne!(world.record().machine.id, first);
    let sent = world.cloud.far.asked("sessions.send");
    let text = sent[1]["text"].as_str().unwrap();
    assert!(
        text.contains("in a new session") && text.ends_with("Do two"),
        "{text}"
    );
}

#[tokio::test]
async fn spec_away_003_a_forgotten_machine_goes() {
    let mut world = World::new();
    world
        .aways
        .admit(world.ask(THREAD, Place::New))
        .await
        .unwrap();
    world.turn("one").await.0.unwrap();
    world.again(|settings| settings.forgotten = Duration::ZERO);
    world.aways.look().await;
    assert_eq!(world.cloud.log(), ["make", "delete"]);
}

#[tokio::test]
async fn spec_away_003_a_machine_a_person_deleted_leaves_the_files_as_they_were_here() {
    let world = World::new();
    world
        .aways
        .admit(world.ask(THREAD, Place::New))
        .await
        .unwrap();
    world.cloud.far.does([Does::Runs]);
    *world.cloud.far.writes.lock().unwrap() = vec![("made.txt".into(), "there")];
    let heard = Heard::default();
    let (stop, stopped) = watch::channel(false);
    let asked = turn("one");
    let (_, ()) = tokio::join!(world.aways.turn(&asked, &heard, stopped), async {
        while heard.text().is_empty() {
            tokio::time::sleep(Duration::from_millis(1)).await;
        }
        *world.cloud.far.folders_lost.lock().unwrap() = true;
        stop.send_replace(true);
    });
    *world.cloud.far.folders_lost.lock().unwrap() = false;
    world.cloud.boxes.lock().unwrap().clear();
    world.aways.look().await;
    assert_eq!(world.record().away.work(), Work::Home);
    assert_eq!(world.record().away.machine(), Machine::NotHeld);
    assert!(!world.home().join("made.txt").exists());
    assert_eq!(
        std::fs::read(world.home().join("app/a.txt")).unwrap(),
        b"one\n"
    );
    let (ended, heard) = world.turn("two").await;
    ended.unwrap();
    assert!(heard.text().contains("The other machine is gone"));
    let (_, heard) = world.turn("three").await;
    assert!(!heard.text().contains("is gone"));
}

#[tokio::test]
async fn spec_away_012_a_turn_whose_machine_goes_before_its_files_are_home_says_so() {
    let world = placed(World::without_moves()).await;
    world.cloud.far.does([Does::Answers("made it")]);
    let heard = Heard::default();
    let (_stop, stopped) = watch::channel(false);
    let asked = turn("one");
    let (ended, ()) = tokio::join!(world.aways.turn(&asked, &heard, stopped), async {
        while heard.text().is_empty() {
            tokio::task::yield_now().await;
        }
        world.cloud.boxes.lock().unwrap().clear();
    });
    ended.unwrap();
    let told = heard.text();
    assert!(told.starts_with("made it"), "{told}");
    assert!(told.contains("The other machine is gone"), "{told}");
    assert!(world.record().notices.is_empty());
}

#[tokio::test]
async fn spec_away_016_a_place_that_no_thread_came_to_is_taken_back_and_refuses_one_that_comes_late(
) {
    let world = placed(World::without_moves()).await;
    let home = world.home();
    *world.threads.0.lock().unwrap() = ThreadStands::NeverMade;
    world.aways.look().await;
    assert!(home.exists());
    let mut record = world.record();
    record.made_at_ms = 0;
    world.records().save(&record).unwrap();
    world.aways.look().await;
    assert!(!home.exists());
    assert_eq!(git(&world.project, &["branch", "--list", "nessa/*"]), "");
    assert_eq!(world.record().site, Site::Gone);
    assert!(!world.record().counts());
    assert_eq!(world.aways.placed(THREAD), Err(AwayError::TakenBack));
    assert_eq!(world.turn("late").await.0, Err(AwayError::TakenBack));

    let world = placed(world).await;
    assert_eq!(world.record().site, Site::Ready);
    assert!(home.exists());
    let mut old = world.record();
    old.made_at_ms = 0;
    world.records().save(&old).unwrap();
    let world = placed(world).await;
    world.aways.look().await;
    assert_eq!(world.record().site, Site::Ready);
}

#[tokio::test]
async fn spec_away_006_a_machine_a_person_made_is_never_stopped_or_deleted() {
    let mut world = World::new();
    world.aways.admit(world.ask(THREAD, their())).await.unwrap();
    world.turn("one").await.0.unwrap();
    *world.threads.0.lock().unwrap() = ThreadStands::Closed;
    world.again(|settings| {
        settings.idle = Duration::ZERO;
        settings.forgotten = Duration::ZERO;
    });
    world.aways.look().await;
    assert_eq!(world.cloud.log(), Vec::<String>::new());
    assert_eq!(world.cloud.boxes.lock().unwrap()[THEIRS], Stands::MayRun);
}

#[tokio::test]
async fn spec_away_014_each_step_is_recorded() {
    let world = World::new();
    world
        .aways
        .admit(world.ask(THREAD, Place::New))
        .await
        .unwrap();
    world.turn("one").await.0.unwrap();
    *world.threads.0.lock().unwrap() = ThreadStands::Closed;
    world.aways.look().await;
    let notes = world.notes.0.lock().unwrap();
    let actions: Vec<_> = notes.iter().map(|note| note.action.as_ref()).collect();
    assert_eq!(
        actions,
        [
            "placed",
            "machine_made",
            "files_leave",
            "files_arrived",
            "files_return",
            "files_home",
            "machine_deleted",
            "machine_let_go",
        ]
    );
    for pair in notes.windows(2) {
        assert_eq!(pair[0].after, pair[1].before);
    }
    assert_eq!(notes[0].initiator, "owner");
    assert_eq!(notes[2].initiator, "owner");
    assert_eq!(notes[6].initiator, "nessa");
}

#[tokio::test]
async fn spec_away_014_a_failed_step_is_recorded() {
    let world = World::new();
    world
        .aways
        .admit(world.ask(THREAD, Place::New))
        .await
        .unwrap();
    *world.cloud.far.folders_lost.lock().unwrap() = true;
    let (ended, heard) = world.turn("one").await;
    assert_eq!(ended, Err(AwayError::Lost("no answer".into())));
    assert_eq!(heard.steps().pop().unwrap().1, ToolStatus::Failed);
    let notes = world.notes.0.lock().unwrap();
    let failed: Vec<_> = notes.iter().filter(|note| note.failure.is_some()).collect();
    assert_eq!(failed.len(), 1);
    assert_eq!(
        (failed[0].action.as_ref(), failed[0].failure.as_deref()),
        ("send_files", Some("lost"))
    );
}

async fn stopped_after(world: &World, then: impl FnOnce()) -> (Result<(), AwayError>, Heard) {
    world.cloud.far.does([Does::Runs]);
    let heard = Heard::default();
    let (stop, stopped) = watch::channel(false);
    let asked = turn("one");
    let (ended, ()) = tokio::join!(world.aways.turn(&asked, &heard, stopped), async {
        while heard.text().is_empty() {
            tokio::time::sleep(Duration::from_millis(1)).await;
        }
        then();
        stop.send_replace(true);
    });
    (ended.map(|_| ()), heard)
}

#[tokio::test]
async fn spec_away_003_an_unreadable_record_hides_no_other_and_counts_as_a_machine() {
    let mut world = World::without_moves();
    world.again(|settings| settings.most = 2);
    world
        .aways
        .admit(world.ask(THREAD, Place::New))
        .await
        .unwrap();
    world.turn("one").await.0.unwrap();
    let records = world.dir.path().join("nessa/records");
    std::fs::write(records.join("bad.json"), "{").unwrap();
    assert!(matches!(
        world.aways.admit(world.ask("another", Place::New)).await,
        Err(AwayError::TooMany(2))
    ));
    *world.threads.0.lock().unwrap() = ThreadStands::Closed;
    world.aways.look().await;
    assert_eq!(world.cloud.log(), ["make", "delete"]);
}

#[tokio::test]
async fn spec_away_005_a_machine_rests_between_tries_that_fail() {
    let world = World::without_moves();
    world
        .aways
        .admit(world.ask(THREAD, Place::New))
        .await
        .unwrap();
    let lose = || *world.cloud.far.folders_lost.lock().unwrap() = true;
    stopped_after(&world, lose).await.0.unwrap();
    world.aways.look().await;
    world.aways.look().await;
    assert_eq!(world.cloud.log(), ["make"]);
    world.aways.look().await;
    assert_eq!(world.cloud.log(), ["make", "stop"]);
    world.aways.look().await;
    assert_eq!(world.cloud.log(), ["make", "stop"]);
    assert_eq!(world.record().failures, 3);

    *world.cloud.far.folders_lost.lock().unwrap() = false;
    let mut due = world.record();
    due.waits_until_ms = 1;
    world.records().save(&due).unwrap();
    world.aways.look().await;
    let home = world.record();
    assert_eq!(
        (home.away.work(), home.failures, home.waits_until_ms),
        (Work::Home, 0, 0)
    );
}

#[tokio::test]
async fn spec_away_005_an_idle_machine_that_was_never_ready_is_deleted() {
    let mut world = World::without_moves();
    world
        .aways
        .admit(world.ask(THREAD, Place::New))
        .await
        .unwrap();
    world.turn("one").await.0.unwrap();
    *world.cloud.unready.lock().unwrap() = true;
    world.again(|settings| settings.idle = Duration::ZERO);
    world.aways.look().await;
    assert_eq!(world.cloud.log(), ["make", "delete"]);
}

#[tokio::test]
async fn spec_away_007_a_place_left_half_made_is_made_again() {
    let world = World::without_moves();
    let place = world
        .aways
        .admit(world.ask(THREAD, Place::New))
        .await
        .unwrap();
    let mut half = world.record();
    half.site = Site::Making;
    world.records().save(&half).unwrap();
    let worktree = world.project.join(".git/worktrees").join(THREAD);
    std::fs::write(worktree.join("locked"), "initializing").unwrap();
    std::fs::remove_dir_all(&half.folder).unwrap();
    let again = world
        .aways
        .admit(world.ask(THREAD, Place::New))
        .await
        .unwrap();
    assert_eq!(again.folder, place.folder);
    assert_eq!(world.record().site, Site::Ready);
    assert!(world.home().join("a.txt").exists() || world.home().join("app/a.txt").exists());
}

#[tokio::test]
async fn spec_away_010_a_changed_mode_or_model_is_passed_on() {
    let world = World::without_moves();
    world
        .aways
        .admit(world.ask(THREAD, Place::New))
        .await
        .unwrap();
    world.turn("one").await.0.unwrap();
    let (_stop, stopped) = watch::channel(false);
    let mut asked = turn("two");
    asked.mode = "ask".into();
    asked.model = "b-model".into();
    let heard = Heard::default();
    world.aways.turn(&asked, &heard, stopped).await.unwrap();
    let far = &world.cloud.far;
    assert_eq!(far.asked("sessions.setApprovalMode")[0]["mode"], "ask");
    assert_eq!(far.asked("sessions.setModel")[0]["model"], "b-model");
    let (_stop, stopped) = watch::channel(false);
    asked.execution = "three".into();
    world.aways.turn(&asked, &heard, stopped).await.unwrap();
    assert_eq!(far.asked("sessions.setApprovalMode").len(), 1);
    assert_eq!(far.asked("sessions.setModel").len(), 1);
}

#[tokio::test]
async fn spec_away_009_a_secret_the_new_folder_would_not_ignore_stays() {
    use std::os::unix::fs::PermissionsExt;
    let world = World::new();
    let write = |path: &str, text: &str| {
        let path = world.project.join(path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    };
    write("mine", ".env\nmine\n");
    let mine = world.project.join("mine");
    git(
        &world.project,
        &["config", "core.excludesFile", mine.to_str().unwrap()],
    );
    write(".env", "only this computer ignores it");
    write("own/.gitignore", "*\n");
    write("own/server.pem", "ignored by a rule that stays");
    write(":(odd)/.env.local", "KEY=0");
    write("app/.env.local", "KEY=1");
    write("kept/.env.local", "KEY=2");
    write(".workspaceignore", "kept\n");
    let private = std::fs::Permissions::from_mode(0o600);
    std::fs::set_permissions(world.project.join("app/.env.local"), private).unwrap();
    world
        .aways
        .admit(world.ask(THREAD, Place::New))
        .await
        .unwrap();
    let home = world.home();
    let copied = std::fs::metadata(home.join("app/.env.local")).unwrap();
    assert_eq!(copied.permissions().mode() & 0o777, 0o600);
    assert!(home.join(":(odd)/.env.local").exists());
    for stays in [".env", "own", "kept"] {
        assert!(!home.join(stays).exists(), "{stays}");
    }
    git(&home, &["add", "-A"]);
    let added = git(&home, &["diff", "--cached", "--name-only"]);
    assert_eq!(added, ".workspaceignore");
}

#[tokio::test]
async fn spec_away_012_a_secret_made_there_comes_home_but_not_into_the_project() {
    let world = World::new();
    std::fs::write(world.project.join("app/.env.local"), "KEY=1").unwrap();
    world
        .aways
        .admit(world.ask(THREAD, Place::New))
        .await
        .unwrap();
    *world.cloud.far.writes.lock().unwrap() = vec![
        (".env".into(), "KEY=there"),
        ("app/.env.local".into(), "KEY=2"),
    ];
    let (ended, heard) = world.turn("one").await;
    ended.unwrap();
    let told = heard.text();
    assert!(!told.contains("Stayed on the other machine"), "{told}");
    let read = |at: &Path, name: &str| std::fs::read_to_string(at.join(name)).unwrap();
    assert_eq!(read(&world.home(), ".env"), "KEY=there");
    assert_eq!(read(&world.home(), "app/.env.local"), "KEY=2");
    assert_eq!(read(&world.project, "app/.env.local"), "KEY=1");
    assert!(!world.project.join(".env").exists());
}

#[tokio::test]
async fn spec_away_012_an_ended_turn_keeps_its_end_when_the_cloud_is_silent() {
    let world = World::without_moves();
    world
        .aways
        .admit(world.ask(THREAD, Place::New))
        .await
        .unwrap();
    let silent = || *world.cloud.unseen.lock().unwrap() = true;
    let (ended, heard) = stopped_after(&world, silent).await;
    ended.unwrap();
    assert!(heard.text().contains("still on the other machine"));
}

async fn placed(world: World) -> World {
    world
        .aways
        .admit(world.ask(THREAD, Place::New))
        .await
        .unwrap();
    world
}

async fn asks(world: &World, asked: &Turn) -> Result<(), AwayError> {
    let (_stop, stopped) = watch::channel(false);
    let ended = world.aways.turn(asked, &Heard::default(), stopped).await;
    ended.map(|_| ())
}

#[tokio::test]
async fn spec_away_010_wider_access_there_never_outlives_a_refused_change() {
    let world = placed(World::without_moves()).await;
    let mut asked = turn("one");
    asked.mode = "auto".into();
    asks(&world, &asked).await.unwrap();
    let far = &world.cloud.far;
    let no = AwayError::Refused("model_unavailable".into());
    far.refuses
        .lock()
        .unwrap()
        .insert("sessions.setModel", no.clone());
    (asked.execution, asked.mode, asked.model) = ("two".into(), "full".into(), "b-model".into());
    assert_eq!(asks(&world, &asked).await, Err(no.clone()));
    far.refuses
        .lock()
        .unwrap()
        .insert("sessions.setApprovalMode", no.clone());
    (asked.execution, asked.mode, asked.model) = ("three".into(), "auto".into(), "a-model".into());
    assert_eq!(asks(&world, &asked).await, Err(no));
    asked.execution = "four".into();
    asks(&world, &asked).await.unwrap();
    let modes = far.asked("sessions.setApprovalMode");
    assert_eq!(modes.last().unwrap()["mode"], "auto");
    let sent = far.asked("sessions.send");
    assert_eq!(sent.len(), 2);
}

#[tokio::test]
async fn spec_threadbranch_003_a_thread_on_another_computer() {
    let world = placed(World::without_moves()).await;
    let far = &world.cloud.far;
    asks(&world, &turn("one")).await.unwrap();
    let made = far.asked("projects.create");
    let asked = json!({
        "requestId": made[0]["requestId"], "projectId": "far-channel", "on": false,
    });
    assert_eq!(far.asked("projects.setOwnBranches"), [asked]);
    let calls = far.calls.lock().unwrap();
    let at = |wanted| calls.iter().position(|(method, _)| method == wanted);
    assert!(at("projects.setOwnBranches") < at("sessions.create"));
}

#[tokio::test]
async fn spec_away_010_a_session_that_was_refused_or_is_gone_is_made_anew() {
    let world = placed(World::without_moves()).await;
    let far = &world.cloud.far;
    let no = AwayError::Refused("model_unavailable".into());
    far.refuses
        .lock()
        .unwrap()
        .insert("sessions.create", no.clone());
    let mut asked = turn("one");
    assert_eq!(asks(&world, &asked).await, Err(no));
    asked.model = "b-model".into();
    asks(&world, &asked).await.unwrap();
    let made = far.asked("projects.create");
    assert_ne!(made[0]["requestId"], made[1]["requestId"]);

    far.refuses
        .lock()
        .unwrap()
        .insert("sessions.send", AwayError::NoSession);
    asked.execution = "two".into();
    assert_eq!(asks(&world, &asked).await, Err(AwayError::NoSession));
    asked.execution = "three".into();
    asks(&world, &asked).await.unwrap();
    assert_eq!(far.asked("sessions.create").len(), 2);
}

#[tokio::test]
async fn spec_away_012_a_file_left_in_the_folder_there_later_stops_no_turn() {
    let world = placed(World::new()).await;
    world.turn("one").await.0.unwrap();
    let first = world.there();
    std::fs::write(first.join("late.txt"), "late").unwrap();
    world.turn("two").await.0.unwrap();
    assert_ne!(world.there(), first);
    assert_eq!(std::fs::read(first.join("late.txt")).unwrap(), b"late");
    assert_eq!(world.record().away.work(), Work::Home);
    let sent = world.cloud.far.asked("sessions.send");
    assert!(sent[1]["text"].as_str().unwrap().contains("new session"));
    let notes = world.notes.0.lock().unwrap();
    assert!(notes
        .iter()
        .any(|note| note.action == "files_go_elsewhere" && note.cause.contains("late.txt")));
}

#[tokio::test]
async fn spec_away_012_files_that_cannot_travel_are_worked_on_where_they_are() {
    let world = placed(World::new()).await;
    let there = world.there();
    let nest = || {
        let nested = there.join("nested");
        std::fs::create_dir(&nested).unwrap();
        git(&nested, &["init", "-q"]);
        git(&nested, &["commit", "-q", "--allow-empty", "-m", "One"]);
        git(&nested, &["worktree", "add", "-q", "tree"]);
    };
    stopped_after(&world, nest).await.0.unwrap();
    assert_eq!(world.record().away.work(), Work::There);
    assert_eq!(world.aways.files_home(THREAD).await, Ok(false));
    let (_, heard) = world.turn("two").await;
    assert_eq!(world.cloud.far.asked("sessions.send").len(), 2);
    assert!(heard.text().contains("still on the other machine"));
    std::fs::remove_dir_all(there.join("nested")).unwrap();
    assert_eq!(world.aways.files_home(THREAD).await, Ok(true));
}

#[tokio::test]
async fn spec_away_012_a_file_of_this_machine_outlives_its_folder() {
    let world = placed(World::new()).await;
    let mine = world.home().join("app/ignored");
    std::fs::write(&mine, "mine").unwrap();
    let there = world.there();
    let renames = || {
        std::fs::rename(there.join("app"), there.join("web")).unwrap();
        std::os::unix::fs::symlink("web", there.join("app")).unwrap();
    };
    let (ended, _) = stopped_after(&world, renames).await;
    ended.unwrap();
    assert!(!mine.exists());
    assert!(world.home().join("app/a.txt").exists());
    let (_, heard) = world.turn("two").await;
    let told = heard.text();
    assert!(told.contains("but kept in"), "{told}");
    let kept = world.home().with_file_name(format!("{THREAD}-kept"));
    let trip = std::fs::read_dir(kept).unwrap().next().unwrap().unwrap();
    assert_eq!(
        std::fs::read(trip.path().join("app/ignored")).unwrap(),
        b"mine"
    );
}

#[tokio::test]
async fn spec_away_007_a_branch_of_that_name_is_left_alone() {
    let world = World::without_moves();
    git(&world.project, &["branch", "nessa/11111111"]);
    let refused = world.aways.admit(world.ask(THREAD, Place::New)).await;
    assert!(matches!(refused, Err(AwayError::Git(_))), "{refused:?}");
    assert_ne!(git(&world.project, &["branch", "--list", "nessa/*"]), "");
    assert_eq!(world.records().read(THREAD).unwrap(), None);
}

#[tokio::test]
async fn spec_away_012_what_a_given_up_move_kept_is_never_deleted() {
    let world = placed(World::new()).await;
    world.turn("one").await.0.unwrap();
    let key = world.record().move_key();
    let moves = world.home().join(".workspace-sdk/move/moves");
    let given_up = moves.join(&key).join("given-up/1");
    std::fs::create_dir_all(&given_up).unwrap();
    std::fs::write(given_up.join("mine.txt"), "mine").unwrap();
    world.turn("two").await.0.unwrap();
    git(&world.home(), &["add", "-A"]);
    git(
        &world.home(),
        &["commit", "-qm", "All of it", "--allow-empty"],
    );

    *world.threads.0.lock().unwrap() = ThreadStands::Deleted;
    let mut record = world.record();
    record.made_at_ms = 0;
    world.records().save(&record).unwrap();
    let home = world.home();
    world.aways.look().await;
    assert!(!home.exists());
    let beside = home.with_file_name(format!("{THREAD}-kept"));
    let kept = beside.join(format!("{key}-given-up/1/mine.txt"));
    assert_eq!(std::fs::read(kept).unwrap(), b"mine");
}

#[tokio::test]
async fn spec_away_016_a_place_whose_thread_was_refused_is_taken_back() {
    let world = placed(World::without_moves()).await;
    let home = world.home();
    world.aways.withdraw(THREAD).await.unwrap();
    assert!(!home.exists());
    assert_eq!(git(&world.project, &["branch", "--list", "nessa/*"]), "");
    assert_eq!(world.records().read(THREAD).unwrap(), None);
    let last = world.notes.0.lock().unwrap().last().unwrap().action.clone();
    assert_eq!(last, "place_gone");

    let world = placed(World::new()).await;
    world.turn("one").await.0.unwrap();
    world.aways.withdraw(THREAD).await.unwrap();
    assert!(world.home().exists());
    assert!(world.records().read(THREAD).unwrap().is_some());
}

#[tokio::test]
async fn spec_away_012_a_folder_there_that_is_in_the_way_is_left_for_a_new_one() {
    let world = placed(World::new()).await;
    world.turn("one").await.0.unwrap();
    let first = world.there();
    std::fs::write(first.join("ignored"), "there").unwrap();
    std::fs::write(world.home().join("ignored"), "here").unwrap();
    git(&world.home(), &["add", "-f", "ignored"]);
    git(&world.home(), &["commit", "-qm", "Second"]);
    world.turn("two").await.0.unwrap();
    assert_ne!(world.there(), first);
    assert_eq!(std::fs::read(first.join("ignored")).unwrap(), b"there");
}

#[tokio::test]
async fn spec_away_016_a_place_that_cannot_be_cleared_leaves_room_for_others() {
    let mut world = World::without_moves();
    world.again(|settings| settings.most = 1);
    let world = placed(world).await;
    let mut record = world.record();
    record.made_at_ms = 0;
    record.project = world.dir.path().join("gone");
    world.records().save(&record).unwrap();
    *world.threads.0.lock().unwrap() = ThreadStands::NeverMade;
    world.aways.look().await;
    assert!(!world.record().counts());
    let other = world.ask("22222222-2222", Place::New);
    world.aways.admit(other).await.unwrap();
}

#[tokio::test]
async fn spec_away_012_every_notice_waits_until_a_turn_says_it() {
    let world = placed(World::without_moves()).await;
    world.turn("one").await.0.unwrap();
    let mut record = world.record();
    record.notices = vec!["The first.".into()];
    world.records().save(&record).unwrap();
    let gone = || world.cloud.boxes.lock().unwrap().clear();
    let (ended, heard) = stopped_after(&world, gone).await;
    ended.unwrap();
    assert!(!heard.text().contains("The first."));
    world.aways.look().await;
    let waiting = world.record().notices;
    assert_eq!(waiting.len(), 2, "{waiting:?}");
    let (_, heard) = world.turn("two").await;
    let told = heard.text();
    assert!(
        told.contains("The first.") && told.contains("The other machine is gone"),
        "{told}"
    );
    assert!(world.record().notices.is_empty());
}

#[tokio::test]
async fn spec_away_012_work_that_came_home_before_its_machine_went_is_not_called_lost() {
    let world = placed(World::new()).await;
    world.turn("one").await.0.unwrap();
    let mut record = world.record();
    let away = record.away;
    record.away = Away::restored(Work::Returning, away.machine(), away.trips()).unwrap();
    world.records().save(&record).unwrap();
    world.cloud.boxes.lock().unwrap().clear();
    world.aways.look().await;
    let record = world.record();
    assert_eq!(record.away.work(), Work::Home);
    assert!(record.notices.is_empty(), "{:?}", record.notices);
}

#[tokio::test]
async fn spec_away_012_what_waits_to_be_said_stays_short_and_is_said_once() {
    let world = placed(World::without_moves()).await;
    let mut record = world.record();
    record.will_say(vec!["Again.".into(), "Again.".into()]);
    record.will_say(vec!["Again.".into()]);
    assert_eq!(record.notices, ["Again."]);
    record.will_say((0..100).map(|n| format!("Number {n}.")).collect());
    assert_eq!(record.notices.len(), 20);
    assert_eq!(record.notices.last().unwrap(), "Number 99.");
    world.records().save(&record).unwrap();
    assert_eq!(world.record().notices, record.notices);
    record.notices = vec!["x".repeat(300 * 1024)];
    assert!(world.records().save(&record).is_err());
    assert_eq!(world.record().notices.len(), 20);
}

#[tokio::test]
async fn spec_away_012_many_files_left_there_are_told_in_short() {
    let world = placed(World::new()).await;
    let there = world.there();
    let pipes = || {
        let made = std::process::Command::new("mkfifo")
            .args((0..1000).map(|n| format!("{n:0>240}")))
            .current_dir(&there)
            .status();
        assert!(made.unwrap().success());
    };
    let (ended, _) = stopped_after(&world, pipes).await;
    ended.unwrap();
    let (_, heard) = world.turn("two").await;
    let told = heard.text();
    assert!(told.contains("more"), "{told}");
    assert!(told.len() < 4000, "{}", told.len());
}

#[tokio::test]
async fn spec_away_003_a_persons_own_machine_they_deleted_holds_no_files() {
    let world = World::without_moves();
    world.aways.admit(world.ask(THREAD, their())).await.unwrap();
    let mut record = world.record();
    let trips = record.away.trips() + 1;
    record.away = Away::restored(Work::There, Machine::Theirs, trips).unwrap();
    world.records().save(&record).unwrap();
    world.cloud.boxes.lock().unwrap().clear();
    world.aways.look().await;
    let record = world.record();
    assert_eq!(record.away.work(), Work::Home);
    assert!(record.notices[0].contains("The other machine is gone"));
    let (ended, heard) = world.turn("two").await;
    assert_eq!(ended, Err(AwayError::MachineGone));
    assert!(heard.text().contains("The other machine is gone"));
    assert!(world.record().notices.is_empty());
}

#[tokio::test]
async fn spec_away_012_commits_on_no_branch_keep_their_folder() {
    let world = placed(World::without_moves()).await;
    let home = world.home();
    git(&home, &["add", "-A"]);
    git(&home, &["checkout", "-q", "--detach"]);
    git(&home, &["commit", "-qm", "On no branch", "--allow-empty"]);
    *world.threads.0.lock().unwrap() = ThreadStands::Deleted;
    let mut record = world.record();
    record.made_at_ms = 0;
    world.records().save(&record).unwrap();
    world.aways.look().await;
    assert!(home.exists());
    let last = world.notes.0.lock().unwrap().last().unwrap().clone();
    assert_eq!(last.action, "forgotten");
    assert!(last.cause.contains(home.to_str().unwrap()));

    git(&home, &["checkout", "-qB", "kept"]);
    world.records().save(&record).unwrap();
    world.aways.look().await;
    assert!(!home.exists());
}
