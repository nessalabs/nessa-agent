use std::path::PathBuf;
use std::sync::Arc;

use nessa_data::local::rusqlite::Connection;
use nessa_reminders::{
    Ask, By, Cause, ChangeProblem, Owner, PeoplesReminders, Reminder, MAX_REMINDERS,
};
use nessa_reminders_store::{CedarReminderPolicy, SqlReminders};
use tempfile::TempDir;

struct Desk {
    folder: TempDir,
    reminders: Arc<PeoplesReminders>,
}

fn file(folder: &TempDir) -> PathBuf {
    folder.path().join("private/reminders.sqlite3")
}

fn opened(folder: TempDir) -> Desk {
    let store = SqlReminders::open(&file(&folder)).unwrap();
    let policy = CedarReminderPolicy::new().unwrap();
    Desk {
        reminders: PeoplesReminders::new(Arc::new(store), Arc::new(policy)),
        folder,
    }
}

fn desk() -> Desk {
    let folder = tempfile::tempdir().unwrap();
    nessa_local_storage::create_directory(&folder.path().join("private")).unwrap();
    opened(folder)
}

fn owner(person: &str) -> Owner {
    Owner {
        organization: "acme".into(),
        person: person.into(),
    }
}

fn by(request: &str, cause: Cause) -> By {
    By {
        who: "dana".into(),
        request: request.into(),
        cause,
    }
}

const fn set(until_ms: Option<u64>) -> Ask {
    Ask::Set { until_ms }
}

impl Desk {
    async fn ask(&self, request: &str, chat: &str, ask: Ask) -> Result<u64, ChangeProblem> {
        let by = by(request, Cause::Asked);
        self.reminders.change(&owner("dana"), chat, &by, ask).await
    }

    async fn answer(&self, request: &str, came_at: u64) -> u64 {
        let by = by(request, Cause::Answered);
        let ask = Ask::Answered { came_at };
        let done = self.reminders.change(&owner("dana"), "a", &by, ask).await;
        done.unwrap()
    }

    async fn of(&self, person: &str) -> Vec<(String, Reminder)> {
        self.reminders.read(&owner(person)).await.unwrap().reminders
    }
}

fn kept(chat: &str, until_ms: Option<u64>, set_at: u64) -> (String, Reminder) {
    (chat.into(), Reminder { until_ms, set_at })
}

#[tokio::test]
async fn spec_reminders_001_each_person_has_their_own_and_they_outlive_a_restart() {
    let desk = desk();
    desk.ask("1", "a", set(Some(100))).await.unwrap();
    desk.ask("2", "b", set(None)).await.unwrap();
    desk.ask("3", "a", set(Some(200))).await.unwrap();
    let other = by("1", Cause::Asked);
    let alex = owner("alex");
    let others = desk.reminders.change(&alex, "a", &other, set(None));
    assert_eq!(others.await, Ok(1));
    let desk = opened(desk.folder);
    let danas = [kept("b", None, 2), kept("a", Some(200), 3)];
    assert_eq!(desk.of("dana").await, danas);
    assert_eq!(desk.of("alex").await, [kept("a", None, 1)]);
    assert_eq!(desk.of("sam").await, []);
}

#[tokio::test]
async fn spec_reminders_002_one_more_than_the_most_is_refused() {
    let desk = desk();
    for n in 0..MAX_REMINDERS {
        let chat = format!("c{n}");
        desk.ask(&chat, &chat, set(None)).await.unwrap();
    }
    let more = desk.ask("more", "more", set(None)).await;
    assert_eq!(more, Err(ChangeProblem::Full));
    assert_eq!(desk.of("dana").await.len(), MAX_REMINDERS);
    desk.ask("gone", "c0", Ask::Clear).await.unwrap();
    assert!(desk.ask("more", "more", set(None)).await.is_ok());
}

#[tokio::test]
async fn spec_reminders_003_a_message_clears_only_what_was_there() {
    let desk = desk();
    desk.ask("1", "a", set(Some(100))).await.unwrap();
    assert_eq!(desk.answer("m1", 1).await, 2);
    assert_eq!(desk.of("dana").await, []);
    desk.ask("2", "a", set(None)).await.unwrap();
    assert_eq!(desk.answer("m2", 2).await, 3);
    assert_eq!(desk.answer("m1", 3).await, 2);
    assert_eq!(desk.of("dana").await, [kept("a", None, 3)]);
}

#[tokio::test]
async fn spec_reminders_003_a_deleted_chat_has_no_reminder() {
    let desk = desk();
    for person in ["dana", "alex"] {
        let whose = owner(person);
        for chat in ["a", "b"] {
            let by = by(chat, Cause::Asked);
            let done = desk.reminders.change(&whose, chat, &by, set(None));
            done.await.unwrap();
        }
    }
    let deleted = desk.reminders.forget("a", "dana", "d");
    deleted.await.unwrap();
    for person in ["dana", "alex"] {
        assert_eq!(desk.of(person).await, [kept("b", None, 2)]);
    }
}

#[tokio::test]
async fn spec_reminders_003_every_chat_of_one_deletion_loses_its_reminder() {
    let desk = desk();
    for chat in ["a", "b", "c"] {
        desk.ask(chat, chat, set(None)).await.unwrap();
    }
    for chat in ["a", "b"] {
        let deleted = desk.reminders.forget(chat, "dana", "project gone");
        deleted.await.unwrap();
    }
    assert_eq!(desk.of("dana").await, [kept("c", None, 3)]);
}

#[tokio::test]
async fn spec_reminders_003_one_set_after_the_clearing_goes_when_it_is_cleared_again() {
    let desk = desk();
    for request in ["before", "late"] {
        desk.ask(request, "a", set(None)).await.unwrap();
        let deleted = desk.reminders.forget("a", "dana", "d");
        deleted.await.unwrap();
        assert_eq!(desk.of("dana").await, []);
    }
}

#[tokio::test]
async fn spec_reminders_004_a_repeat_is_answered_and_not_made_again() {
    let desk = desk();
    assert_eq!(desk.ask("1", "a", set(Some(100))).await, Ok(1));
    assert_eq!(desk.ask("2", "a", Ask::Clear).await, Ok(2));
    assert_eq!(desk.ask("1", "a", set(Some(100))).await, Ok(1));
    assert_eq!(desk.of("dana").await, []);
    for other in [set(Some(101)), set(None), Ask::Clear] {
        let reused = desk.ask("1", "a", other).await;
        assert_eq!(reused, Err(ChangeProblem::RequestReused));
    }
    let elsewhere = desk.ask("1", "b", set(Some(100))).await;
    assert_eq!(elsewhere, Err(ChangeProblem::RequestReused));
    assert_eq!(desk.ask("3", "a", Ask::Clear).await, Ok(2));
    desk.ask("4", "a", set(None)).await.unwrap();
    assert_eq!(desk.ask("3", "a", Ask::Clear).await, Ok(2));
    assert_eq!(desk.of("dana").await, [kept("a", None, 3)]);
}

#[tokio::test]
async fn spec_reminders_005_the_record_says_who_why_and_what_was_there() {
    let desk = desk();
    desk.ask("1", "a", set(Some(100))).await.unwrap();
    desk.ask("2", "a", set(None)).await.unwrap();
    desk.answer("3", 2).await;
    desk.answer("4", 3).await;
    desk.ask("5", "b", set(None)).await.unwrap();
    let deleted = desk.reminders.forget("b", "alex", "6");
    deleted.await.unwrap();
    let connection = Connection::open(file(&desk.folder)).unwrap();
    let mut rows = connection
        .prepare(
            "SELECT person || ' ' || who || ' ' || cause || ' ' || asked || ' ' || was_kept
             || ' ' || ifnull(was_until_ms, '-') || ' ' || revision
             FROM changes WHERE at_ms > 0 ORDER BY number",
        )
        .unwrap();
    let rows = rows.query_map([], |row| row.get::<_, String>(0)).unwrap();
    let rows: Vec<_> = rows.map(Result::unwrap).collect();
    let expected = [
        "dana dana asked set a 100 0 - 1",
        "dana dana asked set a 1 100 2",
        "dana dana answered answered a 1 - 3",
        "dana dana asked set b 0 - 4",
        "dana alex deleted clear b 1 - 5",
    ];
    assert_eq!(rows, expected);
}

#[tokio::test]
async fn spec_reminders_006_followers_are_told_of_a_change() {
    let desk = desk();
    let mut told = desk.reminders.changes();
    desk.ask("1", "a", set(None)).await.unwrap();
    assert!(told.has_changed().unwrap());
    told.mark_unchanged();
    desk.ask("1", "a", set(None)).await.unwrap();
    desk.answer("2", 0).await;
    assert!(!told.has_changed().unwrap());
    desk.answer("3", 1).await;
    assert!(told.has_changed().unwrap());
}
