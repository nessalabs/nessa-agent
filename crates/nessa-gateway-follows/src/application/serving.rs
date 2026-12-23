use super::ending::Ended;
use super::ports::{Access, Followed, NotRead, Outlet, Woken, Written};
use crate::domain::{
    limits::Limits,
    place::{GatewayName, Place},
    read::{Read, Row, Then, Told},
};
use nessa_product_values::SharedRefusal;
use nessa_timer::clock::{self, Instant};
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::{future::Future, sync::Arc, time::Duration};
use tokio::sync::Semaphore;

const SOONEST_LOOK: Duration = Duration::from_secs(1);

type Fingerprint = [u8; 32];

pub(super) struct Serving<S, A, O: Outlet> {
    pub follow_id: String,
    pub source: S,
    pub access: A,
    pub outlet: LastWord<O>,
    pub after: Option<Place>,
    pub name: Arc<GatewayName>,
    pub turns: Arc<Turns>,
    pub limits: Limits,
}

/// The turns of one connection's follows. A question who may read never waits
/// for a slow read.
pub(super) struct Turns {
    read: Semaphore,
    ask: Semaphore,
}

impl Turns {
    pub fn new(at_once: usize) -> Self {
        Self {
            read: Semaphore::new(at_once),
            ask: Semaphore::new(at_once),
        }
    }
}

/// What the caller was told so far.
struct Caller {
    /// It has everything the last read found.
    level: bool,
    /// The last place it was told.
    place: Option<Place>,
    /// The whole thing it was told last, for a thing without places.
    whole: Option<Fingerprint>,
    facts: Option<Fingerprint>,
    asked_at: Instant,
    /// Since when it is behind a place that nothing was told for.
    behind_since: Option<Instant>,
}

/// A read in JSON, as it is told.
struct Found {
    start: bool,
    rows: Vec<(String, Option<Place>)>,
    facts: Vec<String>,
    place: Option<Place>,
    reads_on: bool,
    look_again: Option<Duration>,
}

impl<S, A, O> Serving<S, A, O>
where
    S: Followed,
    A: Access<Caller = S::Caller>,
    O: Outlet,
{
    pub async fn run(mut self) {
        let ended = self.serve().await;
        self.outlet.end(ended);
    }

    async fn serve(&mut self) -> Ended {
        let mut caller = Caller {
            level: false,
            place: None,
            whole: None,
            facts: None,
            asked_at: clock::now(),
            behind_since: None,
        };
        loop {
            match self.step(&mut caller).await {
                Ok(()) => {}
                Err(ended) => return ended,
            }
        }
    }

    async fn step(&mut self, caller: &mut Caller) -> Result<(), Ended> {
        let read = self.read().await?;
        caller.asked_at = clock::now();
        let found = self.found(read)?;
        let (reads_on, look_again) = (found.reads_on, found.look_again);
        self.after = found.place.clone();
        let parts = found.tell(caller);
        // What a level caller lacks is only a place while nothing is told.
        caller.level = !reads_on || (caller.level && parts.is_empty());
        for told in parts {
            self.ask_when_due(caller).await?;
            self.write(caller, told).await?;
        }
        if self.after == caller.place {
            caller.behind_since = None;
        } else {
            caller.behind_since.get_or_insert_with(clock::now);
        }
        if reads_on {
            return self.keep_up(caller).await;
        }
        self.rest(caller, look_again).await
    }

    /// One read, with the question who may read before and after it. What was
    /// read is dropped when the answer changed meanwhile.
    async fn read(&mut self) -> Result<Read<S::Change>, NotRead> {
        let (access, source, after) = (&self.access, &mut self.source, self.after.as_ref());
        in_turn(&self.turns.read, self.limits.read, async {
            let caller = access.admit().await?;
            let read = source.read(&caller, after).await?;
            access.admit().await?;
            Ok(read)
        })
        .await
    }

    /// Nobody announces that access ended, so a follow that is quiet, or busy
    /// writing a long start, asks now and then.
    async fn ask_when_due(&mut self, caller: &mut Caller) -> Result<(), Ended> {
        if clock::now() < caller.asked_at + self.limits.ask_again {
            return Ok(());
        }
        let ask = async { self.access.admit().await.map(drop) };
        in_turn(&self.turns.ask, self.limits.read, ask).await?;
        caller.asked_at = clock::now();
        Ok(())
    }

    async fn write(&mut self, caller: &mut Caller, mut told: Told) -> Result<(), Ended> {
        told.follow_id.clone_from(&self.follow_id);
        if let Some(place) = told.place.take() {
            let Some(marked) = self.name.mark(&place) else {
                return Err(self.is_wrong("its place is too long to come back"));
            };
            told.place = Some(marked);
            caller.place = Some(place);
        }
        match self.outlet.write(told, self.limits.write).await {
            Written::Yes => Ok(()),
            Written::No => Err(Ended::Again(None)),
            Written::TooLarge => Err(Ended::Refused(SharedRefusal::TooLarge.into())),
        }
    }

    /// Waits for the next reason to read.
    async fn rest(
        &mut self,
        caller: &mut Caller,
        look_again: Option<Duration>,
    ) -> Result<(), Ended> {
        let read_by = look_again.map(|wait| clock::now() + wait.max(SOONEST_LOOK));
        loop {
            self.keep_up(caller).await?;
            let since = caller
                .behind_since
                .map_or(caller.asked_at, |at| at.min(caller.asked_at));
            tokio::select! {
                woken = self.source.changed() => match woken {
                    Woken::Closed => return Err(Ended::Again(None)),
                    Woken::Changed => {
                        clock::sleep(self.source.gathers()).await;
                        return Ok(());
                    }
                },
                () = until(read_by) => return Ok(()),
                () = clock::sleep_until(since + self.limits.ask_again) => {}
            }
        }
    }

    /// What is due once a minute, however busy the follow is.
    async fn keep_up(&mut self, caller: &mut Caller) -> Result<(), Ended> {
        self.ask_when_due(caller).await?;
        self.tell_how_far(caller).await
    }

    /// Tells the place that changes nobody follows led to, so an open after a
    /// long quiet time does not read them all again.
    async fn tell_how_far(&mut self, caller: &mut Caller) -> Result<(), Ended> {
        let due = |since| clock::now() >= since + self.limits.ask_again;
        if !caller.behind_since.is_some_and(due) {
            return Ok(());
        }
        caller.behind_since = None;
        let told = Told {
            place: self.after.clone(),
            more: !caller.level,
            ..Told::default()
        };
        self.write(caller, told).await
    }

    fn found(&self, read: Read<S::Change>) -> Result<Found, Ended> {
        let json = |change: &S::Change| self.json(change);
        let rows = read
            .changes
            .iter()
            .map(|Row { change, place }| Ok((json(change)?, place.clone())))
            .collect::<Result<_, Ended>>()?;
        let (place, facts, reads_on, look_again) = match read.then {
            Then::ReadOn(place) => (Some(place), Vec::new(), true, None),
            Then::Rest {
                place,
                facts,
                look_again,
            } => (place, facts, false, look_again),
        };
        if place.is_none() && !read.start {
            return Err(self.is_wrong("it gave changes without a place and without a start"));
        }
        Ok(Found {
            start: read.start,
            rows,
            facts: facts.iter().map(json).collect::<Result<_, _>>()?,
            place,
            reads_on,
            look_again,
        })
    }

    fn json(&self, change: &impl Serialize) -> Result<String, Ended> {
        serde_json::to_string(change).map_err(|_| self.is_wrong("a change is not JSON"))
    }

    fn is_wrong(&self, why: &str) -> Ended {
        tracing::error!(follow = %self.follow_id, why, "a followed thing broke its contract");
        Ended::Again(Some(SharedRefusal::Unavailable.into()))
    }
}

impl Found {
    /// The parts to tell a caller who was told `caller` before.
    fn tell(self, caller: &mut Caller) -> Vec<Told> {
        let Self {
            start,
            rows,
            facts,
            place,
            reads_on,
            ..
        } = self;
        if start {
            caller.place = None;
            caller.facts = None;
        }
        let facts = if reads_on {
            Vec::new()
        } else {
            let known = caller.facts.replace(fingerprint(&facts));
            let news = caller.facts != known;
            if news {
                facts
            } else {
                Vec::new()
            }
        };
        if place.is_none() {
            let all = fingerprint(rows.iter().map(|(change, _)| change).chain(&facts));
            if caller.whole.replace(all) == Some(all) {
                return Vec::new();
            }
        } else {
            caller.whole = None;
        }
        let mut parts: Vec<_> = rows
            .into_iter()
            .map(|(change, place)| (Some(change), place))
            .chain(facts.into_iter().map(|fact| (Some(fact), None)))
            .collect();
        match parts.last_mut() {
            Some((_, last)) => *last = place,
            None if start || (!caller.level && !reads_on) => parts.push((None, place)),
            None => {}
        }
        let last = parts.len().saturating_sub(1);
        parts
            .into_iter()
            .enumerate()
            .map(|(at, (change, place))| Told {
                follow_id: String::new(),
                place,
                whole: start && at == 0,
                more: at < last || reads_on,
                change,
            })
            .collect()
    }
}

/// Runs `work` when it is this follow's turn, so a connection with many
/// follows reaches the stores a few at a time.
async fn in_turn<T>(
    turns: &Semaphore,
    within: Duration,
    work: impl Future<Output = Result<T, NotRead>>,
) -> Result<T, NotRead> {
    let _turn = turns.acquire().await;
    clock::timeout(within, work)
        .await
        .unwrap_or_else(|_| Err(NotRead::Again(Some(SharedRefusal::Unavailable.into()))))
}

async fn until(at: Option<Instant>) {
    match at {
        Some(at) => clock::sleep_until(at).await,
        None => std::future::pending().await,
    }
}

fn fingerprint<'a>(changes: impl IntoIterator<Item = &'a String>) -> Fingerprint {
    let mut hash = Sha256::new();
    for change in changes {
        hash.update(change);
        hash.update(b"\n");
    }
    hash.finalize().into()
}

/// A follow whose task panicked still ends, so its caller opens it again
/// instead of waiting for changes that never come.
pub(super) struct LastWord<O: Outlet>(Option<O>);

impl<O: Outlet> LastWord<O> {
    pub fn new(outlet: O) -> Self {
        Self(Some(outlet))
    }

    async fn write(&mut self, told: Told, within: Duration) -> Written {
        match &mut self.0 {
            Some(outlet) => outlet.write(told, clock::now() + within).await,
            None => Written::No,
        }
    }

    fn end(&mut self, ended: Ended) {
        if let Some(outlet) = self.0.take() {
            outlet.end(ended);
        }
    }
}

impl<O: Outlet> Drop for LastWord<O> {
    fn drop(&mut self) {
        if std::thread::panicking() {
            self.end(Ended::Again(None));
        }
    }
}
