use super::ending::Ended;
use super::ports::{Access, Followed, NotRead, Outlet, Read, Woken, Written};
use crate::domain::{
    limits::Limits,
    part::{Part, Told},
    place::{GatewayName, Place},
};
use nessa_product_values::SharedRefusal;
use nessa_timer::clock;
use sha2::{Digest, Sha256};
use std::{future::Future, sync::Arc, time::Duration};
use tokio::sync::Semaphore;

type Fingerprint = [u8; 32];

pub(super) struct Serving<S, A, O: Outlet> {
    pub follow_id: String,
    pub source: S,
    pub access: A,
    pub outlet: LastWord<O>,
    pub after: Option<Place>,
    pub name: Arc<GatewayName>,
    pub turns: Arc<Semaphore>,
    pub limits: Limits,
}

/// What the caller was told so far.
#[derive(Default)]
struct Caller {
    /// It has everything the last read found.
    level: bool,
    /// The parts without a place that the last read told.
    without_a_place: Vec<Fingerprint>,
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
        let mut caller = Caller::default();
        loop {
            let read = match self.read().await {
                Ok(read) => read,
                Err(not_read) => return not_read.into(),
            };
            let look_again = read.look_again;
            if let Err(ended) = self.tell(&mut caller, read.parts).await {
                return ended;
            }
            if !caller.level {
                continue;
            }
            if let Err(ended) = self.rest(look_again).await {
                return ended;
            }
        }
    }

    /// One read, with the question who may read before and after it. What was
    /// read is dropped when the answer changed meanwhile.
    async fn read(&mut self) -> Result<Read<S::Change>, NotRead> {
        let (access, source, after) = (&self.access, &mut self.source, self.after.as_ref());
        in_turn(&self.turns, self.limits.read, async {
            let caller = access.admit().await?;
            let read = source.read(&caller, after).await?;
            access.admit().await?;
            Ok(read)
        })
        .await
    }

    async fn tell(
        &mut self,
        caller: &mut Caller,
        parts: Vec<Part<S::Change>>,
    ) -> Result<(), Ended> {
        let more = parts.last().is_some_and(|part| part.more);
        if more && parts.last().is_some_and(|part| part.place.is_none()) {
            tracing::error!(follow = %self.follow_id, "a source has more to tell and no place to go on from");
            return Err(Ended::Again(None));
        }
        let may_skip = caller.level && !parts.iter().any(Part::begins_a_log);
        let known = std::mem::take(&mut caller.without_a_place);
        let mut telling = Vec::with_capacity(parts.len());
        for part in parts {
            let change = part.change.as_ref().map(serde_json::to_string).transpose();
            let change = change.map_err(|error| {
                tracing::error!(follow = %self.follow_id, %error, "a change is not JSON");
                Ended::Again(None)
            })?;
            if let (None, Some(change)) = (&part.place, &change) {
                let fingerprint = fingerprint(change);
                caller.without_a_place.push(fingerprint);
                if may_skip && known.contains(&fingerprint) {
                    continue;
                }
            }
            telling.push(Told {
                follow_id: self.follow_id.clone(),
                place: part.place.as_ref().map(|place| self.name.mark(place)),
                whole: part.whole,
                more: part.more,
                change,
            });
            if let Some(place) = part.place {
                self.after = Some(place);
            }
        }
        if telling.is_empty() && !caller.level {
            telling.push(Told {
                follow_id: self.follow_id.clone(),
                place: self.after.as_ref().map(|place| self.name.mark(place)),
                whole: false,
                more: false,
                change: None,
            });
        }
        if let Some(last) = telling.last_mut() {
            last.more = more;
        }
        for told in telling {
            match self.outlet.write(told, self.limits.write).await {
                Written::Yes => {}
                Written::No => return Err(Ended::Again(None)),
                Written::TooLarge => return Err(Ended::Refused(SharedRefusal::TooLarge.into())),
            }
        }
        caller.level = !more;
        Ok(())
    }

    /// Waits for the next reason to read. Meanwhile it asks now and then
    /// whether the caller may still read, since nobody announces that.
    async fn rest(&mut self, look_again: Option<Duration>) -> Result<(), Ended> {
        let read_by = look_again.map(|wait| clock::now() + wait);
        loop {
            let ask_by = clock::now() + self.limits.ask_again;
            tokio::select! {
                woken = self.source.changed() => match woken {
                    Woken::Closed => return Err(Ended::Again(None)),
                    Woken::Changed => {
                        clock::sleep(self.source.gathers()).await;
                        return Ok(());
                    }
                },
                () = until(read_by) => return Ok(()),
                () = clock::sleep_until(ask_by) => {
                    let ask = async { self.access.admit().await.map(drop) };
                    in_turn(&self.turns, self.limits.read, ask).await.map_err(Ended::from)?;
                }
            }
        }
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

async fn until(at: Option<clock::Instant>) {
    match at {
        Some(at) => clock::sleep_until(at).await,
        None => std::future::pending().await,
    }
}

fn fingerprint(change: &str) -> Fingerprint {
    Sha256::digest(change).into()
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
