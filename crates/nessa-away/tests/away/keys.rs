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
async fn spec_threadkey_003_a_machine_of_a_person_is_lent_nothing() {
    let world = World::without_moves();
    let place = world.ask(THREAD, Place::Machine(THEIRS.into()));
    world.aways.admit(place).await.unwrap();
    world.turn("one").await.0.unwrap();
    assert!(lent(&world).is_empty());
    let taken = world.keys.taken.lock().unwrap();
    assert_eq!(taken.len(), 1);
    assert!(!taken[0].made_for_it);
    assert_eq!(
        (taken[0].machine.as_str(), taken[0].agent.as_str()),
        (THEIRS, "claude")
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
    for short in ["", "sixteen-letters-", "with a space in the middle of it"] {
        assert_eq!(LentKey::new(short.to_owned().into()), None, "{short}");
    }
}
