//! What every followed thing promises, run on each implementation
//! (`docs/design/port-tests.md`).

use crate::{Followed, Part, Place, Read, Woken};
use async_trait::async_trait;
use nessa_timer::clock::timeout;
use std::time::Duration;

const SOON: Duration = Duration::from_secs(5);

/// Makes a followed thing, and changes what it shows.
#[async_trait]
pub trait SourceHarness: Sync {
    type Source: Followed;

    /// A new follow of the same thing.
    async fn follow(&self) -> Self::Source;
    fn caller(&self) -> <Self::Source as Followed>::Caller;
    /// Makes one change a follower is told.
    async fn change(&self);
}

/// A harness of a thing with stored changes.
#[async_trait]
pub trait LogHarness: SourceHarness {
    /// Makes every place given before stop counting: the store was replaced.
    async fn replace_the_store(&self);
    /// The same, because the caller may read other things now. `false` when
    /// that can't happen to this thing.
    async fn change_the_reach(&self) -> bool;
}

/// A thing with stored changes, each with a place.
pub async fn log_contract<H: LogHarness>(harness: &H) {
    starts_with_a_place(harness).await;
    tells_what_changed_while_it_read(harness).await;
    goes_on_from_its_own_places(harness).await;
    a_foreign_place_starts_afresh(harness).await;
    harness.change().await;
    let mut source = harness.follow().await;
    let place = told(harness, &mut source, None).await.place;
    harness.replace_the_store().await;
    starts_afresh_after(harness, &place, "the store was replaced").await;
    let mut source = harness.follow().await;
    let place = told(harness, &mut source, None).await.place;
    if harness.change_the_reach().await {
        starts_afresh_after(harness, &place, "the caller may read other things").await;
    }
}

/// A thing with only a newest state.
pub async fn picture_contract<H: SourceHarness>(harness: &H) {
    let mut source = harness.follow().await;
    harness.change().await;
    woken(&mut source).await;
    for after in [None, Some(Place::new("anything"))] {
        let read = read(harness, &mut source, after.as_ref()).await;
        let [picture] = read.parts.as_slice() else {
            panic!("a picture is one part, not {}", read.parts.len());
        };
        assert!(picture.whole && !picture.more, "a picture is whole");
        assert!(picture.place.is_none(), "a picture has no place");
        assert!(picture.change.is_some(), "a picture shows something");
    }
    harness.change().await;
    woken(&mut source).await;
}

struct Seen {
    parts: usize,
    changes: usize,
    begins_afresh: bool,
    place: Place,
    places: Vec<Place>,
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

/// Reads until nothing more is told, as the engine does.
async fn told<H: SourceHarness>(harness: &H, source: &mut H::Source, after: Option<Place>) -> Seen {
    let mut seen = Seen {
        parts: 0,
        changes: 0,
        begins_afresh: false,
        place: after.clone().unwrap_or_else(|| Place::new("")),
        places: Vec::new(),
    };
    let mut after = after;
    for _ in 0..1_000 {
        let read = read(harness, source, after.as_ref()).await;
        for part in &read.parts {
            seen.parts += 1;
            seen.changes += usize::from(part.place.is_some() && part.change.is_some());
            assert!(
                !part.whole || part.begins_a_log(),
                "a log's start leads to a place"
            );
            seen.begins_afresh |= part.whole;
            if let Some(place) = &part.place {
                assert!(
                    place.as_str().len() < Place::MOST_BYTES / 2,
                    "a place is short"
                );
                seen.places.push(place.clone());
                after = Some(place.clone());
            }
        }
        if !read.parts.last().is_some_and(|part| part.more) {
            seen.place = after.expect("a log always leads to a place");
            return seen;
        }
        assert!(
            read.parts.last().is_some_and(|part| part.place.is_some()),
            "a read that has more ends with a place"
        );
    }
    panic!("the log never ends");
}

async fn woken<S: Followed>(source: &mut S) {
    let woken = timeout(SOON, source.changed()).await;
    assert_eq!(woken.expect("a change wakes a follower"), Woken::Changed);
}

async fn starts_with_a_place<H: LogHarness>(harness: &H) {
    let mut source = harness.follow().await;
    let first = told(harness, &mut source, None).await;
    assert!(first.begins_afresh, "without a place, a log starts afresh");
    let again = told(harness, &mut source, Some(first.place)).await;
    assert_eq!(
        (again.changes, again.begins_afresh),
        (0, false),
        "nothing changed"
    );
}

async fn tells_what_changed_while_it_read<H: LogHarness>(harness: &H) {
    let mut source = harness.follow().await;
    harness.change().await;
    woken(&mut source).await;
    let first = told(harness, &mut source, None).await;
    harness.change().await;
    woken(&mut source).await;
    let next = told(harness, &mut source, Some(first.place)).await;
    assert!(
        next.changes > 0 && !next.begins_afresh,
        "only what changed is told"
    );
}

async fn goes_on_from_its_own_places<H: LogHarness>(harness: &H) {
    for _ in 0..3 {
        harness.change().await;
    }
    let mut source = harness.follow().await;
    let whole = told(harness, &mut source, None).await;
    for place in whole.places {
        let mut other = harness.follow().await;
        let rest = told(harness, &mut other, Some(place.clone())).await;
        assert!(!rest.begins_afresh, "{place:?} still counts");
        let after = told(harness, &mut other, Some(rest.place)).await;
        assert_eq!(after.changes, 0, "going on from {place:?} reaches the end");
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
        starts_afresh_after(
            harness,
            &Place::new(foreign),
            "it is not a place of this log",
        )
        .await;
    }
}

async fn starts_afresh_after<H: LogHarness>(harness: &H, place: &Place, why: &str) {
    let mut source = harness.follow().await;
    let seen = told(harness, &mut source, Some(place.clone())).await;
    assert!(seen.begins_afresh, "{place:?} starts afresh, because {why}");
}

impl<Change> Part<Change> {
    /// The same part, with more to come after it.
    pub fn with_more(self) -> Self {
        Self { more: true, ..self }
    }

    /// The same part, as the first of a fresh start.
    pub fn starting(self) -> Self {
        Self {
            whole: true,
            ..self
        }
    }
}
