use std::collections::VecDeque;
use std::future::Future;
use std::pin::Pin;
use std::sync::{Arc, Mutex, MutexGuard};

use futures_util::future::Shared;
use futures_util::FutureExt;

use crate::card::domain::Point;

use super::domain::{AskKeys, Chord, Modifiers, NoPicture, Told};
use crate::typing::application::FieldFinder;

pub const STUCK_TICKS: u32 = 1_000;

pub type Picture = Result<Arc<[u8]>, NoPicture>;
pub type Takes = Pin<Box<dyn Future<Output = Picture> + Send>>;

pub trait ScreenCamera: Send + Sync {
    fn may_take(&self) -> bool;
    fn pointer(&self) -> Option<Point>;
    fn take(&self, pointer: Option<Point>, of: PictureOf) -> Takes;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PictureOf {
    Everything,
    OtherApps,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BarTold {
    Held { id: u64, seen: bool },
    LetGo { id: u64 },
    Cancelled { id: u64 },
}

pub trait AskScreen: Send + Sync {
    fn show_bar(&self);
    fn hide_bar(&self);
    fn tell_bar(&self, told: BarTold);
    fn tell_panel(&self);
}

#[derive(Clone, Debug, PartialEq)]
pub struct Asked {
    pub id: u64,
    pub words: String,
    pub seen: bool,
    pub near: Point,
}

struct Open {
    id: u64,
    seen: bool,
    near: Point,
    picture: Shared<Takes>,
    let_go_for: Option<u32>,
}

struct Waiting {
    asked: Asked,
    picture: Shared<Takes>,
}

struct Desk {
    keys: AskKeys,
    chord: Chord,
    last: u64,
    open: Option<Open>,
    waiting: VecDeque<Waiting>,
}

enum Next {
    Begin,
    Tell(BarTold),
    Hide,
    Nothing,
}

fn drop_stuck(desk: &mut Desk) -> bool {
    let Some(ticks) = desk.open.as_mut().and_then(|open| open.let_go_for.as_mut()) else {
        return false;
    };
    *ticks += 1;
    let stuck = *ticks >= STUCK_TICKS;
    if stuck {
        desk.open = None;
    }
    stuck
}

pub struct Asks {
    screen: Arc<dyn AskScreen>,
    camera: Arc<dyn ScreenCamera>,
    finder: Arc<dyn FieldFinder>,
    desk: Mutex<Desk>,
}

impl Asks {
    pub fn new(
        screen: Arc<dyn AskScreen>,
        camera: Arc<dyn ScreenCamera>,
        finder: Arc<dyn FieldFinder>,
        keys: AskKeys,
    ) -> Self {
        Self {
            screen,
            camera,
            finder,
            desk: Mutex::new(Desk {
                keys,
                chord: Chord::default(),
                last: 0,
                open: None,
                waiting: VecDeque::new(),
            }),
        }
    }

    fn desk(&self) -> MutexGuard<'_, Desk> {
        self.desk.lock().unwrap_or_else(|held| held.into_inner())
    }

    pub fn use_keys(&self, keys: AskKeys) {
        let dropped = {
            let mut desk = self.desk();
            if desk.keys == keys {
                return;
            }
            desk.keys = keys;
            desk.chord = Chord::Spent;
            desk.open.take_if(|open| open.let_go_for.is_none())
        };
        if let Some(open) = dropped {
            self.screen.tell_bar(BarTold::Cancelled { id: open.id });
        }
    }

    pub fn keys(&self) -> AskKeys {
        self.desk().keys
    }

    pub fn is_busy(&self) -> bool {
        let desk = self.desk();
        desk.open.is_some() || !desk.waiting.is_empty()
    }

    pub fn is_open(&self) -> bool {
        self.desk().open.is_some()
    }

    pub fn down(&self, down: Modifiers, presses: u32) {
        let told = {
            let mut desk = self.desk();
            let keys = desk.keys.read(down, presses);
            let stuck = drop_stuck(&mut desk);
            let (chord, told) = desk.chord.next(keys, desk.open.is_none());
            desk.chord = chord;
            match told {
                Some(Told::Held) => Next::Begin,
                Some(Told::LetGo) => match &mut desk.open {
                    Some(open) => {
                        open.let_go_for = Some(0);
                        Next::Tell(BarTold::LetGo { id: open.id })
                    }
                    None => Next::Nothing,
                },
                Some(Told::Cancelled) => match desk.open.take() {
                    Some(open) => Next::Tell(BarTold::Cancelled { id: open.id }),
                    None => Next::Nothing,
                },
                None if stuck => Next::Hide,
                None => Next::Nothing,
            }
        };
        match told {
            Next::Begin => self.begin(),
            Next::Tell(told) => {
                self.finder.let_go();
                self.screen.tell_bar(told);
            }
            Next::Hide => self.hide(),
            Next::Nothing => {}
        }
    }

    pub fn pointer(&self) -> Point {
        self.camera.pointer().unwrap_or_default()
    }

    pub fn look(&self, near: Point) -> Takes {
        if self.camera.may_take() {
            self.camera.take(Some(near), PictureOf::Everything)
        } else {
            Box::pin(async { Err(NoPicture::NotAllowed) })
        }
    }

    fn begin(&self) {
        let seen = self.camera.may_take();
        let pointer = self.camera.pointer();
        let picture: Takes = if seen {
            self.camera.take(pointer, PictureOf::OtherApps)
        } else {
            Box::pin(async { Err(NoPicture::NotAllowed) })
        };
        let id = {
            let mut desk = self.desk();
            if !matches!(desk.chord, Chord::Held { .. }) {
                return;
            }
            desk.last += 1;
            desk.open = Some(Open {
                id: desk.last,
                seen,
                near: pointer.unwrap_or_default(),
                picture: picture.shared(),
                let_go_for: None,
            });
            desk.last
        };
        self.finder.held(id);
        self.screen.tell_bar(BarTold::Held { id, seen });
        self.screen.show_bar();
        let is_dropped = self.desk().open.as_ref().is_none_or(|open| open.id != id);
        if is_dropped {
            self.screen.tell_bar(BarTold::Cancelled { id });
        }
    }

    fn hide(&self) {
        self.screen.hide_bar();
        let is_open = self.desk().open.is_some();
        if is_open {
            self.screen.show_bar();
        }
    }

    pub fn said(&self, id: u64, words: &str) -> bool {
        let words = words.trim();
        {
            let mut desk = self.desk();
            let Some(open) = desk.open.take_if(|open| open.id == id) else {
                return false;
            };
            if words.is_empty() {
                return true;
            }
            desk.waiting.push_back(Waiting {
                asked: Asked {
                    id,
                    words: words.to_owned(),
                    seen: open.seen,
                    near: open.near,
                },
                picture: open.picture,
            });
        }
        self.screen.tell_panel();
        true
    }

    pub fn bar_done(&self) {
        let is_open = self.desk().open.is_some();
        if !is_open {
            self.hide();
        }
    }

    pub fn bar_reloading(&self) {
        self.desk().open = None;
        self.hide();
    }

    pub fn next(&self) -> Option<Asked> {
        self.desk()
            .waiting
            .front()
            .map(|waiting| waiting.asked.clone())
    }

    pub async fn picture(&self, id: u64) -> Picture {
        let picture = self
            .desk()
            .waiting
            .iter()
            .find(|waiting| waiting.asked.id == id)
            .map(|waiting| waiting.picture.clone());
        match picture {
            Some(picture) => picture.await,
            None => Err(NoPicture::Failed),
        }
    }

    pub fn is_waiting(&self, id: u64) -> bool {
        self.desk()
            .waiting
            .iter()
            .any(|waiting| waiting.asked.id == id)
    }

    pub fn taken(&self, id: u64) {
        self.desk().waiting.retain(|waiting| waiting.asked.id != id);
    }
}
