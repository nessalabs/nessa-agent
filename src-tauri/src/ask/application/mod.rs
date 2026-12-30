use std::collections::VecDeque;
use std::future::Future;
use std::pin::Pin;
use std::sync::{Arc, Mutex, MutexGuard};

use futures_util::future::Shared;
use futures_util::FutureExt;

use super::domain::{AskKeys, Chord, Modifiers, NoPicture, Told};

pub const STUCK_TICKS: u32 = 1_000;

pub type Picture = Result<Arc<[u8]>, NoPicture>;
pub type Takes = Pin<Box<dyn Future<Output = Picture> + Send>>;

pub trait ScreenCamera: Send + Sync {
    fn may_take(&self) -> bool;
    fn take(&self) -> Takes;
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

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Asked {
    pub id: u64,
    pub words: String,
    pub seen: bool,
}

struct Open {
    id: u64,
    seen: bool,
    picture: Shared<Takes>,
    let_go_for: Option<u32>,
}

struct Waiting {
    asked: Asked,
    picture: Shared<Takes>,
}

#[derive(Default)]
struct Desk {
    keys: AskKeys,
    chord: Chord,
    last: u64,
    open: Option<Open>,
    waiting: VecDeque<Waiting>,
}

pub struct Asks {
    screen: Arc<dyn AskScreen>,
    camera: Arc<dyn ScreenCamera>,
    desk: Mutex<Desk>,
}

impl Asks {
    pub fn new(screen: Arc<dyn AskScreen>, camera: Arc<dyn ScreenCamera>) -> Self {
        Self {
            screen,
            camera,
            desk: Mutex::default(),
        }
    }

    fn desk(&self) -> MutexGuard<'_, Desk> {
        self.desk.lock().unwrap_or_else(|held| held.into_inner())
    }

    pub fn use_keys(&self, keys: AskKeys) {
        self.desk().keys = keys;
    }

    pub fn keys(&self) -> AskKeys {
        self.desk().keys
    }

    pub fn down(&self, down: Modifiers, presses: u32) {
        let mut desk = self.desk();
        let keys = desk.keys.read(down, presses);
        self.drop_stuck(&mut desk);
        let (chord, told) = desk.chord.next(keys, desk.open.is_none());
        desk.chord = chord;
        match told {
            Some(Told::Held) => self.begin(&mut desk),
            Some(Told::LetGo) => {
                if let Some(open) = &mut desk.open {
                    open.let_go_for = Some(0);
                    self.screen.tell_bar(BarTold::LetGo { id: open.id });
                }
            }
            Some(Told::Cancelled) => {
                if let Some(open) = desk.open.take() {
                    self.screen.tell_bar(BarTold::Cancelled { id: open.id });
                }
            }
            None => {}
        }
    }

    fn drop_stuck(&self, desk: &mut Desk) {
        let Some(ticks) = desk.open.as_mut().and_then(|open| open.let_go_for.as_mut()) else {
            return;
        };
        *ticks += 1;
        if *ticks >= STUCK_TICKS {
            desk.open = None;
            self.screen.hide_bar();
        }
    }

    fn begin(&self, desk: &mut Desk) {
        desk.last += 1;
        let id = desk.last;
        let seen = self.camera.may_take();
        let picture: Takes = if seen {
            self.camera.take()
        } else {
            Box::pin(async { Err(NoPicture::NotAllowed) })
        };
        desk.open = Some(Open {
            id,
            seen,
            picture: picture.shared(),
            let_go_for: None,
        });
        self.screen.tell_bar(BarTold::Held { id, seen });
        self.screen.show_bar();
    }

    pub fn said(&self, id: u64, words: &str) {
        let mut desk = self.desk();
        if desk.open.as_ref().is_none_or(|open| open.id != id) {
            return;
        }
        let Some(open) = desk.open.take() else { return };
        let words = words.trim();
        if words.is_empty() {
            return;
        }
        desk.waiting.push_back(Waiting {
            asked: Asked {
                id,
                words: words.to_owned(),
                seen: open.seen,
            },
            picture: open.picture,
        });
        self.screen.tell_panel();
    }

    pub fn bar_done(&self) {
        if self.desk().open.is_none() {
            self.screen.hide_bar();
        }
    }

    pub fn bar_reloading(&self) {
        self.desk().open = None;
        self.screen.hide_bar();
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

    pub fn taken(&self, id: u64) {
        self.desk().waiting.retain(|waiting| waiting.asked.id != id);
    }
}
