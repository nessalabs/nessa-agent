use std::collections::VecDeque;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};

use super::domain::{shown, spot, words, Cannot, Look, Shown};
use crate::card::domain::Sight;
use crate::clicking::application::Turns;
use crate::clicking::domain::Kind;

pub const SHOW_MS: u64 = 10_000;
pub const FIND_MS: u64 = 3_000;
pub const MAX_WAITING: usize = 4;
pub const LATE_MS: u64 = 4_000;
const KEPT_TURNS: usize = 16;

pub struct Now {
    pub look: Look,
    pub has_keyboard: bool,
    pub keys_held: bool,
    pub reads_secret: bool,
    pub copies: u64,
}

pub type Copied = Vec<Vec<(String, Vec<u8>)>>;

const PLAIN_TEXT: &str = "public.utf8-plain-text";

pub trait FieldFinder: Send + Sync {
    fn held(&self, ask: u64);
    fn let_go(&self);
}

pub trait Field: Send + Sync {
    fn now(&self) -> Result<Now, Cannot>;
    fn select(&self, look: &Look, spot: std::ops::Range<usize>);
}

#[derive(Clone)]
pub struct Front {
    pub app: String,
    pub process: i32,
    pub field: Result<Arc<dyn Field>, Cannot>,
}

pub trait Mac: Send + Sync {
    fn front(&self) -> Option<Front>;
    fn seen_app(&self) -> Option<String>;
    fn sight(&self) -> Sight;
    fn front_process(&self) -> Option<i32>;
    fn runs(&self, process: i32) -> bool;
    fn presses(&self) -> u32;
    fn copies(&self) -> u64;
    fn copied(&self) -> Result<Copied, Cannot>;
    fn copy(&self, words: &str) -> u64;
    fn put_back(&self, copied: Copied);
    fn copy_for_person(&self, words: &str) -> bool;
    fn paste(&self) -> bool;
    fn tick(&self);
    fn now_ms(&self) -> u64;
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Reading {
    pub number: u64,
    pub app: String,
    pub look: Look,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Request {
    pub text: String,
    pub reading: u64,
    pub replace: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Typed {
    Done(Reading),
    Refused(Cannot),
    Unsure,
}

struct Turn {
    id: String,
    front: Option<Front>,
    pictured: Vec<Sight>,
    latest: Option<(u64, Look)>,
    strictest: Kind,
    has_clicked: bool,
}

impl Turn {
    fn new(id: &str, front: Option<Front>, pictured: Vec<Sight>) -> Self {
        Self {
            id: id.to_owned(),
            front,
            pictured,
            latest: None,
            strictest: Kind::Asked,
            has_clicked: false,
        }
    }
}

struct Asked {
    ask: u64,
    front: Option<Front>,
    sight: Sight,
}

struct Stuck {
    process: i32,
    field: Arc<dyn Field>,
    before: Look,
    spot: std::ops::Range<usize>,
    words: String,
    last: String,
    presses: u32,
}

#[derive(Default)]
struct Desk {
    asks: VecDeque<Asked>,
    turns: VecDeque<Turn>,
    stuck: Vec<Stuck>,
    readings: u64,
}

struct Borrowed {
    copied: Copied,
    copies: u64,
}

pub struct Fields {
    mac: Arc<dyn Mac>,
    desk: Mutex<Desk>,
    one_at_a_time: Mutex<()>,
    waiting: AtomicUsize,
    borrowed: Mutex<Option<Borrowed>>,
}

fn held<T>(lock: &Mutex<T>) -> MutexGuard<'_, T> {
    lock.lock().unwrap_or_else(|held| held.into_inner())
}

fn keep<T>(kept: &mut VecDeque<T>, new: T) {
    while kept.len() >= KEPT_TURNS {
        kept.pop_front();
    }
    kept.push_back(new);
}

struct InLine<'a>(&'a AtomicUsize);

impl Drop for InLine<'_> {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::SeqCst);
    }
}

impl Fields {
    pub fn new(mac: Arc<dyn Mac>) -> Self {
        Self {
            mac,
            desk: Mutex::default(),
            one_at_a_time: Mutex::default(),
            waiting: AtomicUsize::new(0),
            borrowed: Mutex::default(),
        }
    }

    pub fn presses(&self) -> u32 {
        self.mac.presses()
    }

    pub fn find(&self, ask: u64, presses: u32, still_held: &dyn Fn() -> bool) {
        let sight = Sight {
            shows_panel: false,
            ..self.mac.sight()
        };
        let mut first = self.mac.front();
        let has_moved = self.mac.presses() != presses;
        if let Some(front) = first.as_mut().filter(|_| has_moved) {
            front.field = Err(Cannot::NoField);
        }
        let process = first.as_ref().map(|front| front.process);
        let found = first.as_ref().is_some_and(|front| front.field.is_ok());
        let asked = Asked {
            ask,
            front: first,
            sight,
        };
        keep(&mut held(&self.desk).asks, asked);
        if found || has_moved {
            return;
        }
        let until = self.mac.now_ms() + FIND_MS;
        while self.mac.now_ms() < until {
            self.mac.tick();
            if !still_held() {
                return;
            }
            let front = self.mac.front();
            if front.as_ref().map(|front| front.process) != process || self.mac.presses() != presses
            {
                return;
            }
            let Some(front) = front.filter(|front| front.field.is_ok()) else {
                continue;
            };
            let mut desk = held(&self.desk);
            if let Some(asked) = desk.asks.iter_mut().find(|asked| asked.ask == ask) {
                asked.front = Some(front);
            }
            return;
        }
    }

    pub fn forget(&self, ask: u64) {
        held(&self.desk).asks.retain(|asked| asked.ask != ask);
    }

    pub fn of(&self, ask: u64) -> Option<String> {
        let desk = held(&self.desk);
        let front = desk.asks.iter().find(|asked| asked.ask == ask)?;
        let front = front.front.as_ref()?;
        Some(front.app.clone())
    }

    pub fn begin(&self, ask: u64, turn: &str) {
        let mut desk = held(&self.desk);
        let Some(at) = desk.asks.iter().position(|asked| asked.ask == ask) else {
            return;
        };
        let Some(Asked {
            front: Some(front),
            sight,
            ..
        }) = desk.asks.remove(at)
        else {
            return;
        };
        desk.turns.retain(|each| each.id != turn);
        keep(&mut desk.turns, Turn::new(turn, Some(front), vec![sight]));
    }

    pub fn open(&self, turn: &str) -> Option<String> {
        let app = self.mac.seen_app()?;
        let mut desk = held(&self.desk);
        desk.turns.retain(|each| each.id != turn);
        keep(&mut desk.turns, Turn::new(turn, None, Vec::new()));
        Some(app)
    }

    pub fn looks(&self, turn: &str) -> Result<Sight, Cannot> {
        let sight = self.mac.sight();
        self.runs(turn).then_some(sight).ok_or(Cannot::Over)
    }

    pub fn saw(&self, turn: &str, before: Sight, after: Sight) {
        let mut desk = held(&self.desk);
        if let Some(turn) = desk.turns.iter_mut().find(|each| each.id == turn) {
            turn.pictured = vec![before, after];
        }
    }

    pub fn pictured(&self, turn: &str) -> Vec<Sight> {
        let desk = held(&self.desk);
        let turn = desk.turns.iter().find(|each| each.id == turn);
        turn.map(|turn| turn.pictured.clone()).unwrap_or_default()
    }

    pub fn sight(&self) -> Sight {
        self.mac.sight()
    }

    pub fn carry(&self, from: &str, to: &str) {
        let mut desk = held(&self.desk);
        if from != to && desk.turns.iter().any(|each| each.id == from) {
            desk.turns.retain(|each| each.id != to);
        }
        if let Some(turn) = desk.turns.iter_mut().find(|each| each.id == from) {
            turn.id = to.to_owned();
            turn.latest = None;
        }
    }

    pub fn all_over(&self) {
        held(&self.desk).turns.clear();
    }

    pub fn over(&self, turn: &str) {
        held(&self.desk).turns.retain(|each| each.id != turn);
    }

    fn front_of(&self, turn: &str) -> Result<Front, Cannot> {
        let desk = held(&self.desk);
        let turn = desk.turns.iter().find(|each| each.id == turn);
        turn.and_then(|turn| turn.front.clone()).ok_or(Cannot::Over)
    }

    pub fn process_of(&self, turn: &str) -> Option<i32> {
        self.front_of(turn).ok().map(|front| front.process)
    }

    pub fn is_in_front(&self, process: i32) -> bool {
        self.mac.front_process() == Some(process)
    }

    fn runs(&self, turn: &str) -> bool {
        held(&self.desk).turns.iter().any(|each| each.id == turn)
    }

    fn in_turn<T>(&self, act: impl FnOnce() -> T) -> Result<T, Cannot> {
        let line = InLine(&self.waiting);
        let before = self.waiting.fetch_add(1, Ordering::SeqCst);
        if before > MAX_WAITING {
            return Err(Cannot::Busy);
        }
        let asked_at = self.mac.now_ms();
        let _place = held(&self.one_at_a_time);
        if self.mac.now_ms().saturating_sub(asked_at) > LATE_MS {
            return Err(Cannot::Busy);
        }
        let done = act();
        drop(line);
        Ok(done)
    }

    pub fn read(&self, turn: &str) -> Result<Reading, Cannot> {
        self.in_turn(|| {
            let front = self.front_of(turn)?;
            let now = front.field.clone()?.now()?;
            if now.reads_secret {
                return Err(Cannot::Private);
            }
            self.reading(turn, &front, now.look).ok_or(Cannot::Over)
        })?
    }

    fn reading(&self, turn: &str, front: &Front, look: Look) -> Option<Reading> {
        let mut desk = held(&self.desk);
        desk.readings += 1;
        let number = desk.readings;
        let turn = desk.turns.iter_mut().find(|each| each.id == turn)?;
        turn.latest = Some((number, look.clone()));
        Some(Reading {
            number,
            app: front.app.clone(),
            look,
        })
    }

    fn forget_reading(&self, turn: &str) {
        let mut desk = held(&self.desk);
        if let Some(turn) = desk.turns.iter_mut().find(|each| each.id == turn) {
            turn.latest = None;
        }
    }

    pub fn type_in(&self, turn: &str, request: &Request) -> Typed {
        match self.in_turn(|| self.type_now(turn, request)) {
            Ok(Ok(typed)) => typed,
            Ok(Err(cannot)) | Err(cannot) => Typed::Refused(cannot),
        }
    }

    fn type_now(&self, turn: &str, request: &Request) -> Result<Typed, Cannot> {
        let front = self.front_of(turn)?;
        let field = front.field.clone()?;
        let before = {
            let desk = held(&self.desk);
            let turn = desk.turns.iter().find(|each| each.id == turn);
            turn.and_then(|turn| turn.latest.clone())
                .filter(|(number, _)| *number == request.reading)
                .map(|(_, look)| look)
                .ok_or(Cannot::ReadFirst)?
        };
        let words = words(&request.text, before.lines)?;
        let spot = spot(&before, &words, request.replace.as_deref())?;
        if before.text[spot.clone()] == words {
            return Err(Cannot::AlreadyThere);
        }
        if self.is_stuck(front.process) {
            return Err(Cannot::AppStuck);
        }
        let now = field.now()?;
        self.still_right(turn, &now)?;
        if now.look != before {
            return Err(Cannot::Changed);
        }
        let copies = self.borrow(&words, now.copies)?;
        if spot != before.selected {
            let as_read = field.now().and_then(|now| {
                self.still_right(turn, &now)?;
                let is_same = now.copies == copies && now.look == before;
                is_same.then_some(()).ok_or(Cannot::Changed)
            });
            if let Err(cannot) = as_read {
                self.give_back();
                return Err(cannot);
            }
            field.select(&before, spot.clone());
        }
        let ready = field.now().and_then(|now| {
            self.still_right(turn, &now)?;
            if now.copies != copies || now.look.text != before.text {
                return Err(Cannot::Changed);
            }
            if now.look.selected != spot {
                return Err(Cannot::NotSelected);
            }
            Ok(())
        });
        let ready = ready.and_then(|()| self.mac.paste().then_some(()).ok_or(Cannot::AppSilent));
        if let Err(cannot) = ready {
            self.give_back();
            return Ok(self.gave_up(turn, field.as_ref(), &before, &spot, cannot));
        }
        self.forget_reading(turn);
        let (shows, last, presses) = self.wait_for_words(field.as_ref(), &before, &spot, &words);
        self.give_back();
        Ok(match shows {
            Shown::Words => match self.reading(turn, &front, last) {
                Some(reading) => Typed::Done(reading),
                None => Typed::Unsure,
            },
            Shown::NotYet => {
                held(&self.desk).stuck.push(Stuck {
                    process: front.process,
                    field,
                    before,
                    spot,
                    words,
                    last: last.text,
                    presses,
                });
                Typed::Unsure
            }
            _ => Typed::Unsure,
        })
    }

    fn still_right(&self, turn: &str, now: &Now) -> Result<(), Cannot> {
        if !self.runs(turn) {
            Err(Cannot::Over)
        } else if now.reads_secret {
            Err(Cannot::Private)
        } else if !now.has_keyboard {
            Err(Cannot::OtherField)
        } else if now.keys_held {
            Err(Cannot::KeysHeld)
        } else {
            Ok(())
        }
    }

    fn gave_up(
        &self,
        turn: &str,
        field: &dyn Field,
        before: &Look,
        spot: &std::ops::Range<usize>,
        cannot: Cannot,
    ) -> Typed {
        let as_before = || {
            field
                .now()
                .ok()
                .map(|now| now.look)
                .filter(|look| look.text == before.text)
        };
        if *spot == before.selected {
            return Typed::Refused(cannot);
        }
        let mut is_as_before = as_before();
        if is_as_before
            .take_if(|look| look.selected == *spot)
            .is_some()
        {
            field.select(before, before.selected.clone());
            is_as_before = as_before();
        }
        if is_as_before.is_some() {
            return Typed::Refused(cannot);
        }
        self.forget_reading(turn);
        Typed::Unsure
    }

    fn wait_for_words(
        &self,
        field: &dyn Field,
        before: &Look,
        spot: &std::ops::Range<usize>,
        words: &str,
    ) -> (Shown, Look, u32) {
        self.mac.tick();
        let presses = self.mac.presses();
        let (mut shows, mut last) = (Shown::NotYet, before.clone());
        let until = self.mac.now_ms() + SHOW_MS;
        while self.mac.now_ms() < until {
            if let Ok(now) = field.now() {
                last = now.look;
                shows = shown(before, spot, words, &last.text);
                if matches!(shows, Shown::Words | Shown::WordsAndMore) {
                    break;
                }
            }
            self.mac.tick();
        }
        (shows, last, presses)
    }

    fn is_stuck(&self, process: i32) -> bool {
        let stuck = std::mem::take(&mut held(&self.desk).stuck);
        let still: Vec<_> = stuck
            .into_iter()
            .filter(|each| self.still_stuck(each))
            .collect();
        let is_stuck = still.iter().any(|each| each.process == process);
        held(&self.desk).stuck = still;
        is_stuck
    }

    fn still_stuck(&self, stuck: &Stuck) -> bool {
        if !self.mac.runs(stuck.process) {
            return false;
        }
        let Ok(now) = stuck.field.now() else {
            return true;
        };
        let text = &now.look.text;
        let wrote = *text != stuck.last && self.mac.presses() != stuck.presses;
        let shows = shown(&stuck.before, &stuck.spot, &stuck.words, text) != Shown::NotYet;
        !(wrote || shows)
    }

    fn borrow(&self, words: &str, copies: u64) -> Result<u64, Cannot> {
        let asked_at = self.mac.now_ms();
        let copied = self.mac.copied()?;
        if self.mac.now_ms().saturating_sub(asked_at) > LATE_MS {
            return Err(Cannot::ClipboardNotAllowed);
        }
        let mut borrowed = held(&self.borrowed);
        if self.mac.copies() != copies {
            return Err(Cannot::Changed);
        }
        let copies = self.mac.copy(words);
        *borrowed = Some(Borrowed { copied, copies });
        Ok(copies)
    }

    pub fn person_copies(&self, words: &str) -> bool {
        match held(&self.borrowed).as_mut() {
            Some(borrowed) if self.mac.copies() == borrowed.copies => {
                borrowed.copied = vec![vec![(PLAIN_TEXT.to_owned(), words.as_bytes().to_vec())]];
                true
            }
            _ => self.mac.copy_for_person(words),
        }
    }

    pub fn give_back(&self) {
        let mut borrowed = held(&self.borrowed);
        if let Some(Borrowed { copied, copies }) = borrowed.take() {
            if self.mac.copies() == copies {
                self.mac.put_back(copied);
            }
        }
    }
}

impl Turns for Fields {
    fn process_of(&self, turn: &str) -> Option<i32> {
        Self::process_of(self, turn)
    }

    fn is_in_front(&self, process: i32) -> bool {
        Self::is_in_front(self, process)
    }

    fn click_kind(&self, turn: &str, kind: Kind) -> Result<Kind, Cannot> {
        let mut desk = held(&self.desk);
        let turn = desk.turns.iter_mut().find(|each| each.id == turn);
        let turn = turn.ok_or(Cannot::Over)?;
        if turn.has_clicked {
            return Err(Cannot::NoMoreClicks);
        }
        turn.strictest = turn.strictest.max(kind);
        Ok(turn.strictest)
    }

    fn no_more_clicks(&self, turn: &str) {
        let mut desk = held(&self.desk);
        if let Some(turn) = desk.turns.iter_mut().find(|each| each.id == turn) {
            turn.has_clicked = true;
        }
    }
}
