use std::path::PathBuf;
use std::sync::{Arc, Mutex, MutexGuard};

use crate::speech::domain::{ModelFile, NotFetched, SpeechFiles, SpeechModelState};

pub type GoesOn = Box<dyn FnMut(u64) -> bool + Send>;

pub trait PartFolder: Send + Sync {
    fn get(&self, file: &ModelFile, goes_on: GoesOn) -> Result<(), NotFetched>;
    fn place(&self) -> Result<(), NotFetched>;
    fn remove(&self);
}

pub trait ModelShelf: Send + Sync {
    fn placed(&self) -> Option<PathBuf>;
    fn sweep(&self);
    fn begin(&self) -> Result<Box<dyn PartFolder>, NotFetched>;
    fn discard(&self);
}

pub trait ModelTold: Send + Sync {
    fn told(&self, state: ToldModel);
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ToldModel {
    pub state: SpeechModelState,
    pub order: u64,
}

struct Held {
    told: ToldModel,
    download: u64,
    told_percent: u64,
}

pub struct SpeechModel {
    files: SpeechFiles,
    shelf: Arc<dyn ModelShelf>,
    window: Arc<dyn ModelTold>,
    held: Mutex<Held>,
}

impl SpeechModel {
    pub fn new(files: SpeechFiles, shelf: Arc<dyn ModelShelf>, window: Arc<dyn ModelTold>) -> Self {
        shelf.sweep();
        let state = match shelf.placed() {
            Some(_) => SpeechModelState::Ready,
            None => SpeechModelState::Missing { problem: None },
        };
        Self {
            files,
            shelf,
            window,
            held: Mutex::new(Held {
                told: ToldModel { state, order: 0 },
                download: 0,
                told_percent: 0,
            }),
        }
    }

    fn held(&self) -> MutexGuard<'_, Held> {
        self.held.lock().unwrap_or_else(|held| held.into_inner())
    }

    pub fn told(&self) -> ToldModel {
        let mut held = self.held();
        self.find_placed(&mut held);
        held.told
    }

    fn find_placed(&self, held: &mut Held) {
        let is_missing = matches!(held.told.state, SpeechModelState::Missing { .. });
        if is_missing && self.shelf.placed().is_some() {
            self.tell(held, SpeechModelState::Ready);
        }
    }

    fn tell(&self, held: &mut Held, state: SpeechModelState) {
        held.told = ToldModel {
            state,
            order: held.told.order + 1,
        };
        self.window.told(held.told);
    }

    pub fn begin(&self) -> (ToldModel, Option<u64>) {
        let mut held = self.held();
        self.find_placed(&mut held);
        if !matches!(held.told.state, SpeechModelState::Missing { .. }) {
            return (held.told, None);
        }
        held.download += 1;
        held.told_percent = 0;
        let total = self.files.total();
        self.tell(&mut held, SpeechModelState::Getting { received: 0, total });
        (held.told, Some(held.download))
    }

    pub fn cancel(&self) {
        let mut held = self.held();
        if !matches!(held.told.state, SpeechModelState::Getting { .. }) {
            return;
        }
        held.download += 1;
        self.tell(&mut held, SpeechModelState::Missing { problem: None });
    }

    pub fn unreadable(&self) {
        let mut held = self.held();
        if held.told.state != SpeechModelState::Ready {
            return;
        }
        self.shelf.discard();
        self.tell(&mut held, SpeechModelState::Missing { problem: None });
    }

    pub fn placed(&self) -> Option<PathBuf> {
        let mut held = self.held();
        if held.told.state != SpeechModelState::Ready {
            return None;
        }
        let placed = self.shelf.placed();
        if placed.is_none() {
            self.tell(&mut held, SpeechModelState::Missing { problem: None });
        }
        placed
    }

    fn received(&self, download: u64, received: u64) -> bool {
        let mut held = self.held();
        if held.download != download {
            return false;
        }
        let total = self.files.total();
        let percent = received * 100 / total.max(1);
        if percent > held.told_percent {
            held.told_percent = percent;
            self.tell(&mut held, SpeechModelState::Getting { received, total });
        }
        true
    }

    pub fn fetch(self: &Arc<Self>, download: u64) {
        let folder = match self.shelf.begin() {
            Ok(folder) => folder,
            Err(problem) => return self.ended(download, Err(problem)),
        };
        let fetched = self.fetch_into(download, folder.as_ref());
        self.settle(download, fetched, folder.as_ref());
    }

    fn fetch_into(
        self: &Arc<Self>,
        download: u64,
        folder: &dyn PartFolder,
    ) -> Result<(), NotFetched> {
        let mut before = 0;
        for file in self.files.each() {
            let model = Arc::clone(self);
            folder.get(
                file,
                Box::new(move |written| model.received(download, before + written)),
            )?;
            before += file.packed_bytes;
        }
        Ok(())
    }

    fn settle(&self, download: u64, fetched: Result<(), NotFetched>, folder: &dyn PartFolder) {
        let mut held = self.held();
        let current = held.download == download;
        let outcome = fetched.and_then(|()| if current { folder.place() } else { Ok(()) });
        if !current || outcome.is_err() {
            folder.remove();
        }
        if current {
            self.write_end(&mut held, outcome);
        }
    }

    fn ended(&self, download: u64, outcome: Result<(), NotFetched>) {
        let mut held = self.held();
        if held.download == download {
            self.write_end(&mut held, outcome);
        }
    }

    fn write_end(&self, held: &mut Held, outcome: Result<(), NotFetched>) {
        let state = match outcome {
            Ok(()) => SpeechModelState::Ready,
            Err(problem) => SpeechModelState::Missing {
                problem: Some(problem),
            },
        };
        self.tell(held, state);
    }
}
