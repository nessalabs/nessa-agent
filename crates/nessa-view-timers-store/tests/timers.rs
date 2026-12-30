use std::{path::Path, sync::Arc, time::Duration};

use nessa_data::local::rusqlite::{Connection, Row};
use nessa_view_timers::{
    application::{By, ChangeProblem, NewTimer, TimerId, ViewTimers},
    domain::{Control, Length, Standing},
    test_support::HandClock,
};
use nessa_view_timers_store::SqlViewTimers;

const MINUTE: u64 = 60_000;

struct Gateway {
    clock: Arc<HandClock>,
    timers: Arc<ViewTimers>,
    keeping: tokio::task::JoinHandle<()>,
}

impl Drop for Gateway {
    fn drop(&mut self) {
        self.keeping.abort();
    }
}

fn gateway(folder: &Path, now: u64) -> Gateway {
    let home = folder.join("home");
    nessa_local_storage::create_directory(&home).unwrap();
    let store = SqlViewTimers::open(&home.join("view-timers.sqlite3")).unwrap();
    let clock = Arc::new(HandClock::default());
    clock.at(now);
    let timers = ViewTimers::new(Arc::new(store), clock.clone());
    let keeps = timers.clone();
    Gateway {
        clock,
        timers,
        keeping: tokio::spawn(async move { keeps.keep_time().await }),
    }
}

fn tea() -> TimerId {
    TimerId {
        chat: "chat".into(),
        view: "tea".into(),
    }
}

fn by(request: &str) -> By {
    By {
        who: "dana".into(),
        request: request.into(),
    }
}

async fn start(gateway: &Gateway) {
    let new = NewTimer {
        id: tea(),
        label: "Tea".into(),
        length: Length::new(20 * MINUTE).unwrap(),
    };
    gateway.timers.start(new, by("start")).await.unwrap();
}

async fn standing(gateway: &Gateway) -> Standing {
    gateway.timers.of_chat("chat").await.unwrap()[0]
        .timer
        .standing()
}

async fn rings(gateway: &Gateway) -> usize {
    gateway.timers.rings_up().await.len()
}

async fn until_it_rang(gateway: &Gateway) {
    let rang = async {
        while !matches!(standing(gateway).await, Standing::Finished { .. }) {
            tokio::time::sleep(Duration::from_millis(2)).await;
        }
    };
    tokio::time::timeout(Duration::from_secs(10), rang)
        .await
        .expect("the timer rings");
}

#[tokio::test]
async fn spec_chatview_005_a_timer_that_ended_while_the_gateway_was_off_rings_once_it_is_back() {
    let folder = tempfile::tempdir().unwrap();
    let before = gateway(folder.path(), 0);
    start(&before).await;
    drop(before);

    let back = gateway(folder.path(), 25 * MINUTE);
    until_it_rang(&back).await;
    assert_eq!(
        standing(&back).await,
        Standing::Finished {
            due: 20 * MINUTE,
            rang_at: 25 * MINUTE
        }
    );
    assert_eq!(rings(&back).await, 1);
    drop(back);

    let again = gateway(folder.path(), 30 * MINUTE);
    assert_eq!(rings(&again).await, 1, "it is still up after a restart");
    assert!(again.clock.armed().is_empty());
    again.clock.at(80 * MINUTE + 1);
    assert_eq!(rings(&again).await, 0, "an hour later it is not");
}

#[tokio::test]
async fn spec_chatview_005_a_timer_long_over_ends_without_a_ring() {
    let folder = tempfile::tempdir().unwrap();
    start(&gateway(folder.path(), 0)).await;
    let next_day = gateway(folder.path(), 24 * 60 * MINUTE);
    until_it_rang(&next_day).await;
    assert_eq!(rings(&next_day).await, 0);
}

#[tokio::test]
async fn one_timer_that_cant_be_read_stops_no_other() {
    let folder = tempfile::tempdir().unwrap();
    let before = gateway(folder.path(), 0);
    start(&before).await;
    drop(before);
    let file = folder.path().join("home/view-timers.sqlite3");
    nessa_data::local::rusqlite::Connection::open(file)
        .unwrap()
        .execute(
            "INSERT INTO timers SELECT chat, 'broken', label, length_ms * 1000, revision,
                standing, ends_ms, left_ms, at_ms, closed FROM timers",
            [],
        )
        .unwrap();
    let back = gateway(folder.path(), 25 * MINUTE);
    until_it_rang(&back).await;
    assert_eq!(rings(&back).await, 1);
    back.timers.erase_chat("chat", by("delete")).await.unwrap();
    assert!(back.timers.of_chat("chat").await.unwrap().is_empty());
}

#[tokio::test]
async fn spec_chatview_016_a_ring_stays_up_while_its_file_cant_be_read() {
    let folder = tempfile::tempdir().unwrap();
    let gateway = gateway(folder.path(), 0);
    start(&gateway).await;
    gateway.clock.at(20 * MINUTE);
    until_it_rang(&gateway).await;
    assert_eq!(rings(&gateway).await, 1);
    let file = folder.path().join("home/view-timers.sqlite3");
    nessa_data::local::rusqlite::Connection::open(file)
        .unwrap()
        .execute("ALTER TABLE timers RENAME TO lost", [])
        .unwrap();
    assert_eq!(rings(&gateway).await, 1);
    gateway.clock.at(80 * MINUTE + 1);
    assert_eq!(rings(&gateway).await, 0);
}

#[tokio::test]
async fn spec_chatview_006_a_press_sent_again_is_one_change() {
    let folder = tempfile::tempdir().unwrap();
    let gateway = gateway(folder.path(), 0);
    start(&gateway).await;
    gateway.clock.at(5 * MINUTE);
    let press = |control, seen, request: &str| {
        let by = by(request);
        let timers = gateway.timers.clone();
        async move { timers.press(&tea(), control, seen, by).await }
    };
    let paused = press(Control::Pause, 1, "p").await.unwrap();
    assert_eq!(press(Control::Pause, 1, "p").await.unwrap(), paused);
    assert_eq!(paused.timer.revision(), 2);
    assert!(gateway.clock.armed().is_empty());
    assert_eq!(
        press(Control::Cancel, 2, "p").await,
        Err(ChangeProblem::RequestReused)
    );
    assert_eq!(
        press(Control::Pause, 1, "q").await,
        Err(ChangeProblem::Changed { revision: 2 })
    );
    gateway.clock.at(9 * MINUTE);
    press(Control::Resume, 2, "r").await.unwrap();
    assert_eq!(gateway.clock.armed(), [24 * MINUTE]);
}

#[tokio::test]
async fn spec_chatview_006_the_next_message_closes_undo_and_takes_the_ring_down() {
    let folder = tempfile::tempdir().unwrap();
    let gateway = gateway(folder.path(), 0);
    start(&gateway).await;
    let press = |control, seen, request| gateway.timers.press(&TEA, control, seen, by(request));
    static TEA: std::sync::LazyLock<TimerId> = std::sync::LazyLock::new(tea);
    press(Control::Cancel, 1, "c").await.unwrap();
    press(Control::Undo, 2, "u").await.unwrap();
    press(Control::Cancel, 3, "c2").await.unwrap();
    gateway
        .timers
        .chat_went_on("chat", gateway.timers.now(), by("said"))
        .await
        .unwrap();
    assert_eq!(
        press(Control::Undo, 4, "u2").await,
        Err(ChangeProblem::Changed { revision: 5 })
    );
    let second = NewTimer {
        id: TimerId {
            view: "eggs".into(),
            ..tea()
        },
        label: "Eggs".into(),
        length: Length::new(MINUTE).unwrap(),
    };
    gateway.timers.start(second, by("eggs")).await.unwrap();
    gateway.clock.at(MINUTE);
    let rang = async {
        while rings(&gateway).await == 0 {
            tokio::time::sleep(Duration::from_millis(2)).await;
        }
    };
    tokio::time::timeout(Duration::from_secs(10), rang)
        .await
        .expect("the second timer rings");
    gateway
        .timers
        .chat_went_on("chat", gateway.timers.now(), by("said"))
        .await
        .unwrap();
    assert_eq!(rings(&gateway).await, 0);
}

#[tokio::test]
async fn spec_chatview_006_the_record_says_who_put_a_timer_away_and_how() {
    let folder = tempfile::tempdir().unwrap();
    let gateway = gateway(folder.path(), 0);
    start(&gateway).await;
    let id = tea();
    let cancelled = gateway.timers.press(&id, Control::Cancel, 1, by("c"));
    cancelled.await.unwrap();
    gateway
        .timers
        .chat_went_on("chat", 5, by("c"))
        .await
        .unwrap();
    gateway.timers.erase_chat("chat", by("c")).await.unwrap();
    let file = folder.path().join("home/view-timers.sqlite3");
    let connection = Connection::open(file).unwrap();
    let mut read = connection
        .prepare("SELECT cause, who, request, before, after FROM changes ORDER BY number")
        .unwrap();
    let texts = |row: &Row<'_>| (0..5).map(|at| row.get(at)).collect();
    let changes: Vec<Vec<Option<String>>> = read
        .query_map([], texts)
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap();
    let running = "1 running ends_at=1200000";
    let cancelled = "2 cancelled left=1200000 at=0";
    let closed = "3 cancelled left=1200000 at=0 closed";
    let expected = [
        ["started", "dana", "start", "", running],
        ["cancel", "dana", "c", running, cancelled],
        ["chat_went_on", "dana", "c", cancelled, closed],
        ["chat_deleted", "dana", "c", closed, ""],
    ];
    let expected = expected.map(|change| change.map(|text| Some(text).filter(|it| !it.is_empty())));
    let changes: Vec<Vec<_>> = changes
        .iter()
        .map(|change| change.iter().map(Option::as_deref).collect())
        .collect();
    assert_eq!(changes, expected);
}

#[tokio::test]
async fn spec_chatview_004_a_deleted_chat_leaves_no_timer_and_no_alarm() {
    let folder = tempfile::tempdir().unwrap();
    let gateway = gateway(folder.path(), 0);
    start(&gateway).await;
    assert_eq!(gateway.clock.armed(), [20 * MINUTE]);
    gateway
        .timers
        .erase_chat("chat", by("delete"))
        .await
        .unwrap();
    assert!(gateway.clock.armed().is_empty());
    assert!(gateway.timers.of_chat("chat").await.unwrap().is_empty());
}

#[tokio::test]
async fn spec_chatview_015_a_chats_timers_are_read_with_the_last_changed_first() {
    let folder = tempfile::tempdir().unwrap();
    let gateway = gateway(folder.path(), 0);
    for view in ["one", "two", "three"] {
        let id = TimerId {
            chat: "chat".into(),
            view: view.into(),
        };
        let new = NewTimer {
            id,
            label: view.into(),
            length: Length::new(20 * MINUTE).unwrap(),
        };
        gateway.timers.start(new, by(view)).await.unwrap();
    }
    let order = || async {
        let kept = gateway.timers.of_chat("chat").await.unwrap();
        kept.into_iter()
            .map(|kept| kept.id.view)
            .collect::<Vec<_>>()
    };
    assert_eq!(order().await, ["three", "two", "one"]);
    let one = TimerId {
        chat: "chat".into(),
        view: "one".into(),
    };
    let paused = gateway.timers.press(&one, Control::Pause, 1, by("pause"));
    paused.await.unwrap();
    assert_eq!(order().await, ["one", "three", "two"]);
}
