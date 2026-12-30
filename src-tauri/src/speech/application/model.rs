use std::future::Future;
use std::path::PathBuf;
use std::pin::Pin;
use std::sync::{Arc, Mutex, MutexGuard};

use crate::speech::domain::{ModelFile, NotFetched, SpeechFiles, SpeechModelState};

pub type Chunk<'a> = &'a mut (dyn FnMut(&[u8]) -> Result<(), NotFetched> + Send);
pub type Fetching<'a> = Pin<Box<dyn Future<Output = Result<(), NotFetched>> + Send + 'a>>;

pub trait ModelSource: Send + Sync {
    fn fetch<'a>(&'a self, address: &'a str, chunk: Chunk<'a>) -> Fetching<'a>;
}

pub trait NewPart {
    fn write(&mut self, packed: &[u8]) -> Result<u64, NotFetched>;
    fn finish(self: Box<Self>) -> Result<(), NotFetched>;
}

pub trait PartFolder: Send + Sync {
    fn part(&self, file: &ModelFile) -> Result<Box<dyn NewPart + Send>, NotFetched>;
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
    fn told(&self, state: SpeechModelState);
}

struct Held {
    state: SpeechModelState,
    download: u64,
    told_percent: u64,
}

pub struct SpeechModel {
    files: SpeechFiles,
    shelf: Arc<dyn ModelShelf>,
    source: Arc<dyn ModelSource>,
    window: Arc<dyn ModelTold>,
    held: Mutex<Held>,
}

impl SpeechModel {
    pub fn new(
        files: SpeechFiles,
        shelf: Arc<dyn ModelShelf>,
        source: Arc<dyn ModelSource>,
        window: Arc<dyn ModelTold>,
    ) -> Self {
        shelf.sweep();
        let state = match shelf.placed() {
            Some(_) => SpeechModelState::Ready,
            None => SpeechModelState::Missing { problem: None },
        };
        Self {
            files,
            shelf,
            source,
            window,
            held: Mutex::new(Held {
                state,
                download: 0,
                told_percent: 0,
            }),
        }
    }

    fn held(&self) -> MutexGuard<'_, Held> {
        self.held.lock().unwrap_or_else(|held| held.into_inner())
    }

    pub fn state(&self) -> SpeechModelState {
        self.held().state
    }

    pub fn begin(&self) -> (SpeechModelState, Option<u64>) {
        let mut held = self.held();
        if !matches!(held.state, SpeechModelState::Missing { .. }) {
            return (held.state, None);
        }
        held.download += 1;
        held.told_percent = 0;
        held.state = SpeechModelState::Getting {
            received: 0,
            total: self.files.total(),
        };
        self.window.told(held.state);
        (held.state, Some(held.download))
    }

    pub fn cancel(&self) {
        let mut held = self.held();
        if !matches!(held.state, SpeechModelState::Getting { .. }) {
            return;
        }
        held.download += 1;
        held.state = SpeechModelState::Missing { problem: None };
        self.window.told(held.state);
    }

    pub fn unreadable(&self) {
        let mut held = self.held();
        if held.state != SpeechModelState::Ready {
            return;
        }
        self.shelf.discard();
        held.state = SpeechModelState::Missing { problem: None };
        self.window.told(held.state);
    }

    pub fn placed(&self) -> Option<PathBuf> {
        let ready = self.state() == SpeechModelState::Ready;
        let placed = ready.then(|| self.shelf.placed()).flatten();
        if ready && placed.is_none() {
            self.unreadable();
        }
        placed
    }

    fn received(&self, download: u64, received: u64) -> bool {
        let mut held = self.held();
        if held.download != download {
            return false;
        }
        let total = self.files.total();
        held.state = SpeechModelState::Getting { received, total };
        let percent = received * 100 / total.max(1);
        if percent > held.told_percent {
            held.told_percent = percent;
            self.window.told(held.state);
        }
        true
    }

    pub async fn fetch(&self, download: u64) {
        let folder = match self.shelf.begin() {
            Ok(folder) => folder,
            Err(problem) => return self.ended(download, Err(problem)),
        };
        let fetched = self.fetch_into(download, folder.as_ref()).await;
        self.settle(download, fetched, folder.as_ref());
    }

    async fn fetch_into(&self, download: u64, folder: &dyn PartFolder) -> Result<(), NotFetched> {
        let mut before = 0;
        for file in self.files.each() {
            let mut part = folder.part(file)?;
            let mut written = 0;
            self.source
                .fetch(&file.address, &mut |packed| {
                    written = part.write(packed)?;
                    if self.received(download, before + written) {
                        Ok(())
                    } else {
                        Err(NotFetched::Unreachable)
                    }
                })
                .await?;
            part.finish()?;
            before += file.bytes;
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
        held.state = match outcome {
            Ok(()) => SpeechModelState::Ready,
            Err(problem) => SpeechModelState::Missing {
                problem: Some(problem),
            },
        };
        self.window.told(held.state);
    }
}
