use std::collections::VecDeque;
use std::ops::ControlFlow;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use super::domain::{
    holds_packages, is_hidden, Entry, FolderName, FolderRefusal, PlaceKind, WholePath, PLACES,
};

pub const FIND_FOR: Duration = Duration::from_secs(2);
pub const FIND_AMONG: usize = 20_000;
pub const MAKES_REMEMBERED: usize = 256;

pub type Visit<'a> = &'a mut dyn FnMut(Entry) -> ControlFlow<()>;

pub trait MachineFiles: Send + Sync {
    fn home(&self) -> Option<PathBuf>;
    fn is_folder(&self, path: &Path) -> bool;
    fn each(&self, folder: &Path, visit: Visit<'_>) -> Result<(), FolderRefusal>;
    fn make(&self, folder: &Path) -> Result<(), FolderRefusal>;
    fn now(&self) -> Instant;
}

pub struct Found {
    pub entries: Vec<(WholePath, Entry)>,
    pub more: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MakeRequest {
    pub principal: String,
    pub request_id: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotMade {
    RequestReused,
    Refused(FolderRefusal),
}

struct Made {
    request: MakeRequest,
    folder: WholePath,
}

pub struct MachineFolders {
    files: Arc<dyn MachineFiles>,
    made: Arc<Mutex<VecDeque<Made>>>,
}

impl MachineFolders {
    pub fn new(files: Arc<dyn MachineFiles>) -> Self {
        Self {
            files,
            made: Arc::default(),
        }
    }

    pub async fn places(&self) -> Result<Vec<(PlaceKind, WholePath)>, FolderRefusal> {
        self.off_the_runtime(|files| {
            let home = files.home().ok_or(FolderRefusal::Unavailable)?;
            let home = home
                .to_str()
                .and_then(WholePath::new)
                .ok_or(FolderRefusal::Unavailable)?;
            let places = PLACES.iter().filter_map(|(kind, name)| {
                let path = name.map_or_else(|| home.clone(), |name| home.join(name));
                (name.is_none() || files.is_folder(path.as_path())).then_some((*kind, path))
            });
            Ok(places.collect())
        })
        .await
    }

    pub async fn list(&self, folder: WholePath) -> Result<Vec<Entry>, FolderRefusal> {
        self.off_the_runtime(move |files| {
            let mut entries = Vec::new();
            files.each(folder.as_path(), &mut |entry| {
                if !is_hidden(&entry.name) {
                    entries.push(entry);
                }
                ControlFlow::Continue(())
            })?;
            Ok(entries)
        })
        .await
    }

    pub async fn make(
        &self,
        request: MakeRequest,
        parent: WholePath,
        name: FolderName,
    ) -> Result<WholePath, NotMade> {
        let made = self.made.clone();
        self.off_the_runtime(move |files| {
            let folder = parent.join(name.as_str());
            let mut made = made.lock().unwrap_or_else(PoisonError::into_inner);
            if let Some(first) = made.iter().find(|first| first.request == request) {
                return Ok(match first.folder == folder {
                    true => Ok(folder),
                    false => Err(NotMade::RequestReused),
                });
            }
            files.make(folder.as_path())?;
            if made.len() == MAKES_REMEMBERED {
                made.pop_front();
            }
            made.push_back(Made {
                request,
                folder: folder.clone(),
            });
            Ok(Ok(folder))
        })
        .await
        .map_err(NotMade::Refused)?
    }

    pub async fn find(
        &self,
        under: WholePath,
        words: String,
        most: usize,
    ) -> Result<Found, FolderRefusal> {
        self.off_the_runtime(move |files| find(files, &under, &words, most))
            .await
    }

    async fn off_the_runtime<T: Send + 'static>(
        &self,
        work: impl FnOnce(&dyn MachineFiles) -> Result<T, FolderRefusal> + Send + 'static,
    ) -> Result<T, FolderRefusal> {
        let files = self.files.clone();
        nessa_telemetry::blocking(move || work(files.as_ref()))
            .await
            .unwrap_or(Err(FolderRefusal::Unavailable))
    }
}

struct Search<'a> {
    files: &'a dyn MachineFiles,
    until: Instant,
    left: usize,
}

struct Look {
    entries: Vec<Entry>,
    stopped: bool,
}

impl Search<'_> {
    fn look(&mut self, folder: &WholePath) -> Result<Look, FolderRefusal> {
        let mut look = Look {
            entries: Vec::new(),
            stopped: false,
        };
        self.files.each(folder.as_path(), &mut |entry| {
            if self.left == 0 || self.files.now() >= self.until {
                look.stopped = true;
                return ControlFlow::Break(());
            }
            self.left -= 1;
            if !is_hidden(&entry.name) {
                look.entries.push(entry);
            }
            ControlFlow::Continue(())
        })?;
        look.entries
            .sort_unstable_by(|left, right| left.name.cmp(&right.name));
        Ok(look)
    }
}

fn find(
    files: &dyn MachineFiles,
    under: &WholePath,
    words: &str,
    most: usize,
) -> Result<Found, FolderRefusal> {
    let words = words.trim().to_lowercase();
    let mut search = Search {
        files,
        until: files.now() + FIND_FOR,
        left: FIND_AMONG,
    };
    let mut found = Found {
        entries: Vec::new(),
        more: false,
    };
    let mut next = VecDeque::new();
    let mut folder = under.clone();
    let mut looked = search.look(&folder)?;
    loop {
        for entry in looked.entries {
            let path = folder.join(&entry.name);
            if entry.folder && !entry.link && !holds_packages(&entry.name) {
                next.push_back(path.clone());
            }
            if entry.name.to_lowercase().contains(&words) {
                if found.entries.len() == most {
                    found.more = true;
                    return Ok(found);
                }
                found.entries.push((path, entry));
            }
        }
        if looked.stopped {
            found.more = true;
            return Ok(found);
        }
        (folder, looked) = loop {
            let Some(folder) = next.pop_front() else {
                return Ok(found);
            };
            if files.now() >= search.until {
                found.more = true;
                return Ok(found);
            }
            match search.look(&folder) {
                Ok(looked) => break (folder, looked),
                Err(_) => found.more = true,
            }
        };
    }
}
