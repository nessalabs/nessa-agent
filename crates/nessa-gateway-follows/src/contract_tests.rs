//! What every followed thing promises, run on each implementation
//! (`docs/design/port-tests.md`).

use crate::{Followed, Place, Read, Then, Woken};
use async_trait::async_trait;
use nessa_timer::clock::timeout;
use std::{
    future::{poll_fn, Future},
    pin::pin,
    task::Poll,
    time::Duration,
};

const SOON: Duration = Duration::from_secs(5);

/// Makes a followed thing, and changes what it shows.
#[async_trait]
pub trait SourceHarness: Sync {
    type Source: Followed;

    /// A new follow of the same thing.
    async fn follow(&self) -> Self::Source;
    fn caller(&self) -> <Self::Source as Followed>::Caller;
    /// Makes one change that no later change replaces, and returns a text that
    /// only its row has in JSON, such as the title of a new issue.
    async fn change(&self) -> String;
}

/// A harness of a thing with places.
#[async_trait]
pub trait LogHarness: SourceHarness {
    /// Makes every place given before stop counting: the store was replaced.
    async fn replace_the_store(&self);
    /// The same, because the caller may read other things now. `false` when
    /// that can't happen to this thing.
    async fn change_the_reach(&self) -> bool;
    /// `false` when a place counts only in the follow that gave it, and any
    /// other starts afresh.
    fn places_outlive_a_follow(&self) -> bool {
        true
    }
}

/// A thing whose follower goes on from a place.
pub async fn log_contract<H: LogHarness>(harness: &H) {
    wakes_for_every_change(harness).await;
    starts_with_a_place(harness).await;
    tells_each_change_after_a_place(harness).await;
    goes_on_from_its_own_places(harness).await;
    a_foreign_place_starts_afresh(harness).await;
    let place = newest_place(harness).await;
    harness.replace_the_store().await;
    starts_afresh_after(harness, &place, "the store was replaced").await;
    let place = newest_place(harness).await;
    if harness.change_the_reach().await {
        starts_afresh_after(harness, &place, "the caller may read other things").await;
    }
}

/// A thing without places: a newest state, or a list told whole.
pub async fn whole_contract<H: SourceHarness>(harness: &H) {
    wakes_for_every_change(harness).await;
    let mut source = harness.follow().await;
    let mut before = None;
    for _ in 0..3 {
        let change = harness.change().await;
        let shown = told(harness, &mut source, None).await;
        assert!(shown.starts && shown.place.is_none(), "it is told whole");
        assert!(
            shown.rows.iter().any(|(row, _)| row.contains(&change)),
            "{change} is shown"
        );
        assert!(
            shown.rows.iter().all(|(_, place)| place.is_none()),
            "a thing without places gives none"
        );
        let again = told(harness, &mut source, Some(Place::new("anything"))).await;
        assert_eq!(again, shown, "what did not change reads the same");
        assert_ne!(before.replace(shown), Some(again), "a change shows");
    }
}

#[derive(Clone, Debug, PartialEq)]
struct Seen {
    rows: Vec<(String, Option<Place>)>,
    facts: Vec<String>,
    starts: bool,
    place: Option<Place>,
}

impl Seen {
    fn changes(&self) -> Vec<&str> {
        self.rows.iter().map(|(row, _)| row.as_str()).collect()
    }
}

async fn read<H: SourceHarness>(
    harness: &H,
    source: &mut H::Source,
    after: Option<&Place>,
) -> Read<<H::Source as Followed>::Change> {
    match source.read(&harness.caller(), after).await {
        Ok(read) => read,
        Err(why) => panic!("a readable thing was not read: {why:?}"),
    }
}

/// Reads until there is no more, as the engine does.
async fn told<H: SourceHarness>(harness: &H, source: &mut H::Source, after: Option<Place>) -> Seen {
    let mut seen = Seen {
        rows: Vec::new(),
        facts: Vec::new(),
        starts: false,
        place: after,
    };
    for _ in 0..1_000 {
        let read = read(harness, source, seen.place.as_ref()).await;
        if read.start {
            seen.starts = true;
            seen.rows.clear();
        }
        let before = seen.rows.len();
        for row in read.changes {
            let json = serde_json::to_string(&row.change).expect("a change is JSON");
            seen.rows.push((json, row.place));
        }
        let (place, reads_on) = match read.then {
            Then::ReadOn(place) => (Some(place), true),
            Then::Rest { place, facts, .. } => {
                let facts = facts.iter().map(serde_json::to_string);
                seen.facts = facts.collect::<Result<_, _>>().expect("a fact is JSON");
                (place, false)
            }
        };
        assert!(
            place.is_some() || read.start,
            "a read without a place is told whole"
        );
        let places = seen.rows.iter().filter_map(|(_, place)| place.as_ref());
        for place in places.chain(&place) {
            assert!(
                place.as_str().len() < Place::MOST_BYTES / 2,
                "a place is short"
            );
        }
        // The engine gives the last row the place of its whole read.
        if let (true, Some((_, last))) = (seen.rows.len() > before, seen.rows.last_mut()) {
            last.clone_from(&place);
        }
        seen.place = place;
        if !reads_on {
            return seen;
        }
    }
    panic!("the log never ends");
}

async fn newest_place<H: LogHarness>(harness: &H) -> Place {
    harness.change().await;
    let mut source = harness.follow().await;
    let seen = told(harness, &mut source, None).await;
    seen.place.expect("a log always leads to a place")
}

async fn woken<S: Followed>(source: &mut S, why: &str) {
    let woken = timeout(SOON, source.changed()).await;
    assert_eq!(woken, Ok(Woken::Changed), "{why}");
}

/// Only `changed` takes a notice. A source that let `read` take it would lose
/// the change made between its read of the store and its return.
async fn wakes_for_every_change<H: SourceHarness>(harness: &H) {
    let mut source = harness.follow().await;
    harness.change().await;
    told(harness, &mut source, None).await;
    woken(&mut source, "a change before the end of a read wakes").await;
    settles(&mut source).await;
    harness.change().await;
    woken(&mut source, "a change after a dropped wait wakes").await;
}

/// Waits, and drops the wait, once every notice was taken.
async fn settles<S: Followed>(source: &mut S) {
    for _ in 0..100 {
        let mut wait = pin!(source.changed());
        let waits = poll_fn(|context| Poll::Ready(wait.as_mut().poll(context).is_pending()));
        if waits.await {
            return;
        }
    }
    panic!("it wakes without a change");
}

async fn starts_with_a_place<H: LogHarness>(harness: &H) {
    let mut source = harness.follow().await;
    let first = told(harness, &mut source, None).await;
    assert!(first.starts, "without a place, a log starts afresh");
    assert!(first.place.is_some(), "a log always leads to a place");
    let again = told(harness, &mut source, first.place).await;
    assert_eq!((again.changes(), again.starts), (vec![], false));
    assert_eq!(again.facts, first.facts, "nothing changed");
}

async fn tells_each_change_after_a_place<H: LogHarness>(harness: &H) {
    let mut source = harness.follow().await;
    let first = told(harness, &mut source, None).await;
    let mut made = Vec::new();
    for _ in 0..3 {
        made.push(harness.change().await);
    }
    let seen = told(harness, &mut source, first.place).await;
    assert!(!seen.starts, "the place still counts");
    assert_eq!(
        seen.facts.is_empty(),
        first.facts.is_empty(),
        "a fact is there also when it is empty"
    );
    let changes = seen.changes();
    assert_eq!(changes.len(), made.len(), "only what changed is told");
    for (told, made) in changes.iter().zip(&made) {
        assert!(told.contains(made), "{told} tells {made}, in order");
    }
}

async fn goes_on_from_its_own_places<H: LogHarness>(harness: &H) {
    for _ in 0..3 {
        harness.change().await;
    }
    let mut source = harness.follow().await;
    let all = told(harness, &mut source, None).await;
    for (at, (_, place)) in all.rows.iter().enumerate() {
        let Some(place) = place else { continue };
        let mut source = harness.follow().await;
        let rest = told(harness, &mut source, Some(place.clone())).await;
        assert_eq!(rest.starts, !harness.places_outlive_a_follow(), "{place:?}");
        if !rest.starts {
            assert_eq!(rest.changes(), all.changes()[at + 1..], "after {place:?}");
        }
    }
}

async fn a_foreign_place_starts_afresh<H: LogHarness>(harness: &H) {
    for foreign in [
        "",
        "nonsense",
        "\u{1F600}",
        "18446744073709551616",
        "../../etc",
    ] {
        let place = Place::new(foreign);
        starts_afresh_after(harness, &place, "it is not a place of this log").await;
    }
}

async fn starts_afresh_after<H: LogHarness>(harness: &H, place: &Place, why: &str) {
    let mut source = harness.follow().await;
    let seen = told(harness, &mut source, Some(place.clone())).await;
    assert!(seen.starts, "{place:?} starts afresh, because {why}");
}
