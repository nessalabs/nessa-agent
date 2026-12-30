use std::sync::{Arc, Mutex, MutexGuard};

use serde::{Deserialize, Serialize};

use super::domain::{place, Place, Point, Rect, Screen, Size};

pub const LEAVING_TICKS: u8 = 5;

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
    },
    Question {
        question: String,
        choices: Vec<Choice>,
        picked: Option<String>,
        is_failed: bool,
    },
}

#[derive(Clone, Debug, PartialEq)]
pub struct Card {
    pub number: u64,
    pub near: Point,
    pub at: Option<Point>,
    pub face: Face,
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
    Mouse { number: u64, is_over: bool },
}

pub trait Surface: Send + Sync {
    fn screens(&self) -> Vec<Screen>;
    fn mouse(&self) -> Option<Point>;
    fn draw(&self, card: Option<&Card>);
    fn put(&self, window: Rect);
    fn show(&self);
    fn hide(&self);
    fn take_clicks(&self, takes: bool);
    fn mouse_at(&self, at: Option<Point>);
    fn tell_panel(&self, told: Told);
    fn copy(&self, words: &str) -> bool;
}

#[derive(Default)]
struct Desk {
    card: Option<Card>,
    place: Option<Place>,
    is_over: bool,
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

    pub fn show(&self, card: Card) {
        let mut desk = self.desk();
        let is_same = desk
            .card
            .as_ref()
            .is_some_and(|shown| shown.number == card.number);
        if !is_same {
            self.off(&mut desk);
            desk.place = None;
        }
        desk.leaving = 0;
        self.surface.draw(Some(&card));
        desk.card = Some(card);
    }

    pub fn shown(&self) -> Option<Card> {
        self.desk().card.clone()
    }

    pub fn sized(&self, number: u64, size: Size) -> Option<Place> {
        let screens = self.surface.screens();
        let mut desk = self.desk();
        let card = desk.card.as_ref().filter(|card| card.number == number)?;
        let place = place(&screens, card.near, card.at, size)?;
        desk.place = Some(place);
        self.surface.put(place.window);
        if !std::mem::replace(&mut desk.is_up, true) {
            self.surface.show();
        }
        Some(place)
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
        if let (Some(Card { number, .. }), true) = (&desk.card, desk.is_over) {
            let (number, is_over) = (*number, false);
            self.surface.tell_panel(Told::Mouse { number, is_over });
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
        let (Some(card), Some(place)) = (&desk.card, &desk.place) else {
            return;
        };
        let number = card.number;
        let mouse = self.surface.mouse();
        let over = mouse.filter(|mouse| place.is_over(*mouse));
        let at = over.map(|mouse| place.within(mouse));
        let is_over = at.is_some();
        if is_over || desk.is_over {
            self.surface.mouse_at(at);
        }
        if is_over != desk.is_over {
            desk.is_over = is_over;
            if desk.takes_clicks {
                self.surface.take_clicks(is_over);
            }
            self.surface.tell_panel(Told::Mouse { number, is_over });
        }
    }
}
