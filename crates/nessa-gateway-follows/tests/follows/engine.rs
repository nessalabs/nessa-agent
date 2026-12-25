use crate::support::LogSource;
use crate::support::{quiet, FakeAccess, FakeList, FakeLog, FakeWriter, Said};
use nessa_gateway_follows::contract_tests::SourceHarness as _;
use nessa_gateway_follows::{
    Ended, Follows, GatewayName, Limits, NotOpened, NotRead, Opening, Refusal, Written,
};
use nessa_product_values::SharedRefusal;
use nessa_timer::clock;
use serde_json::{json, Value};
use std::{sync::Arc, time::Duration};
use tokio::sync::watch;

const MINUTE: Duration = Duration::from_secs(60);

fn name() -> Arc<GatewayName> {
    Arc::new(GatewayName::new("g1").unwrap())
}

fn limits() -> Limits {
    Limits {
        follows: 64,
        reads_at_once: 4,
        read: Duration::from_secs(10),
        write: Duration::from_secs(5),
        ask_again: Duration::from_secs(60),
    }
}

fn follows(writer: &FakeWriter) -> Follows<FakeWriter> {
    Follows::new(writer.clone(), name(), limits())
}

fn opening(id: &str, log: &FakeLog, after: Option<&str>) -> Opening<LogSource, FakeAccess> {
    Opening {
        follow_id: id.into(),
        after: after.map(Into::into),
        source: log.source(),
        access: FakeAccess::new(),
    }
}

fn changes(told: &[Value]) -> Vec<Value> {
    told.iter()
        .filter_map(|told| told.get("change").cloned())
        .collect()
}

fn refused(code: SharedRefusal) -> Ended {
    Ended::Refused(Refusal::from(code))
}

#[tokio::test(start_paused = true)]
async fn spec_follow_014_a_start_then_each_change() {
    let (log, writer) = (FakeLog::new(3), FakeWriter::new());
    let mut follows = follows(&writer);
    follows.open(opening("a", &log, None)).unwrap();
    quiet().await;
    log.add();
    quiet().await;
    assert_eq!(
        writer.told(),
        [
            json!({"followId": "a", "place": "g1.s0/0/1", "whole": true, "more": true, "change": 1}),
            json!({"followId": "a", "place": "g1.s0/0/2", "more": true, "change": 2}),
            json!({"followId": "a", "place": "g1.s0/0/3", "change": 3}),
            json!({"followId": "a", "place": "g1.s0/0/4", "change": 4}),
        ]
    );
}

#[tokio::test(start_paused = true)]
async fn spec_follow_014_a_first_answer_without_changes() {
    let (log, writer) = (FakeLog::new(3), FakeWriter::new());
    let mut follows = follows(&writer);
    follows.open(opening("a", &log, Some("g1.s0/0/3"))).unwrap();
    quiet().await;
    assert_eq!(
        writer.told(),
        [json!({"followId": "a", "place": "g1.s0/0/3"})]
    );
    log.wake();
    quiet().await;
    assert_eq!(
        writer.told().len(),
        1,
        "a wake without a change tells nothing"
    );
}

#[tokio::test(start_paused = true)]
async fn spec_follow_015_a_place_of_the_gateway_before_a_restore() {
    let (log, writer) = (FakeLog::new(1), FakeWriter::new());
    let mut follows = follows(&writer);
    follows.open(opening("a", &log, Some("g0.s0/0/1"))).unwrap();
    quiet().await;
    assert_eq!(writer.told()[0]["whole"], true);
}

#[tokio::test(start_paused = true)]
async fn spec_follow_014_a_place_moves_without_a_change_to_tell() {
    let (log, writer) = (FakeLog::new(1), FakeWriter::new());
    log.shelf().untold = vec![2, 3];
    let mut follows = follows(&writer);
    follows.open(opening("a", &log, None)).unwrap();
    quiet().await;
    log.add();
    quiet().await;
    log.add();
    quiet().await;
    assert_eq!(writer.told().len(), 1, "no frame for each of them");
    clock::sleep(MINUTE).await;
    quiet().await;
    assert_eq!(
        writer.told()[1..],
        [json!({"followId": "a", "place": "g1.s0/0/3"})]
    );
    clock::sleep(MINUTE * 3).await;
    log.add();
    quiet().await;
    assert_eq!(
        writer.told()[2..],
        [json!({"followId": "a", "place": "g1.s0/0/4", "change": 4})]
    );
}

#[tokio::test(start_paused = true)]
async fn spec_follow_014_a_busy_place_is_told_within_a_minute() {
    for wakes in [true, false] {
        let (log, writer) = (FakeLog::new(1), FakeWriter::new());
        log.shelf().untold = (2..100).collect();
        log.shelf().look_again = (!wakes).then_some(Duration::from_secs(20));
        let mut follows = follows(&writer);
        follows.open(opening("a", &log, None)).unwrap();
        for _ in 0..6 {
            quiet().await;
            if wakes {
                log.add();
            } else {
                let mut shelf = log.shelf();
                let next = shelf.changes.len() as u32 + 1;
                shelf.changes.push(next);
            }
            clock::sleep(Duration::from_secs(20)).await;
        }
        quiet().await;
        let told = writer.told().len();
        assert!((2..=3).contains(&told), "{told} frames in two minutes");
    }
}

#[tokio::test(start_paused = true)]
async fn spec_follow_014_a_burst_with_nothing_to_tell() {
    let (log, writer) = (FakeLog::new(1), FakeWriter::new());
    log.shelf().untold = (2..200).collect();
    let mut follows = follows(&writer);
    follows.open(opening("a", &log, None)).unwrap();
    for _ in 0..10 {
        quiet().await;
        for _ in 0..5 {
            log.add();
        }
        clock::sleep(Duration::from_secs(1)).await;
    }
    assert_eq!(writer.told().len(), 1, "no frame for each burst");
}

#[tokio::test(start_paused = true)]
async fn spec_follow_014_a_burst_that_ends_with_nothing_to_tell() {
    let (log, writer) = (FakeLog::new(1), FakeWriter::new());
    log.shelf().untold = vec![4, 5, 6];
    let mut follows = follows(&writer);
    follows.open(opening("a", &log, None)).unwrap();
    quiet().await;
    for _ in 0..5 {
        log.add();
    }
    quiet().await;
    assert_eq!(
        writer.told()[1..],
        [
            json!({"followId": "a", "place": "g1.s0/0/2", "more": true, "change": 2}),
            json!({"followId": "a", "place": "g1.s0/0/3", "more": true, "change": 3}),
            json!({"followId": "a", "place": "g1.s0/0/6"}),
        ],
        "the caller learns that it has everything"
    );
    clock::sleep(Duration::from_secs(5)).await;
    log.shelf().untold.push(7);
    log.add();
    clock::sleep(MINUTE / 2).await;
    log.add();
    clock::sleep(MINUTE * 3).await;
    assert_eq!(changes(&writer.told()[4..]), [json!(8)]);
    assert_eq!(writer.told().len(), 5, "a told place is not told again");
}

#[tokio::test(start_paused = true)]
async fn spec_follow_014_a_long_way_with_nothing_to_tell() {
    let (log, writer) = (FakeLog::gated(100, 0), FakeWriter::new());
    log.shelf().untold = (2..=99).collect();
    let mut follows = follows(&writer);
    follows.open(opening("a", &log, None)).unwrap();
    for _ in 0..50 {
        clock::sleep(Duration::from_secs(5)).await;
        log.0.reads.add_permits(1);
        quiet().await;
    }
    let told = writer.told();
    assert_eq!(changes(&told), [json!(1), json!(100)]);
    let bare = &told[1..told.len() - 1];
    assert_eq!(bare.len(), 3, "one each minute");
    assert!(bare.iter().all(|told| told["more"] == true));
}

fn running(chats: &[u32]) -> Value {
    json!({ "running": chats })
}

#[tokio::test(start_paused = true)]
async fn spec_follow_017_facts_are_told_when_they_change() {
    let (log, writer) = (FakeLog::new(1), FakeWriter::new());
    log.shelf().running = Some(vec![7]);
    let mut follows = follows(&writer);
    follows.open(opening("a", &log, None)).unwrap();
    quiet().await;
    assert_eq!(
        writer.told(),
        [
            json!({"followId": "a", "whole": true, "more": true, "change": running(&[7])}),
            json!({"followId": "a", "place": "g1.s0/0/1", "change": 1}),
        ]
    );
    for chats in [vec![7], vec![7, 8], vec![], vec![7, 8], vec![7, 8]] {
        log.shelf().running = Some(chats);
        log.wake();
        quiet().await;
    }
    assert_eq!(
        changes(&writer.told())[2..],
        [running(&[7, 8]), running(&[]), running(&[7, 8])]
    );
}

#[tokio::test(start_paused = true)]
async fn spec_follow_017_a_fact_that_stayed_is_not_told_again() {
    let (log, writer) = (FakeLog::new(1), FakeWriter::new());
    let mut follows = follows(&writer);
    log.shelf().shared = Some(1);
    log.shelf().running = Some(vec![7]);
    follows.open(opening("a", &log, None)).unwrap();
    quiet().await;
    let told = writer.told().len();
    for (chats, shared) in [(vec![8], 1), (vec![8], 2), (vec![7], 1)] {
        log.shelf().running = Some(chats);
        log.shelf().shared = Some(shared);
        log.wake();
        quiet().await;
    }
    let shared = |chats: u32| json!({ "shared": chats });
    assert_eq!(
        changes(&writer.told())[told..],
        [running(&[8]), shared(2), running(&[7]), shared(1)]
    );
}

#[tokio::test(start_paused = true)]
async fn spec_follow_017_a_whole_list_is_told_when_it_differs() {
    let (list, writer) = (FakeList(watch::channel(vec![1, 2]).0), FakeWriter::new());
    let mut follows = follows(&writer);
    follows
        .open(Opening {
            follow_id: "p".into(),
            after: None,
            source: list.follow().await,
            access: FakeAccess::new(),
        })
        .unwrap();
    quiet().await;
    for shown in [vec![1, 2], vec![1], vec![], vec![], vec![1]] {
        list.0.send_replace(shown);
        quiet().await;
    }
    assert_eq!(
        writer.told(),
        [
            json!({"followId": "p", "whole": true, "more": true, "change": 1}),
            json!({"followId": "p", "change": 2}),
            json!({"followId": "p", "whole": true, "change": 1}),
            json!({"followId": "p", "whole": true}),
            json!({"followId": "p", "whole": true, "change": 1}),
        ]
    );
}

#[tokio::test(start_paused = true)]
async fn spec_follow_017_a_fresh_start_tells_every_fact_again() {
    let (log, writer) = (FakeLog::new(5), FakeWriter::new());
    log.shelf().running = Some(vec![7]);
    let mut follows = follows(&writer);
    follows.open(opening("a", &log, None)).unwrap();
    quiet().await;
    log.shelf().store = "s1".into();
    log.wake();
    quiet().await;
    let mut start: Vec<_> = (1..=5).map(Value::from).collect();
    start.insert(4, running(&[7]));
    let told = writer.told();
    assert_eq!(changes(&told), [start.clone(), start].concat());
    assert_eq!(told[6]["whole"], true);
}

#[tokio::test(start_paused = true)]
async fn spec_follow_018_how_a_follow_ends() {
    let busy = Refusal::from(SharedRefusal::Busy);
    let gone = Refusal::from(SharedRefusal::NotSupported);
    let ends = async |change: &dyn Fn(&FakeLog, &FakeWriter)| {
        let (log, writer) = (FakeLog::new(1), FakeWriter::new());
        change(&log, &writer);
        let mut follows = follows(&writer);
        follows.open(opening("a", &log, None)).unwrap();
        quiet().await;
        clock::sleep(Duration::from_secs(20)).await;
        assert!(!writer.said().contains(&Said::TakenBack("a".into())));
        writer.ended()
    };
    assert_eq!(ends(&|_, _| ()).await, None);
    assert_eq!(
        ends(&|log, _| log.shelf().closed = true).await,
        Some(Ended::Again(None))
    );
    let fails = |not_read: NotRead| {
        move |log: &FakeLog, _: &FakeWriter| log.shelf().fails = Some(not_read.clone())
    };
    assert_eq!(
        ends(&fails(NotRead::Again(Some(busy.clone())))).await,
        Some(Ended::Again(Some(busy)))
    );
    assert_eq!(
        ends(&fails(NotRead::Refused(gone.clone()))).await,
        Some(Ended::Refused(gone))
    );
    let writes =
        |written| move |_: &FakeLog, writer: &FakeWriter| *writer.next.lock().unwrap() = written;
    assert_eq!(ends(&writes(Written::No)).await, Some(Ended::Again(None)));
    assert_eq!(
        ends(&writes(Written::TooLarge)).await,
        Some(refused(SharedRefusal::TooLarge))
    );
    assert_eq!(
        ends(&|_, writer| assert!(writer.writes.forget_permits(usize::MAX) > 0)).await,
        Some(Ended::Again(None))
    );
    assert_eq!(
        ends(&|log, _| log.shelf().hangs = true).await,
        Some(Ended::Again(Some(SharedRefusal::Unavailable.into())))
    );
    assert_eq!(
        ends(&|log, _| log.shelf().long_places = true).await,
        Some(Ended::Again(Some(SharedRefusal::Unavailable.into())))
    );
    assert_eq!(
        ends(&|log, _| log.shelf().hides_its_start = true).await,
        Some(Ended::Again(Some(SharedRefusal::Unavailable.into())))
    );
    assert_eq!(
        ends(&|log, _| log.shelf().panics = true).await,
        Some(Ended::Again(None))
    );
}

#[tokio::test(start_paused = true)]
async fn spec_follow_019_a_quiet_follow_notices_ended_access_within_a_minute() {
    let (log, writer, access) = (FakeLog::new(1), FakeWriter::new(), FakeAccess::new());
    let mut follows = follows(&writer);
    follows
        .open(Opening {
            access: access.clone(),
            ..opening("a", &log, None)
        })
        .unwrap();
    clock::sleep(MINUTE * 3).await;
    quiet().await;
    assert_eq!(log.shelf().reads, 1, "asking reads nothing");
    assert_eq!(*access.asked.lock().unwrap(), 2 + 3);
    access.revoke();
    clock::sleep(MINUTE).await;
    quiet().await;
    assert_eq!(writer.ended(), Some(refused(SharedRefusal::NotAllowed)));
    assert_eq!(writer.told().len(), 1);
}

#[tokio::test(start_paused = true)]
async fn spec_follow_019_a_long_start_notices_ended_access() {
    let (log, writer, access) = (FakeLog::new(100), FakeWriter::gated(0), FakeAccess::new());
    log.shelf().per_read = 100;
    let mut follows = follows(&writer);
    follows
        .open(Opening {
            access: access.clone(),
            ..opening("a", &log, None)
        })
        .unwrap();
    quiet().await;
    access.revoke();
    for _ in 0..100 {
        clock::sleep(Duration::from_secs(4)).await;
        writer.writes.add_permits(1);
        quiet().await;
    }
    assert_eq!(writer.ended(), Some(refused(SharedRefusal::NotAllowed)));
    assert_eq!(writer.told().len(), 15);
}

#[tokio::test(start_paused = true)]
async fn spec_follow_019_slow_reads_hide_no_ended_access() {
    let (log, slow) = (FakeLog::new(1), FakeLog::new(1));
    let (writer, access) = (FakeWriter::new(), FakeAccess::new());
    let mut follows = follows(&writer);
    follows
        .open(Opening {
            access: access.clone(),
            ..opening("a", &log, None)
        })
        .unwrap();
    quiet().await;
    slow.shelf().hangs = true;
    for id in 0..60 {
        follows.open(opening(&id.to_string(), &slow, None)).unwrap();
    }
    access.revoke();
    clock::sleep(MINUTE).await;
    quiet().await;
    let refused = refused(SharedRefusal::NotAllowed);
    assert!(writer.said().contains(&Said::Ended("a".into(), refused)));
}

#[tokio::test(start_paused = true)]
async fn spec_follow_019_reads_again_when_the_source_asks_for_it() {
    let (log, writer) = (FakeLog::new(1), FakeWriter::new());
    log.shelf().look_again = Some(Duration::from_secs(30));
    let mut follows = follows(&writer);
    follows.open(opening("a", &log, None)).unwrap();
    quiet().await;
    log.shelf().running = Some(vec![3]);
    clock::sleep(Duration::from_secs(29)).await;
    assert_eq!(writer.told().len(), 1);
    clock::sleep(Duration::from_secs(2)).await;
    quiet().await;
    assert_eq!(changes(&writer.told()), [json!(1), running(&[3])]);
}

#[tokio::test(start_paused = true)]
async fn spec_follow_019_never_looks_without_a_pause() {
    let (log, writer) = (FakeLog::new(1), FakeWriter::new());
    log.shelf().look_again = Some(Duration::ZERO);
    let mut follows = follows(&writer);
    follows.open(opening("a", &log, None)).unwrap();
    clock::sleep(Duration::from_millis(3_500)).await;
    assert_eq!(log.shelf().reads, 4);
}

#[tokio::test(start_paused = true)]
async fn spec_follow_019_gathers_changes_before_one_read() {
    let (log, writer) = (FakeLog::new(1), FakeWriter::new());
    let mut source = log.source();
    source.gathers = Duration::from_millis(250);
    let mut follows = follows(&writer);
    follows
        .open(Opening {
            source,
            ..opening("a", &log, None)
        })
        .unwrap();
    quiet().await;
    log.add();
    quiet().await;
    log.add();
    assert_eq!(writer.told().len(), 1);
    clock::sleep(Duration::from_millis(251)).await;
    quiet().await;
    assert_eq!(changes(&writer.told()), [json!(1), json!(2), json!(3)]);
}

#[tokio::test(start_paused = true)]
async fn spec_follow_020_a_stop_frees_its_place_and_follows_stay_apart() {
    let (log, writer) = (FakeLog::new(1), FakeWriter::new());
    let limits = Limits {
        follows: 2,
        ..limits()
    };
    let mut follows = Follows::new(writer.clone(), name(), limits);
    follows.open(opening("a", &log, None)).unwrap();
    follows.open(opening("b", &log, None)).unwrap();
    assert_eq!(
        follows.open(opening("a", &log, None)),
        Err(NotOpened::BadId)
    );
    assert_eq!(
        follows.open(opening("c", &log, None)),
        Err(NotOpened::TooMany)
    );
    assert_eq!(follows.open(opening("", &log, None)), Err(NotOpened::BadId));
    let long = "x".repeat(Limits::MOST_FOLLOW_ID_BYTES + 1);
    assert_eq!(
        follows.open(opening(&long, &log, None)),
        Err(NotOpened::BadId)
    );
    quiet().await;
    follows.stop("a");
    follows.stop("a");
    follows.stop("never opened");
    follows.open(opening("c", &log, Some("g1.s0/0/1"))).unwrap();
    quiet().await;
    log.add();
    quiet().await;
    let ids: Vec<_> = writer
        .told()
        .iter()
        .map(|told| told["followId"].clone())
        .collect();
    assert_eq!(ids[..3], ["a", "b", "c"]);
    assert_eq!(ids.len(), 5);
    assert!(!ids[3..].contains(&json!("a")));
    assert!(writer.said().contains(&Said::TakenBack("a".into())));
    drop(follows);
    quiet().await;
    for id in ["b", "c"] {
        assert!(writer.said().contains(&Said::TakenBack(id.into())));
    }
}

#[tokio::test(start_paused = true)]
async fn spec_follow_020_a_follow_that_ended_frees_its_place() {
    let (log, writer) = (FakeLog::new(1), FakeWriter::new());
    log.shelf().fails = Some(NotRead::Again(None));
    let limits = Limits {
        follows: 1,
        ..limits()
    };
    let mut follows = Follows::new(writer.clone(), name(), limits);
    follows.open(opening("a", &log, None)).unwrap();
    quiet().await;
    follows.open(opening("b", &log, None)).unwrap();
}

#[tokio::test(start_paused = true)]
async fn spec_follow_020_a_closed_connection_opens_nothing() {
    let log = FakeLog::new(1);
    let writer = FakeWriter {
        closed: true,
        ..FakeWriter::new()
    };
    assert_eq!(
        follows(&writer).open(opening("a", &log, None)),
        Err(NotOpened::Closed)
    );
}

#[tokio::test(start_paused = true)]
async fn spec_follow_020_a_follow_that_reads_later_holds_up_no_other() {
    let (full, log, writer) = (FakeLog::new(1), FakeLog::new(1), FakeWriter::new());
    full.shelf().fails = Some(NotRead::Later(Duration::from_secs(60)));
    let mut follows = follows(&writer);
    for id in 0..8 {
        follows
            .open(opening(&format!("full {id}"), &full, None))
            .unwrap();
    }
    quiet().await;
    follows.open(opening("free", &log, None)).unwrap();
    quiet().await;
    assert_eq!(full.shelf().reads, 8);
    assert_eq!(writer.told().len(), 1);
    assert_eq!(writer.told()[0]["followId"], "free");
    full.shelf().fails = None;
    clock::sleep(Duration::from_secs(61)).await;
    quiet().await;
    assert_eq!(writer.told().len(), 9);
}

#[tokio::test(start_paused = true)]
async fn spec_follow_020_four_reads_at_once() {
    let (log, writer) = (FakeLog::gated(1, 0), FakeWriter::new());
    let mut follows = follows(&writer);
    for id in 0..64 {
        follows.open(opening(&id.to_string(), &log, None)).unwrap();
    }
    quiet().await;
    assert_eq!(log.shelf().reading, 4);
    log.0.reads.add_permits(64);
    for _ in 0..64 {
        quiet().await;
    }
    let (reads, most) = {
        let shelf = log.shelf();
        (shelf.reads, shelf.most_reading)
    };
    assert_eq!((reads, most), (64, 4));
    assert_eq!(writer.told().len(), 64);
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Happens {
    Change,
    Revoke,
    NotWritten,
}

struct World {
    log: FakeLog,
    access: FakeAccess,
    writer: FakeWriter,
    follows: Follows<FakeWriter>,
    readable: Option<u64>,
}

impl World {
    fn new() -> Self {
        let (log, access, writer) = (
            FakeLog::gated(1, 0),
            FakeAccess::gated(0),
            FakeWriter::gated(0),
        );
        let mut follows = follows(&writer);
        follows
            .open(Opening {
                access: access.clone(),
                ..opening("a", &log, None)
            })
            .unwrap();
        Self {
            log,
            access,
            writer,
            follows,
            readable: None,
        }
    }

    fn head(&self) -> u64 {
        u64::from(*self.log.shelf().changes.last().unwrap())
    }

    fn happens(&mut self, event: Happens) {
        match event {
            Happens::Change => {
                self.log.add();
            }
            Happens::Revoke => {
                self.readable = Some(self.head());
                self.access.revoke();
            }
            Happens::NotWritten => *self.writer.next.lock().unwrap() = Written::No,
        }
    }

    async fn step(&self) {
        for gate in [&self.access.asks, &self.log.0.reads, &self.writer.writes] {
            gate.add_permits(1);
            quiet().await;
            gate.forget_permits(1);
        }
    }

    fn told(&self) -> u64 {
        let told = changes(&self.writer.told());
        told.last().map_or(0, |change| change.as_u64().unwrap())
    }

    fn check(&self, when: &str) {
        let told: Vec<_> = changes(&self.writer.told());
        let expected: Vec<_> = (1..=self.told()).map(Value::from).collect();
        assert_eq!(told, expected, "{when}: no gap and no repeat");
        if let Some(readable) = self.readable {
            assert!(self.told() <= readable, "{when}: told after access ended");
        }
    }
}

async fn one_gate_at_a_time(world: &World, gate: usize) {
    let gates = [&world.access.asks, &world.log.0.reads, &world.writer.writes];
    gates[gate].add_permits(1);
    quiet().await;
    gates[gate].forget_permits(1);
}

#[tokio::test(start_paused = true)]
async fn spec_follow_021_any_order_of_changes_refusals_and_lost_frames() {
    const STEPS: usize = 12;
    let orders = [
        vec![Happens::Change],
        vec![Happens::Change, Happens::Change],
        vec![Happens::Change, Happens::Revoke],
        vec![Happens::Revoke, Happens::Change],
        vec![Happens::Change, Happens::NotWritten],
        vec![Happens::Change, Happens::Revoke, Happens::Change],
        vec![Happens::Change, Happens::Change, Happens::NotWritten],
    ];
    let mut runs = 0;
    for events in orders {
        for at in 0..STEPS.pow(u32::try_from(events.len()).unwrap()) {
            let moments: Vec<_> = (0..events.len())
                .map(|event| at / STEPS.pow(u32::try_from(event).unwrap()) % STEPS)
                .collect();
            if !moments.is_sorted() {
                continue;
            }
            runs += 1;
            let when = format!("{events:?} at {moments:?}");
            let mut world = World::new();
            quiet().await;
            for step in 0..STEPS {
                for (event, moment) in events.iter().zip(&moments) {
                    if *moment == step {
                        world.happens(*event);
                        quiet().await;
                    }
                }
                one_gate_at_a_time(&world, [0, 1, 0, 2][step % 4]).await;
                world.check(&when);
            }
            for _ in 0..12 {
                world.step().await;
            }
            clock::sleep(MINUTE).await;
            world.step().await;
            world.check(&when);
            if world.writer.ended().is_none() {
                assert_eq!(world.readable, None, "{when}: ended access goes unnoticed");
                assert_eq!(world.told(), world.head(), "{when}: a change is missed");
            }
            drop(world.follows);
        }
    }
    assert!(runs > 1_000, "{runs} runs");
}
