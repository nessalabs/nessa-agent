use super::support::*;
use nessa_away::{
    application::{AwayRecords, Place},
    domain::{AwayError, LentKey},
};
use nessa_away_core::Work;
use serde_json::json;
use tokio::sync::watch;

const KEY: &str = "sk-ant-api03-made-up-for-a-test-0123456789";
const OTHER: &str = "sk-ant-api03-another-made-up-one-9876543210";

fn keeps(world: &World, key: &str) {
    *world.keys.saved.lock().unwrap() = Some(Ok(key.into()));
}

fn refuses(world: &World, method: &'static str, error: AwayError) {
    let mut refuses = world.cloud.far.refuses.lock().unwrap();
    refuses.insert(method, error);
}

fn has_none(world: &World) {
    *world.keys.saved.lock().unwrap() = Some(Err("Add a key first.".into()));
}

fn lent(world: &World) -> Vec<String> {
    let asked = world.cloud.far.asked("awayKey.lend");
    let key = |params: &serde_json::Value| params["key"].as_str().unwrap().to_owned();
    asked.iter().map(key).collect()
}

#[tokio::test]
async fn spec_threadkey_001_a_thread_without_a_key_makes_nothing() {
    let world = World::new();
    has_none(&world);
    let refused = world.aways.admit(world.ask(THREAD, Place::New)).await;
    assert_eq!(refused, Err(AwayError::NoSignIn("Add a key first.".into())));
    assert!(world.records().read(THREAD).unwrap().is_none());
    assert!(world.notes.0.lock().unwrap().is_empty());
    assert_eq!(git(&world.project, &["branch", "--list", "nessa/*"]), "");
}

#[tokio::test]
async fn spec_threadkey_001_a_message_after_the_key_was_removed_is_refused_and_its_files_are_home()
{
    let world = World::new();
    keeps(&world, KEY);
    let place = world.ask(THREAD, Place::New);
    world.aways.admit(place).await.unwrap();
    has_none(&world);
    let refused = Err(AwayError::NoSignIn("Add a key first.".into()));
    assert_eq!(world.turn("one").await.0, refused);
    assert!(world.cloud.log().is_empty(), "{:?}", world.cloud.log());

    keeps(&world, KEY);
    world.turn("two").await.0.unwrap();
    has_none(&world);
    let sent = world.cloud.far.asked("conversation.send").len();
    assert_eq!(world.turn("three").await.0, refused);
    assert_eq!(world.cloud.far.asked("conversation.send").len(), sent);
    assert_eq!(world.record().away.work(), Work::Home);
}

#[tokio::test]
async fn spec_threadkey_002_each_message_is_lent_the_key_that_is_saved_now() {
    let world = World::without_moves();
    keeps(&world, KEY);
    let place = world.ask(THREAD, Place::New);
    world.aways.admit(place).await.unwrap();
    world.turn("one").await.0.unwrap();
    world.turn("two").await.0.unwrap();
    keeps(&world, OTHER);
    world.turn("three").await.0.unwrap();
    assert_eq!(lent(&world), [KEY, KEY, OTHER]);
}

#[tokio::test]
async fn spec_threadkey_002_a_changed_key_gets_a_session_of_its_own() {
    let mut world = World::new();
    keeps(&world, KEY);
    let place = world.ask(THREAD, Place::New);
    world.aways.admit(place).await.unwrap();
    let mut sessions = Vec::new();
    for key in [KEY, KEY, OTHER, OTHER] {
        world.again(|_| {});
        keeps(&world, key);
        world
            .turn(&format!("turn-{}", sessions.len()))
            .await
            .0
            .unwrap();
        let sent = world.cloud.far.asked("conversation.send").pop().unwrap();
        let begins_anew = sent["text"].as_str().unwrap().contains("in a new session");
        sessions.push((sent["conversationId"].clone(), begins_anew));
    }
    assert_eq!(sessions[0], sessions[1]);
    assert_ne!(sessions[1].0, sessions[2].0);
    assert_eq!(sessions[2].0, sessions[3].0);
    let anew: Vec<bool> = sessions.iter().map(|session| session.1).collect();
    assert_eq!(anew, [false, false, true, false]);
}

async fn cut_off(world: &mut World, execution: &'static str) {
    world.cloud.far.does([Does::Runs]);
    let aways = world.aways.clone();
    let heard = std::sync::Arc::new(Heard::default());
    let told = heard.clone();
    let (_stop, stopped) = watch::channel(false);
    let running = tokio::spawn(async move { aways.turn(&turn(execution), &*told, stopped).await });
    while heard.text().is_empty() {
        tokio::time::sleep(std::time::Duration::from_millis(1)).await;
    }
    running.abort();
    assert!(running.await.is_err());
    world.again(|_| {});
}

#[tokio::test]
async fn spec_threadkey_002_a_message_that_still_runs_on_the_key_before_is_stopped_first() {
    let mut world = World::new();
    keeps(&world, KEY);
    let place = world.ask(THREAD, Place::New);
    world.aways.admit(place).await.unwrap();
    cut_off(&mut world, "one").await;
    assert_eq!(world.record().away.work(), Work::There);
    assert_eq!(world.record().running.as_deref(), Some("one"));

    keeps(&world, OTHER);
    let refused = AwayError::Refused("busy".into());
    refuses(&world, "conversation.send", refused.clone());
    assert_eq!(world.turn("two").await.0, Err(refused));
    let calls = world.cloud.far.calls.lock().unwrap().clone();
    let methods = |wanted: &str| {
        let found = calls.iter().enumerate();
        let found = found.filter(|(_, (method, _))| method == wanted);
        found.map(|(at, _)| at).collect::<Vec<_>>()
    };
    let stopped = methods("conversation.stop")[0];
    let created = methods("conversation.create");
    assert_eq!(created.len(), 2);
    assert!(stopped < created[1], "{stopped} {created:?}");
    assert_eq!(calls[stopped].1["executionId"], "one");
    let first = &calls[created[0]].1["conversationId"];
    assert_eq!(&calls[stopped].1["conversationId"], first);

    world.turn("three").await.0.unwrap();
    world.turn("four").await.0.unwrap();
    let sent = world.cloud.far.asked("conversation.send");
    let anew = |sent: &serde_json::Value| {
        let text = sent["text"].as_str().unwrap();
        text.contains("in a new session")
    };
    let anew: Vec<bool> = sent.iter().map(anew).collect();
    assert_eq!(anew, [false, true, false]);
}

#[tokio::test]
async fn spec_threadkey_002_no_message_is_sent_beside_an_earlier_one() {
    let mut world = World::new();
    keeps(&world, KEY);
    let place = world.ask(THREAD, Place::New);
    world.aways.admit(place).await.unwrap();
    cut_off(&mut world, "one").await;

    *world.cloud.far.loses.lock().unwrap() = vec!["conversation.read", "conversation.stop"];
    world.turn("two").await.0.unwrap();
    let stopped = world.cloud.far.asked("conversation.stop");
    let stopped: Vec<_> = stopped.iter().map(|stop| &stop["executionId"]).collect();
    assert_eq!(stopped, ["one"]);
    let sent = world.cloud.far.asked("conversation.send");
    assert_eq!(sent[0]["conversationId"], sent[1]["conversationId"]);
    assert!(!sent[1]["text"]
        .as_str()
        .unwrap()
        .contains("in a new session"));
    assert_eq!(world.record().running, None);
}

#[tokio::test]
async fn spec_threadkey_002_a_message_stopped_before_it_was_sent_is_never_sent() {
    let mut world = World::new();
    keeps(&world, KEY);
    let place = world.ask(THREAD, Place::New);
    world.aways.admit(place).await.unwrap();
    cut_off(&mut world, "one").await;

    *world.cloud.far.never_stops.lock().unwrap() = true;
    let heard = Heard::default();
    let (stop, stopped) = watch::channel(false);
    let (message, far) = (turn("two"), world.cloud.far.clone());
    let running = world.aways.turn(&message, &heard, stopped);
    let person = async {
        while far.asked("conversation.stop").is_empty() {
            tokio::time::sleep(std::time::Duration::from_millis(1)).await;
        }
        stop.send(true).unwrap();
        *far.never_stops.lock().unwrap() = false;
    };
    let (ended, ()) = tokio::join!(running, person);
    assert_eq!(format!("{:?}", ended.unwrap()), "Cancelled");
    assert_eq!(world.cloud.far.asked("conversation.send").len(), 1);
    assert_eq!(world.record().away.work(), Work::Home);
    assert_eq!(world.record().running, None);
}

#[tokio::test]
async fn spec_threadkey_002_a_session_that_goes_while_it_is_stopped_is_settled() {
    let mut world = World::new();
    keeps(&world, KEY);
    let place = world.ask(THREAD, Place::New);
    world.aways.admit(place).await.unwrap();
    cut_off(&mut world, "one").await;

    refuses(&world, "conversation.stop", AwayError::NoSession);
    world.turn("two").await.0.unwrap();
    let sent = world.cloud.far.asked("conversation.send");
    assert_ne!(sent[0]["conversationId"], sent[1]["conversationId"]);
}

#[tokio::test]
async fn spec_threadkey_005_a_loan_is_recorded_as_it_ended_with_the_machine_it_reached() {
    let world = World::new();
    keeps(&world, KEY);
    let place = world.ask(THREAD, Place::New);
    world.aways.admit(place).await.unwrap();
    let loans = || std::mem::take(&mut *world.keys.ended.lock().unwrap());
    world.turn("one").await.0.unwrap();
    let first = world.record().machine.id;
    assert_eq!(loans(), [(Some(first.clone()), Ok(()))]);

    world.cloud.boxes.lock().unwrap().remove(&first);
    world.turn("two").await.0.unwrap();
    let second = world.record().machine.id;
    assert_ne!(first, second);
    assert_eq!(loans(), [(Some(second.clone()), Ok(()))]);

    let refused = AwayError::Refused("not_supported".into());
    refuses(&world, "awayKey.lend", refused.clone());
    let sent = world.cloud.far.asked("conversation.send").len();
    assert_eq!(world.turn("three").await.0, Err(refused));
    assert_eq!(loans(), [(Some(second), Err("refused"))]);

    *world.keys.unrecorded.lock().unwrap() = true;
    assert!(world.turn("four").await.0.is_err());
    assert_eq!(world.cloud.far.asked("conversation.send").len(), sent);
}

#[tokio::test]
async fn spec_threadkey_003_a_machine_of_a_person_is_lent_nothing() {
    let world = World::without_moves();
    keeps(&world, KEY);
    let place = world.ask(THREAD, Place::Machine(THEIRS.into()));
    world.aways.admit(place).await.unwrap();
    world.turn("one").await.0.unwrap();
    assert!(lent(&world).is_empty());
    let taken = world.keys.taken.lock().unwrap();
    assert_eq!(taken.len(), 1);
    assert!(!taken[0].made_for_it);
    assert_eq!(
        (taken[0].machine.as_deref(), taken[0].agent.as_str()),
        (Some(THEIRS), "claude")
    );
}

#[tokio::test]
async fn spec_threadkey_004_a_key_that_is_said_there_is_hidden() {
    let world = World::new();
    keeps(&world, KEY);
    let place = world.ask(THREAD, Place::New);
    world.aways.admit(place).await.unwrap();
    world.cloud.far.does([Does::Echoes]);
    let mut asked = turn("one");
    asked.text = format!("Say {KEY} twice: {KEY}.");
    let heard = Heard::default();
    let (_stop, stopped) = watch::channel(false);
    world.aways.turn(&asked, &heard, stopped).await.unwrap();
    let told = heard.text();
    let stars = "*".repeat(KEY.len());
    assert!(
        told.contains(&format!("Say {stars} twice: {stars}.")),
        "{told}"
    );
    assert!(!format!("{:?}", heard.0.lock().unwrap()).contains(KEY));

    let mut folders = vec![world.dir.path().to_owned()];
    while let Some(folder) = folders.pop() {
        for entry in std::fs::read_dir(folder).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() && !path.is_symlink() {
                folders.push(path);
            } else if let Ok(bytes) = std::fs::read(&path) {
                let holds = bytes.windows(KEY.len()).any(|part| part == KEY.as_bytes());
                assert!(!holds, "{}", path.display());
            }
        }
    }
    let key = LentKey::new(KEY.to_owned().into()).unwrap();
    assert!(!format!("{key:?}").contains("made-up"));

    let said = AwayError::Refused(format!("no such file: {KEY}"));
    refuses(&world, "conversation.send", said);
    let hidden = AwayError::Refused(format!("no such file: {stars}"));
    assert_eq!(world.turn("two").await.0, Err(hidden));
}

#[test]
fn spec_threadkey_004_a_key_that_arrives_in_pieces_is_hidden() {
    let key = LentKey::new(KEY.to_owned().into()).unwrap();
    let whole = format!("Aé {KEY} and {KEY}é");
    for cut in (0..=whole.len()).filter(|cut| whole.is_char_boundary(*cut)) {
        let mut pieces = json!({ "first": whole[..cut], "then": [whole[cut..]] });
        key.hide_in(&mut pieces);
        let first = pieces["first"].as_str().unwrap();
        let then = pieces["then"][0].as_str().unwrap();
        assert_eq!((first.len(), then.len()), (cut, whole.len() - cut));
        for shown in [first, then] {
            let told = (0..KEY.len() - 16).any(|at| shown.contains(&KEY[at..at + 16]));
            assert!(!told, "{cut}: {shown}");
        }
    }
    for size in 16..KEY.len() {
        for piece in [&KEY[..size], &KEY[KEY.len() - size..]] {
            let around = |middle: &str| format!("before {middle}\n[Output truncated]");
            let mut cut_inside = around(piece).into_bytes();
            key.hide(&mut cut_inside);
            assert_eq!(cut_inside, around(&"*".repeat(size)).into_bytes());
        }
    }
    for short in ["", "sixteen-letters-", "with a space in the middle of it"] {
        assert_eq!(LentKey::new(short.to_owned().into()), None, "{short}");
    }
}
