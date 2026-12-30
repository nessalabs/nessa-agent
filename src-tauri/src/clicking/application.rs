use std::sync::{Arc, Mutex, MutexGuard};

use serde::Serialize;
use tokio::sync::oneshot;

use super::domain::{fits, is_named, kind_of, shortened, Kind, Seen};
use crate::card::domain::Point;
use crate::typing::domain::Cannot;

pub const COUNT_MS: u64 = 6_000;
pub const QUIET_MS: u64 = 1_000;
pub const SHOWN_MS: u64 = 5_000;
pub const MOST_MS: u64 = 45_000;
pub const LATEST_MS: u64 = 50_000;
pub const OWN_KEY_MS: u64 = 120;
const SECOND: u64 = 1_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub enum Press {
    Taken,
    Refused,
    Unsure,
}

pub trait Thing: Send + Sync {
    fn now(&self) -> Result<Seen, Cannot>;
    fn press(&self) -> Press;
}

pub trait Things: Send + Sync {
    fn at(&self, process: i32, spot: Point) -> Result<Arc<dyn Thing>, Cannot>;
    fn keys_held(&self) -> bool;
    fn presses(&self) -> u32;
    fn take_answer_keys(&self) -> bool;
    fn give_back_answer_keys(&self);
    fn now_ms(&self) -> u64;
}

pub trait Turns: Send + Sync {
    fn process_of(&self, turn: &str) -> Option<i32>;
    fn is_in_front(&self, process: i32) -> bool;
    fn click_kind(&self, turn: &str, kind: Kind) -> Result<Kind, Cannot>;
    fn no_more_clicks(&self, turn: &str);
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OnShow {
    pub click: u64,
    pub is_attended: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Count {
    pub seconds: Option<u64>,
    pub keys: Keys,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Keys {
    #[default]
    Soon,
    Taken,
    None,
}

impl Count {
    pub fn first(counts: bool) -> Self {
        Self {
            seconds: counts.then_some(COUNT_MS / SECOND),
            keys: Keys::Soon,
        }
    }
}

pub trait Shows: Send + Sync {
    fn on_show(&self) -> Option<OnShow>;
    fn count(&self, click: u64, count: Count);
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum By {
    Nessa,
    Time,
    Person,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum End {
    Clicked(By),
    Refused(Cannot),
    Unsure(By),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Said {
    Yes,
    No,
}

pub struct Ask {
    pub turn: String,
    pub spot: Option<Point>,
    pub name: String,
    pub kind: Kind,
}

pub struct Found {
    pub name: String,
    pub kind: Kind,
}

pub enum Answer {
    Ended(End),
    Waits { click: u64, ending: Ending },
}

pub type Ending = oneshot::Receiver<End>;

enum Phase {
    Asked,
    Armed {
        left: u64,
        ticked_at: u64,
        strange: Option<u64>,
    },
    Agreed(By),
    Looking,
    Pressing,
}

struct Pending {
    click: u64,
    turn: String,
    process: i32,
    thing: Arc<dyn Thing>,
    seen: Seen,
    kind: Kind,
    phase: Phase,
    asked_at: u64,
    waits_from: u64,
    was_shown: bool,
    quiet: (u32, u64),
    counted: Count,
    tell: oneshot::Sender<End>,
}

#[derive(Default)]
struct Desk {
    last: u64,
    pending: Option<Pending>,
    is_looking: bool,
    said: Option<Said>,
}

pub struct Clicks {
    things: Arc<dyn Things>,
    turns: Arc<dyn Turns>,
    shows: Arc<dyn Shows>,
    desk: Mutex<Desk>,
    has_keys: Mutex<Option<bool>>,
}

fn held<T>(lock: &Mutex<T>) -> MutexGuard<'_, T> {
    lock.lock().unwrap_or_else(|held| held.into_inner())
}

struct Looking<'a>(&'a Mutex<Desk>);

impl Drop for Looking<'_> {
    fn drop(&mut self) {
        held(self.0).is_looking = false;
    }
}

impl Pending {
    fn why_over(&self, on_show: Option<OnShow>, turns: &dyn Turns, now: u64) -> Option<Cannot> {
        let passed = now.saturating_sub(self.asked_at);
        let is_shown = on_show.is_some_and(|shown| shown.click == self.click);
        let is_late = self.needs_card() && now.saturating_sub(self.waits_from) > SHOWN_MS;
        if turns.process_of(&self.turn).is_none() {
            Some(Cannot::Over)
        } else if !turns.is_in_front(self.process) {
            Some(Cannot::OtherApp)
        } else if self.was_shown && !is_shown {
            Some(Cannot::Stopped)
        } else if !self.was_shown && is_late {
            Some(Cannot::NotShown)
        } else if self.is_agreed() {
            (passed > LATEST_MS).then_some(Cannot::AppSilent)
        } else {
            (passed > MOST_MS).then_some(Cannot::NotAnswered)
        }
    }

    fn why_disturbed(&self, on_show: Option<OnShow>, presses: u32) -> Option<Cannot> {
        let is_attended = on_show.is_some_and(|shown| shown.is_attended);
        if presses == self.quiet.0 || is_attended {
            None
        } else if self.needs_card() {
            Some(Cannot::Stopped)
        } else {
            Some(Cannot::KeysHeld)
        }
    }

    fn wants_keys(&self) -> bool {
        let can_stop = matches!(
            self.phase,
            Phase::Armed { .. } | Phase::Agreed(_) | Phase::Looking
        );
        self.needs_card() && can_stop
    }

    fn needs_card(&self) -> bool {
        self.kind != Kind::Asked
    }

    fn is_agreed(&self) -> bool {
        matches!(
            self.phase,
            Phase::Agreed(_) | Phase::Looking | Phase::Pressing
        )
    }

    fn step(
        &mut self,
        said: Option<Said>,
        is_attended: bool,
        things: &dyn Things,
        has_keys: bool,
        now: u64,
    ) -> Option<Cannot> {
        let presses = things.presses();
        match &mut self.phase {
            Phase::Asked if said == Some(Said::No) => return Some(Cannot::Stopped),
            Phase::Asked => {
                if presses != self.quiet.0 || things.keys_held() {
                    self.quiet = (presses, now);
                }
                if now.saturating_sub(self.quiet.1) >= QUIET_MS {
                    self.phase = Phase::Armed {
                        left: COUNT_MS,
                        ticked_at: now,
                        strange: None,
                    };
                }
            }
            Phase::Armed {
                left,
                ticked_at,
                strange,
            } => {
                let passed = now.saturating_sub(*ticked_at);
                *ticked_at = now;
                match said {
                    Some(Said::Yes) => {
                        self.quiet.0 = presses;
                        self.phase = Phase::Agreed(By::Person);
                    }
                    Some(Said::No) => return Some(Cannot::Stopped),
                    None if is_attended => {
                        (self.quiet.0, *strange) = (presses, None);
                    }
                    None => {
                        if presses != self.quiet.0 {
                            self.quiet.0 = presses;
                            strange.get_or_insert(now);
                        }
                        if strange.is_some_and(|at| now.saturating_sub(at) > OWN_KEY_MS) {
                            return Some(Cannot::Stopped);
                        }
                        let counts = self.kind == Kind::Unsure && has_keys;
                        if counts && strange.is_none() && !things.keys_held() {
                            *left = left.saturating_sub(passed);
                            if *left == 0 {
                                self.phase = Phase::Agreed(By::Time);
                            }
                        }
                    }
                }
            }
            Phase::Agreed(_) | Phase::Looking | Phase::Pressing => {}
        }
        None
    }

    fn count(&self, has_keys: Option<bool>) -> Count {
        let Phase::Armed { left, .. } = &self.phase else {
            return self.counted;
        };
        let keys = match has_keys {
            None => Keys::Soon,
            Some(true) => Keys::Taken,
            Some(false) => Keys::None,
        };
        let counts = self.kind == Kind::Unsure && keys != Keys::None;
        Count {
            seconds: counts.then(|| left.div_ceil(SECOND)),
            keys,
        }
    }
}

fn said_no(desk: &Desk) -> bool {
    desk.said == Some(Said::No)
}

impl Clicks {
    pub fn new(things: Arc<dyn Things>, turns: Arc<dyn Turns>, shows: Arc<dyn Shows>) -> Self {
        Self {
            things,
            turns,
            shows,
            desk: Mutex::default(),
            has_keys: Mutex::default(),
        }
    }

    pub fn ask(&self, ask: &Ask) -> (Answer, Option<Found>) {
        let (asked_at, presses) = (self.things.now_ms(), self.things.presses());
        let refused = |cannot| Answer::Ended(End::Refused(cannot));
        if let Err(cannot) = self.turns.click_kind(&ask.turn, ask.kind) {
            return (refused(cannot), None);
        }
        let _looking = {
            let mut desk = held(&self.desk);
            if desk.is_looking || desk.pending.is_some() {
                return (refused(Cannot::Busy), None);
            }
            desk.is_looking = true;
            Looking(&self.desk)
        };
        let (process, thing, seen) = match self.look(ask) {
            Ok(found) => found,
            Err(cannot) => return (refused(cannot), None),
        };
        let mut found = Found {
            name: shortened(&seen.name),
            kind: kind_of(ask.kind, &seen),
        };
        if !is_named(&seen.name, &ask.name) {
            return (refused(Cannot::OtherName), Some(found));
        }
        if !seen.is_on {
            return (refused(Cannot::NothingThere), Some(found));
        }
        match self.turns.click_kind(&ask.turn, found.kind) {
            Ok(kind) => found.kind = kind,
            Err(cannot) => return (refused(cannot), Some(found)),
        }
        if found.kind == Kind::Changes && !fits(&seen.name) {
            return (refused(Cannot::NotShown), Some(found));
        }
        let (tell, mut ending) = oneshot::channel();
        let is_free = found.kind == Kind::Asked;
        let now = self.things.now_ms();
        let click = {
            let mut desk = held(&self.desk);
            desk.last += 1;
            desk.said = None;
            desk.pending = Some(Pending {
                click: desk.last,
                turn: ask.turn.clone(),
                process,
                thing,
                seen,
                kind: found.kind,
                phase: if is_free {
                    Phase::Agreed(By::Nessa)
                } else {
                    Phase::Asked
                },
                asked_at,
                waits_from: now,
                was_shown: false,
                quiet: (presses, now),
                counted: Count::first(found.kind == Kind::Unsure),
                tell,
            });
            desk.last
        };
        if is_free {
            self.press();
            let ended = ending.try_recv().unwrap_or(End::Unsure(By::Nessa));
            return (Answer::Ended(ended), Some(found));
        }
        (Answer::Waits { click, ending }, Some(found))
    }

    fn look(&self, ask: &Ask) -> Result<(i32, Arc<dyn Thing>, Seen), Cannot> {
        let process = self.turns.process_of(&ask.turn).ok_or(Cannot::Over)?;
        if !self.turns.is_in_front(process) {
            return Err(Cannot::OtherApp);
        }
        let thing = self
            .things
            .at(process, ask.spot.ok_or(Cannot::NothingThere)?)?;
        let seen = thing.now()?;
        Ok((process, thing, seen))
    }

    pub fn says(&self, click: Option<u64>, said: Said) {
        let mut desk = held(&self.desk);
        let is_for = |pending: &Pending| {
            let hears = said == Said::No || matches!(pending.phase, Phase::Armed { .. });
            hears && click.is_none_or(|click| click == pending.click)
        };
        if desk.pending.as_ref().is_some_and(is_for) && desk.said != Some(Said::No) {
            desk.said = Some(said);
        }
    }

    pub fn tick(&self) -> bool {
        let on_show = self.shows.on_show();
        let has_keys = *held(&self.has_keys);
        let now = self.things.now_ms();
        let mut told = None;
        let (is_agreed, wants_keys) = {
            let mut desk = held(&self.desk);
            let desk = &mut *desk;
            if let Some(pending) = &mut desk.pending {
                let is_waiting = !pending.is_agreed();
                let said = is_waiting.then(|| desk.said.take()).flatten();
                let shown = on_show.filter(|shown| shown.click == pending.click);
                let mut over = is_waiting
                    .then(|| pending.why_over(on_show, self.turns.as_ref(), now))
                    .flatten();
                if let (None, Some(OnShow { is_attended, .. })) = (over, shown) {
                    if !pending.was_shown {
                        pending.was_shown = true;
                        pending.quiet = (self.things.presses(), now);
                    }
                    let things = self.things.as_ref();
                    over = pending.step(said, is_attended, things, has_keys == Some(true), now);
                    let count = pending.count(has_keys);
                    if count != pending.counted {
                        pending.counted = count;
                        told = Some((pending.click, count));
                    }
                }
                if let Some(cannot) = over {
                    self.end(desk, End::Refused(cannot));
                }
            }
            let pending = desk.pending.as_ref();
            let is_agreed =
                |pending: &Pending| matches!(pending.phase, Phase::Agreed(By::Time | By::Person));
            (
                pending.is_some_and(is_agreed),
                pending.is_some_and(Pending::wants_keys),
            )
        };
        if let Some((click, count)) = told {
            self.shows.count(click, count);
        }
        self.settle_keys(wants_keys);
        is_agreed
    }

    fn settle_keys(&self, wants: bool) {
        let mut has = held(&self.has_keys);
        if wants && has.is_none() {
            *has = Some(self.things.take_answer_keys());
        } else if !wants && has.take() == Some(true) {
            self.things.give_back_answer_keys();
        }
    }

    pub fn press(&self) {
        let (thing, before, by) = {
            let mut desk = held(&self.desk);
            let Some(pending) = &mut desk.pending else {
                return;
            };
            let Phase::Agreed(by) = pending.phase else {
                return;
            };
            pending.phase = Phase::Looking;
            (pending.thing.clone(), pending.seen.clone(), by)
        };
        let ready = || {
            let seen = thing.now();
            let on_show = self.shows.on_show();
            let mut desk = held(&self.desk);
            let has_said_no = said_no(&desk);
            let pending = desk.pending.as_mut().ok_or(Cannot::Over)?;
            if has_said_no {
                return Err(Cannot::Stopped);
            }
            let now = self.things.now_ms();
            let why_not = pending
                .why_over(on_show, self.turns.as_ref(), now)
                .or_else(|| pending.why_disturbed(on_show, self.things.presses()));
            if let Some(cannot) = why_not {
                Err(cannot)
            } else if self.things.keys_held() {
                Err(Cannot::KeysHeld)
            } else if !seen?.is_as(&before) {
                Err(Cannot::Moved)
            } else {
                pending.phase = Phase::Pressing;
                Ok(())
            }
        };
        let mut ended = match ready() {
            Err(cannot) => End::Refused(cannot),
            Ok(()) => match thing.press() {
                Press::Taken => End::Clicked(by),
                Press::Refused => End::Refused(Cannot::AppSilent),
                Press::Unsure => End::Unsure(by),
            },
        };
        let mut desk = held(&self.desk);
        if matches!(ended, End::Refused(_)) && said_no(&desk) {
            ended = End::Refused(Cannot::Stopped);
        }
        self.end(&mut desk, ended);
    }

    fn end(&self, desk: &mut Desk, ended: End) {
        let Some(pending) = desk.pending.take() else {
            return;
        };
        if !matches!(ended, End::Refused(cannot) if cannot != Cannot::Stopped) {
            self.turns.no_more_clicks(&pending.turn);
        }
        let _ = pending.tell.send(ended);
    }
}
