use std::sync::{Arc, Mutex, MutexGuard};

use serde::{Deserialize, Serialize};

use super::domain::{
    is_any_on_panel, is_as_seen, is_on_panel, parts_of, place, safe_area, screen_of, spot_on, Ink,
    Marked, Place, Point, Rect, Screen, Sight, Size,
};
use crate::clicking::application::{Count, OnShow, Shows};

pub const LEAVING_TICKS: u8 = 5;
pub const KEYS_TICKS: u32 = 15_000;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Choice {
    pub label: String,
    pub means: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum Face {
    Line {
        text: String,
        copy: Option<String>,
        choices: Vec<Choice>,
        picked: Option<String>,
        is_writing: bool,
        drawing: Option<serde_json::Value>,
        trips: Option<serde_json::Value>,
        step: u32,
        guess: Option<u32>,
        reply: Option<Reply>,
    },
    Question {
        question: String,
        choices: Vec<Choice>,
        picked: Option<String>,
        is_failed: bool,
    },
    Click {
        click: u64,
        app: String,
        name: String,
        reason: String,
        counts: bool,
        #[serde(default, skip_deserializing)]
        count: Count,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ReplyPhase {
    Waiting,
    Open,
    Sending,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Reply {
    pub is_tried: bool,
    pub phase: ReplyPhase,
    pub is_failed: bool,
    pub longest: u32,
}

impl Card {
    fn pointer(&self) -> Option<Point> {
        let is_click = matches!(self.face, Face::Click { .. });
        self.at.filter(|_| !is_click)
    }

    fn is_about(&self) -> Vec<Point> {
        let marks = self.marks.iter().flat_map(Mark::is_about);
        marks.chain(self.pointer()).collect()
    }

    fn ink(&self) -> Vec<Ink> {
        let marks = self.marks.iter().flat_map(Mark::ink);
        marks.chain(self.pointer().map(Ink::Spot)).collect()
    }

    fn takes_words(&self) -> bool {
        matches!(
            self.face,
            Face::Line {
                reply: Some(Reply {
                    phase: ReplyPhase::Open,
                    ..
                }),
                ..
            }
        )
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum MarkKind {
    Circle,
    Box,
    Underline,
    Arrow,
    Bracket,
    Line,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Mark {
    pub kind: MarkKind,
    pub from: Point,
    pub to: Point,
    pub label: Option<String>,
    pub path: Vec<Point>,
    pub color: Option<String>,
}

impl Mark {
    pub fn ink(&self) -> Vec<Ink> {
        let Self { kind, from, to, .. } = *self;
        let ink = match kind {
            MarkKind::Circle => Ink::Round(from, to),
            MarkKind::Box => Ink::Sides(from, to),
            MarkKind::Arrow => Ink::Arrow(from, to),
            MarkKind::Underline => Ink::Underline(from, to),
            MarkKind::Bracket => Ink::Bracket(from, to),
            MarkKind::Line => {
                let pieces = self.path.windows(2);
                return pieces.map(|piece| Ink::Piece(piece[0], piece[1])).collect();
            }
        };
        vec![ink]
    }

    fn is_about(&self) -> Vec<Point> {
        let Self { kind, from, to, .. } = self;
        match kind {
            MarkKind::Line => self.path.clone(),
            MarkKind::Arrow => vec![*to],
            _ => vec![Point {
                x: (from.x + to.x) / 2.0,
                y: (from.y + to.y) / 2.0,
            }],
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Card {
    pub number: u64,
    pub turn: String,
    pub near: Point,
    pub at: Option<Point>,
    pub marks: Vec<Mark>,
    pub face: Face,
    #[serde(default, rename = "textSize", skip_deserializing)]
    pub text_size: u32,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum Told {
    Closed { number: u64 },
    Picked { number: u64, label: String },
    Attended { number: u64, is_attended: bool },
    Replied { number: u64, text: String },
    Stepped { number: u64, to: StepTo },
    Guessed { number: u64, at: u32 },
    MovedOn { number: u64 },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Drawn {
    Shown,
    Moved,
    OnPanel,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum StepTo {
    Next,
    Back,
}

#[derive(Deserialize)]
pub struct Sizes {
    pub card: Size,
    pub labels: Vec<Option<Size>>,
}

pub trait Surface: Send + Sync {
    fn screens(&self) -> Vec<Screen>;
    fn text_size(&self) -> u32;
    fn mouse(&self) -> Option<Point>;
    fn is_pressed(&self) -> bool;
    fn pictured(&self, turn: &str) -> Vec<Sight>;
    fn sight(&self) -> Sight;
    fn draw(&self, card: Option<&Card>);
    fn put(&self, window: Rect);
    fn show(&self);
    fn hide(&self);
    fn take_clicks(&self, takes: bool);
    fn take_keys(&self);
    fn has_keys(&self) -> bool;
    fn give_back_keys(&self);
    fn mouse_at(&self, at: Option<Point>);
    fn tell_panel(&self, told: Told);
    fn copy(&self, words: &str) -> bool;
}

#[derive(Default)]
struct Desk {
    card: Option<Card>,
    pictured: Vec<Sight>,
    screen: Option<Screen>,
    beside: Option<Point>,
    place: Option<Place>,
    is_over: bool,
    stays_at: Option<Point>,
    is_pressed: bool,
    is_held: bool,
    is_asking: bool,
    is_attended: bool,
    keys_for: Option<u32>,
    is_up: bool,
    takes_clicks: bool,
    leaving: u8,
}

pub struct Cards {
    surface: Arc<dyn Surface>,
    desk: Mutex<Desk>,
}

impl Cards {
    pub fn new(surface: Arc<dyn Surface>) -> Self {
        Self {
            surface,
            desk: Mutex::default(),
        }
    }

    fn desk(&self) -> MutexGuard<'_, Desk> {
        self.desk.lock().unwrap_or_else(|held| held.into_inner())
    }

    pub fn may_take_clicks(&self) {
        self.desk().takes_clicks = true;
    }

    pub fn takes_clicks(&self) -> bool {
        self.desk().takes_clicks
    }

    pub fn show(&self, mut card: Card) -> Drawn {
        let screen = if card.is_about().is_empty() {
            None
        } else {
            screen_of(&self.surface.screens(), card.near)
        };
        let mut desk = self.desk();
        let is_same = desk
            .card
            .as_ref()
            .is_some_and(|shown| shown.number == card.number);
        let shown = desk.card.as_ref().filter(|_| is_same);
        card.text_size = shown.map_or_else(|| self.surface.text_size(), |shown| shown.text_size);
        if let Face::Click { counts, count, .. } = &mut card.face {
            *count = match &desk.card {
                Some(Card {
                    face: Face::Click { count, .. },
                    ..
                }) if is_same => *count,
                _ => Count::first(*counts),
            };
        }
        if !is_same {
            self.off(&mut desk);
            desk.place = None;
            desk.pictured = self.surface.pictured(&card.turn);
            desk.beside = None;
        }
        desk.beside = card.at.or(desk.beside);
        desk.screen = screen;
        if !card.takes_words() {
            self.give_back_keys(&mut desk);
        }
        desk.leaving = 0;
        let drawn = self.pointing_left(&mut card, &desk.pictured, desk.screen, &[]);
        self.surface.draw(Some(&card));
        desk.card = Some(card);
        drawn
    }

    fn pointing_left(
        &self,
        card: &mut Card,
        pictured: &[Sight],
        screen: Option<Screen>,
        beside_ink: &[Rect],
    ) -> Drawn {
        let spots = card.is_about();
        if spots.is_empty() {
            return Drawn::Shown;
        }
        let drawn = screen.map_or(Drawn::Moved, |screen| {
            let now = self.surface.sight();
            let panel = now.panel();
            if is_on_panel(&card.ink(), screen, panel) || is_any_on_panel(beside_ink, panel) {
                Drawn::OnPanel
            } else if is_as_seen(pictured, &now, screen, &spots) {
                Drawn::Shown
            } else {
                Drawn::Moved
            }
        });
        if drawn == Drawn::Shown {
            return drawn;
        }
        card.marks.clear();
        card.at = card.at.filter(|_| card.pointer().is_none());
        let number = card.number;
        self.surface.tell_panel(Told::MovedOn { number });
        drawn
    }

    pub fn text_resized(&self) {
        let size = self.surface.text_size();
        let desk = &mut *self.desk();
        if let Some(card) = desk.card.as_mut().filter(|card| card.text_size != size) {
            desk.stays_at = self.surface.mouse().filter(|_| desk.is_over);
            card.text_size = size;
            self.surface.draw(Some(card));
        }
    }

    pub fn shown(&self) -> Option<Card> {
        self.desk().card.clone()
    }

    pub fn sized(&self, number: u64, sizes: &Sizes) -> Option<Place> {
        let screens = self.surface.screens();
        let mut desk = self.desk();
        let card = desk.card.as_ref().filter(|card| card.number == number)?;
        let labels = sizes.labels.iter().copied().chain(std::iter::repeat(None));
        let marks: Vec<Marked> = card
            .marks
            .iter()
            .zip(labels)
            .map(|(mark, label)| Marked {
                from: mark.from,
                to: mark.to,
                is_underline: mark.kind == MarkKind::Underline,
                label,
            })
            .collect();
        let panel = self.surface.sight().panel();
        let beside = card.at.or(desk.beside);
        let mut place = place(
            &screens,
            card.near,
            beside,
            &marks,
            sizes.card,
            panel,
            desk.place.as_ref(),
        )?;
        let has_left = card.at.is_none() && place.tip.is_some();
        if has_left {
            place.beside_ink.pop();
        }
        let mouse = self.surface.mouse();
        let mouse = mouse.filter(|mouse| place.window.holds(*mouse));
        place.mouse = mouse.map(|mouse| place.within(mouse));
        desk.place = Some(place.clone());
        place.tip = place.tip.filter(|_| !has_left);
        self.surface.put(place.window);
        if !std::mem::replace(&mut desk.is_up, true) {
            self.surface.show();
        }
        Some(place)
    }

    pub fn safe(&self, turn: &str, near: Point) -> Option<(Point, Point)> {
        let screen = screen_of(&self.surface.screens(), near)?;
        let panel = self.surface.pictured(turn).last().and_then(Sight::panel);
        parts_of(safe_area(screen, panel)?, screen)
    }

    pub fn is_one_screen(&self, one: Point, other: Point) -> bool {
        let screens = self.surface.screens();
        let first = screen_of(&screens, one);
        first.is_some() && first == screen_of(&screens, other)
    }

    pub fn spot(&self, near: Point, at: Point) -> Option<Point> {
        spot_on(&self.surface.screens(), near, at)
    }

    pub fn click_on(&self, number: u64) -> Option<u64> {
        let desk = self.desk();
        match desk.card.as_ref()? {
            Card {
                number: shown,
                face: Face::Click { click, .. },
                ..
            } if *shown == number => Some(*click),
            _ => None,
        }
    }

    pub fn hide(&self) {
        let mut desk = self.desk();
        if desk.card.take().is_none() {
            return;
        }
        self.off(&mut desk);
        self.surface.draw(None);
        desk.place = None;
        if desk.is_up {
            desk.leaving = LEAVING_TICKS;
        }
    }

    pub fn page_reloading(&self) {
        let mut desk = self.desk();
        if let (Some(Card { number, .. }), true) = (&desk.card, desk.is_attended) {
            let (number, is_attended) = (*number, false);
            self.surface.tell_panel(Told::Attended {
                number,
                is_attended,
            });
        }
        self.off(&mut desk);
        desk.place = None;
        self.take_down(&mut desk);
    }

    pub fn close(&self, number: u64) {
        self.surface.tell_panel(Told::Closed { number });
    }

    pub fn pick(&self, number: u64, label: String) {
        self.surface.tell_panel(Told::Picked { number, label });
    }

    pub fn step(&self, number: u64, to: StepTo) {
        self.surface.tell_panel(Told::Stepped { number, to });
    }

    pub fn guess(&self, number: u64, at: u32) {
        self.surface.tell_panel(Told::Guessed { number, at });
    }

    pub fn reply(&self, number: u64, text: String) {
        self.surface.tell_panel(Told::Replied { number, text });
    }

    pub fn asking(&self, is_asking: bool) {
        self.desk().is_asking = is_asking;
    }

    pub fn take_keys(&self, number: u64) -> bool {
        let mut desk = self.desk();
        let takes = desk.takes_clicks
            && desk.leaving == 0
            && desk
                .card
                .as_ref()
                .is_some_and(|card| card.number == number && card.takes_words());
        if takes {
            desk.keys_for.get_or_insert(0);
            self.surface.take_keys();
        }
        takes
    }

    fn give_back_keys(&self, desk: &mut Desk) {
        if desk.keys_for.take().is_some() {
            self.surface.give_back_keys();
        }
    }

    fn count_keys(&self, desk: &mut Desk) {
        let Some(ticks) = &mut desk.keys_for else {
            return;
        };
        *ticks += 1;
        let is_up = *ticks >= KEYS_TICKS;
        if is_up || !self.surface.has_keys() {
            self.give_back_keys(desk);
        }
        if let (true, Some(Card { number, .. })) = (is_up, &desk.card) {
            let number = *number;
            self.surface.tell_panel(Told::Closed { number });
        }
    }

    pub fn copy(&self, number: u64) -> Result<(), String> {
        let words = match self.shown() {
            Some(Card {
                number: shown,
                face: Face::Line {
                    copy: Some(words), ..
                },
                ..
            }) if shown == number => words,
            _ => return Err("there is nothing to copy on this card".into()),
        };
        if self.surface.copy(&words) {
            Ok(())
        } else {
            Err("macOS did not take the words to copy".into())
        }
    }

    fn off(&self, desk: &mut Desk) {
        self.give_back_keys(desk);
        desk.is_held = false;
        desk.is_attended = false;
        desk.stays_at = None;
        if std::mem::take(&mut desk.is_over) {
            self.surface.take_clicks(false);
            self.surface.mouse_at(None);
        }
    }

    fn take_down(&self, desk: &mut Desk) {
        desk.leaving = 0;
        if std::mem::take(&mut desk.is_up) {
            self.surface.hide();
        }
    }

    pub fn needs_ticks(&self) -> bool {
        let desk = self.desk();
        desk.card.is_some() || desk.leaving > 0
    }

    pub fn tick(&self) {
        let mut desk = self.desk();
        if desk.leaving > 0 {
            desk.leaving -= 1;
            if desk.leaving == 0 {
                self.take_down(&mut desk);
            }
            return;
        }
        self.count_keys(&mut desk);
        let Desk {
            card,
            pictured,
            screen,
            place,
            ..
        } = &mut *desk;
        let beside_ink = place.as_ref().map_or(&[][..], |place| &place.beside_ink);
        if let Some(card) = card {
            if self.pointing_left(card, pictured, *screen, beside_ink) != Drawn::Shown {
                self.surface.draw(Some(card));
            }
        }
        let (Some(card), Some(place)) = (&desk.card, &desk.place) else {
            return;
        };
        let number = card.number;
        let mouse = self.surface.mouse();
        let is_pressed = self.surface.is_pressed();
        let began_here = desk.is_over && !desk.is_pressed;
        let is_held = is_pressed && (desk.is_held || began_here);
        let stays_at = desk
            .stays_at
            .filter(|at| mouse.is_some_and(|mouse| at.is_near(mouse)));
        let over = mouse.filter(|mouse| is_held || stays_at.is_some() || place.is_over(*mouse));
        let at = over.map(|mouse| place.within(mouse));
        let is_over = at.is_some();
        if is_over || desk.is_over {
            self.surface.mouse_at(at);
        }
        (desk.is_pressed, desk.is_held, desk.stays_at) = (is_pressed, is_held, stays_at);
        let is_attended = is_over || desk.is_asking || desk.keys_for.is_some();
        if is_attended != desk.is_attended {
            desk.is_attended = is_attended;
            self.surface.tell_panel(Told::Attended {
                number,
                is_attended,
            });
        }
        if is_over != desk.is_over {
            desk.is_over = is_over;
            if desk.takes_clicks {
                self.surface.take_clicks(is_over);
            }
        }
    }
}

impl Shows for Cards {
    fn on_show(&self) -> Option<OnShow> {
        let desk = self.desk();
        let Face::Click { click, .. } = desk.card.as_ref()?.face else {
            return None;
        };
        desk.place.as_ref()?;
        Some(OnShow {
            click,
            is_attended: desk.is_attended || desk.is_asking,
        })
    }

    fn count(&self, for_click: u64, now: Count) {
        let mut desk = self.desk();
        let Some(card) = &mut desk.card else {
            return;
        };
        if let Face::Click { click, count, .. } = &mut card.face {
            if *click == for_click {
                *count = now;
                self.surface.draw(Some(card));
            }
        }
    }
}
