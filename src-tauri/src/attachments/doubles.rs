use std::collections::HashMap;
use std::future::Future;
use std::io::{Error, ErrorKind};
use std::path::{Path, PathBuf};
use std::pin::Pin;
use std::sync::Mutex;
use std::time::Duration;

use super::content_type::ContentTypes;
use super::files::{ChosenFiles, DirectoryEntries, Kind, OnDisk, Stored};
use super::picker::{FilePicker, Picked};
#[cfg(target_os = "macos")]
use super::readiness::{MakeReadable, Readied, ReadyFuture};
use super::tickets::{AttachmentTickets, NoTicket, Redeemed};

pub struct FakePicker(pub Picked);

impl FilePicker for FakePicker {
    fn choose(&self) -> Pin<Box<dyn Future<Output = Picked> + Send>> {
        let picked = self.0.clone();
        Box::pin(async move { picked })
    }
}

pub struct FakeFiles {
    looked: Result<OnDisk, ErrorKind>,
    contents: Result<Vec<u8>, ErrorKind>,
    stall: Duration,
    asked: Mutex<Vec<PathBuf>>,
    opened: Mutex<Vec<(PathBuf, u64)>>,
    held: HashMap<PathBuf, Vec<PathBuf>>,
    kinds: HashMap<PathBuf, Kind>,
    arrives: bool,
    looks: Mutex<usize>,
    entry_budgets: Mutex<Vec<usize>>,
}

impl FakeFiles {
    pub fn holding(size: u64) -> Self {
        Self::new(
            Ok(OnDisk {
                kind: Kind::Regular,
                size,
                stored: Stored::Locally,
            }),
            Ok(vec![
                b'n';
                usize::try_from(size).expect("a test-sized file")
            ]),
        )
    }

    pub fn refusing(kind: ErrorKind) -> Self {
        Self::new(Err(kind), Err(kind))
    }

    pub fn unreadable(size: u64, kind: ErrorKind) -> Self {
        Self::new(
            Ok(OnDisk {
                kind: Kind::Regular,
                size,
                stored: Stored::Locally,
            }),
            Err(kind),
        )
    }

    pub fn lying(declared: u64, contents: Vec<u8>) -> Self {
        Self::new(
            Ok(OnDisk {
                kind: Kind::Regular,
                size: declared,
                stored: Stored::Locally,
            }),
            Ok(contents),
        )
    }

    #[cfg(target_os = "macos")]
    pub fn dataless(size: u64) -> Self {
        Self::new(
            Ok(OnDisk {
                kind: Kind::Regular,
                size,
                stored: Stored::Elsewhere,
            }),
            Ok(Vec::new()),
        )
    }

    #[cfg(target_os = "macos")]
    pub fn arriving(size: u64) -> Self {
        Self {
            arrives: true,
            ..Self::dataless(size)
        }
    }

    pub fn being(kind: Kind) -> Self {
        Self::new(
            Ok(OnDisk {
                kind,
                size: 0,
                stored: Stored::Locally,
            }),
            Ok(Vec::new()),
        )
    }

    pub fn stalling(stall: Duration) -> Self {
        Self {
            stall,
            ..Self::holding(4)
        }
    }

    fn new(looked: Result<OnDisk, ErrorKind>, contents: Result<Vec<u8>, ErrorKind>) -> Self {
        Self {
            looked,
            contents,
            stall: Duration::ZERO,
            asked: Mutex::new(Vec::new()),
            opened: Mutex::new(Vec::new()),
            held: HashMap::new(),
            kinds: HashMap::new(),
            arrives: false,
            looks: Mutex::new(0),
            entry_budgets: Mutex::new(Vec::new()),
        }
    }

    pub fn tree(mut self, held: &[(&str, &[&str])], kinds: &[(&str, Kind)]) -> Self {
        self.held = held
            .iter()
            .map(|(at, entries)| {
                (
                    PathBuf::from(at),
                    entries.iter().map(PathBuf::from).collect(),
                )
            })
            .collect();
        self.kinds = kinds
            .iter()
            .map(|(at, kind)| (PathBuf::from(at), *kind))
            .collect();
        self
    }

    pub fn asked(&self) -> Vec<PathBuf> {
        self.asked.lock().expect("the paths asked about").clone()
    }

    pub fn entry_budgets(&self) -> Vec<usize> {
        self.entry_budgets.lock().expect("entry budgets").clone()
    }

    pub fn opened(&self) -> Vec<(PathBuf, u64)> {
        self.opened.lock().expect("the reads made").clone()
    }
}

impl ChosenFiles for FakeFiles {
    fn look(&self, path: &Path) -> std::io::Result<OnDisk> {
        self.asked
            .lock()
            .expect("the paths asked about")
            .push(path.to_path_buf());
        std::thread::sleep(self.stall);
        let mut looks = self.looks.lock().expect("the looks made");
        *looks += 1;
        let arrived = self.arrives && *looks > 1;
        match self.kinds.get(path) {
            Some(kind) => self.looked.map(|on_disk| OnDisk {
                kind: *kind,
                ..on_disk
            }),
            None => self.looked,
        }
        .map(|on_disk| {
            if arrived {
                OnDisk {
                    stored: Stored::Locally,
                    ..on_disk
                }
            } else {
                on_disk
            }
        })
        .map_err(Error::from)
    }

    fn entries(&self, path: &Path, remaining: usize) -> std::io::Result<DirectoryEntries> {
        self.entry_budgets.lock().unwrap().push(remaining);
        self.asked
            .lock()
            .expect("the paths asked about")
            .push(path.to_path_buf());
        std::thread::sleep(self.stall);
        match self.held.get(path) {
            Some(entries) if entries.len() > remaining => Ok(DirectoryEntries::TooMany),
            Some(entries) => Ok(DirectoryEntries::Within(entries.clone())),
            None => self
                .looked
                .map(|_| DirectoryEntries::Within(Vec::new()))
                .map_err(Error::from),
        }
    }

    fn bytes(&self, path: &Path, most: u64) -> std::io::Result<Vec<u8>> {
        self.opened
            .lock()
            .expect("the reads made")
            .push((path.to_path_buf(), most));
        std::thread::sleep(self.stall);
        let mut bytes = self.contents.clone().map_err(Error::from)?;
        bytes.truncate(usize::try_from(most).unwrap_or(usize::MAX));
        Ok(bytes)
    }
}

#[cfg(target_os = "macos")]
pub struct FakeReadiness {
    answer: Readied,
    asked: Mutex<Vec<PathBuf>>,
}

#[cfg(target_os = "macos")]
impl FakeReadiness {
    pub fn answering(answer: Readied) -> Self {
        Self {
            answer,
            asked: Mutex::new(Vec::new()),
        }
    }

    pub fn asked(&self) -> Vec<PathBuf> {
        self.asked.lock().expect("the paths asked about").clone()
    }
}

#[cfg(target_os = "macos")]
impl MakeReadable for FakeReadiness {
    fn make_ready<'a>(
        &'a self,
        path: &'a Path,
        _within: Duration,
        _poll: Duration,
    ) -> ReadyFuture<'a> {
        self.asked
            .lock()
            .expect("the paths asked about")
            .push(path.to_path_buf());
        let answer = self.answer.clone();
        Box::pin(async move { Some(answer) })
    }
}

pub struct FakeTypes(pub &'static str);

impl ContentTypes for FakeTypes {
    fn of(&self, _path: &Path) -> String {
        self.0.to_string()
    }
}

pub struct FakeTickets {
    minted: Result<String, NoTicket>,
    redeems: Redeemed,
    paths: Mutex<Vec<PathBuf>>,
    presented: Mutex<Vec<String>>,
}

impl FakeTickets {
    pub fn for_path(ticket: &str, path: &Path) -> Self {
        Self::new(Ok(ticket.to_string()), Redeemed::Path(path.to_path_buf()))
    }

    pub fn refusing(redeems: Redeemed) -> Self {
        Self::new(Ok("a-ticket".to_string()), redeems)
    }

    pub fn unavailable() -> Self {
        Self::new(
            Err(NoTicket {
                detail: "the operating system's random source did not answer".to_string(),
            }),
            Redeemed::Unknown,
        )
    }

    fn new(minted: Result<String, NoTicket>, redeems: Redeemed) -> Self {
        Self {
            minted,
            redeems,
            paths: Mutex::new(Vec::new()),
            presented: Mutex::new(Vec::new()),
        }
    }

    pub fn paths(&self) -> Vec<PathBuf> {
        self.paths.lock().expect("the paths minted for").clone()
    }

    pub fn presented(&self) -> Vec<String> {
        self.presented
            .lock()
            .expect("the tickets presented")
            .clone()
    }
}

impl AttachmentTickets for FakeTickets {
    fn mint(&self, path: &Path) -> Result<String, NoTicket> {
        self.paths
            .lock()
            .expect("the paths minted for")
            .push(path.to_path_buf());
        self.minted.clone()
    }

    fn redeem(&self, ticket: &str) -> Redeemed {
        self.presented
            .lock()
            .expect("the tickets presented")
            .push(ticket.to_string());
        self.redeems.clone()
    }
}
