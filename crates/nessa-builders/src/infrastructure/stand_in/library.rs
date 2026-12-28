use std::collections::BTreeMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use nessa_cloud_contract::{KeyRef, PageKind, PageReach, PageRecord as Page};
use tokio::sync::Barrier;

use super::{hold, StandInPages, StandInService};
use crate::application::{
    Added, Caller, Filed, Filing, Handed, KeyTurn, Locked, Made, MadeRelease, PageKeys, Place,
    ReleaseMaker, ReleaseRecord, ReleaseRecords, Shelf, VersionHere,
};
use crate::domain::{digest_of, request_id_for, BuildersProblem, NewFile, PagesProblem};

#[derive(Clone)]
struct Kept {
    name: String,
    place: Place,
    versions: Vec<Vec<u8>>,
}

#[derive(Default)]
struct Library {
    artifacts: BTreeMap<String, Kept>,
    links: BTreeMap<String, String>,
    requests: BTreeMap<String, (String, Filed)>,
    seen: BTreeMap<String, PageReach>,
    before_add: Option<Vec<u8>>,
    refuse_filing: bool,
    lost_place: bool,
    refuse_link: bool,
    is_closed: bool,
    unavailable: bool,
}

impl Library {
    fn answered(&self, request: &str, asked: &str) -> Result<Option<Filed>, BuildersProblem> {
        match self.requests.get(request) {
            None => Ok(None),
            Some((before, filed)) if before == asked => Ok(Some(filed.clone())),
            Some(_) => Err(BuildersProblem::RequestReused),
        }
    }

    fn make(&mut self, request: &str, digest: String, place: Place, file: NewFile) -> Filed {
        let artifact = format!("artifact-{}", self.artifacts.len() + 1);
        self.artifacts.insert(
            artifact.clone(),
            Kept {
                name: file.name,
                place,
                versions: vec![file.bytes],
            },
        );
        let filed = Filed {
            artifact,
            version: 1,
        };
        self.requests
            .insert(request.to_owned(), (digest, filed.clone()));
        filed
    }
}

pub struct StandInShelf {
    first_takes: Barrier,
    library: Mutex<Library>,
}

impl StandInShelf {
    #[must_use]
    pub fn new() -> Arc<Self> {
        Self::waiting_for(1)
    }

    #[must_use]
    pub fn waiting_for(first_takes: usize) -> Arc<Self> {
        Arc::new(Self {
            first_takes: Barrier::new(first_takes),
            library: Mutex::default(),
        })
    }

    pub fn put(&self, artifact: &str, page: Option<&str>, bytes: &[u8]) {
        let mut library = hold(&self.library);
        library.artifacts.insert(
            artifact.to_owned(),
            Kept {
                name: artifact.to_owned(),
                place: Place::default(),
                versions: vec![bytes.to_vec()],
            },
        );
        if let Some(page) = page {
            library.links.insert(page.to_owned(), artifact.to_owned());
        }
    }

    pub fn edit(&self, artifact: &str, bytes: &[u8]) -> u32 {
        let mut library = hold(&self.library);
        let kept = library
            .artifacts
            .entry(artifact.to_owned())
            .or_insert(Kept {
                name: artifact.to_owned(),
                place: Place::default(),
                versions: Vec::new(),
            });
        kept.versions.push(bytes.to_vec());
        number(kept.versions.len())
    }

    pub fn edit_before_next_add(&self, bytes: &[u8]) {
        hold(&self.library).before_add = Some(bytes.to_vec());
    }

    pub fn lose_the_next_place(&self) {
        hold(&self.library).lost_place = true;
    }

    pub fn refuse_next_filing(&self) {
        hold(&self.library).refuse_filing = true;
    }

    pub fn close_to_everyone(&self) {
        hold(&self.library).is_closed = true;
    }

    pub fn stop_before_the_next_link(&self) {
        hold(&self.library).refuse_link = true;
    }

    pub fn set_unavailable(&self, unavailable: bool) {
        hold(&self.library).unavailable = unavailable;
    }

    pub fn versions_of(&self, artifact: &str) -> Vec<Vec<u8>> {
        hold(&self.library)
            .artifacts
            .get(artifact)
            .map(|kept| kept.versions.clone())
            .unwrap_or_default()
    }

    pub fn artifacts(&self) -> Vec<(String, String, Place)> {
        hold(&self.library)
            .artifacts
            .iter()
            .map(|(id, kept)| (id.clone(), kept.name.clone(), kept.place.clone()))
            .collect()
    }

    pub fn remove(&self, artifact: &str) {
        let mut library = hold(&self.library);
        library.artifacts.remove(artifact);
        library.links.retain(|_, linked| linked != artifact);
    }

    pub fn linked(&self, page: &str) -> Option<String> {
        hold(&self.library).links.get(page).cloned()
    }

    pub fn seen_as(&self, page: &str) -> Option<PageReach> {
        hold(&self.library).seen.get(page).copied()
    }

    fn open(&self) -> Result<std::sync::MutexGuard<'_, Library>, BuildersProblem> {
        let library = hold(&self.library);
        if library.unavailable {
            Err(BuildersProblem::StorageUnavailable)
        } else {
            Ok(library)
        }
    }

    fn filing(&self) -> Result<std::sync::MutexGuard<'_, Library>, BuildersProblem> {
        let mut library = self.open()?;
        if std::mem::take(&mut library.refuse_filing) {
            Err(BuildersProblem::StorageUnavailable)
        } else {
            Ok(library)
        }
    }
}

fn number(versions: usize) -> u32 {
    u32::try_from(versions).unwrap_or(u32::MAX)
}

#[async_trait]
impl Shelf for StandInShelf {
    async fn artifact_of(&self, _: &Caller, page: &str) -> Result<Option<String>, BuildersProblem> {
        Ok(self.open()?.links.get(page).cloned())
    }

    async fn may_open_up(&self, _: &Caller, page: &str) -> Result<(), BuildersProblem> {
        let library = self.open()?;
        if library.is_closed && library.links.contains_key(page) {
            Err(BuildersProblem::ArtifactNotFound)
        } else {
            Ok(())
        }
    }

    async fn versions(
        &self,
        _: &Caller,
        artifact: &str,
    ) -> Result<Vec<VersionHere>, BuildersProblem> {
        let library = self.open()?;
        let kept = library
            .artifacts
            .get(artifact)
            .ok_or(BuildersProblem::ArtifactNotFound)?;
        Ok(kept
            .versions
            .iter()
            .enumerate()
            .rev()
            .map(|(at, bytes)| VersionHere {
                number: number(at + 1),
                digest: digest_of(bytes),
            })
            .collect())
    }

    async fn filed(
        &self,
        _: &Caller,
        request: &str,
        filing: Filing<'_>,
    ) -> Result<Option<Filed>, BuildersProblem> {
        let library = self.open()?;
        let filed = library.requests.get(request).map(|(_, filed)| filed);
        let there = |filed: &&Filed| match filing {
            Filing::New => true,
            Filing::Page(page) => library.links.get(page) == Some(&filed.artifact),
        };
        Ok(filed.filter(there).cloned())
    }

    async fn make(
        &self,
        _: &Caller,
        request: &str,
        place: &Place,
        file: NewFile,
    ) -> Result<Filed, BuildersProblem> {
        let mut library = self.filing()?;
        let digest = digest_of(&file.bytes);
        if let Some(filed) = library.answered(request, &digest)? {
            return Ok(filed);
        }
        if std::mem::take(&mut library.lost_place) {
            return Err(BuildersProblem::PlaceNotFound {
                project: place.project.is_some(),
            });
        }
        Ok(library.make(request, digest, place.clone(), file))
    }

    async fn make_for(
        &self,
        _: &Caller,
        request: &str,
        page: &str,
        access: PageReach,
        file: NewFile,
    ) -> Result<Made, BuildersProblem> {
        self.first_takes.wait().await;
        let mut library = self.filing()?;
        let before = library
            .requests
            .get(request)
            .map(|(_, filed)| filed.clone());
        if let Some(artifact) = library.links.get(page) {
            return Ok(match before {
                Some(filed) if filed.artifact == *artifact => Made::Filed(filed),
                _ => Made::AlreadyThere {
                    artifact: artifact.clone(),
                },
            });
        }
        let filed = before.unwrap_or_else(|| {
            let digest = digest_of(&file.bytes);
            library.make(request, digest, Place::default(), file)
        });
        if std::mem::take(&mut library.refuse_link) {
            return Err(BuildersProblem::StorageUnavailable);
        }
        library
            .links
            .insert(page.to_owned(), filed.artifact.clone());
        library.seen.insert(page.to_owned(), access);
        Ok(Made::Filed(filed))
    }

    async fn seen(
        &self,
        _: &Caller,
        _: &str,
        page: &str,
        _: &str,
        access: PageReach,
    ) -> Result<(), BuildersProblem> {
        self.open()?.seen.insert(page.to_owned(), access);
        Ok(())
    }

    async fn add(
        &self,
        _: &Caller,
        request: &str,
        artifact: &str,
        over: u32,
        file: NewFile,
    ) -> Result<Added, BuildersProblem> {
        let mut library = self.filing()?;
        let asked = format!("{artifact} {over} {}", digest_of(&file.bytes));
        if let Some(filed) = library.answered(request, &asked)? {
            return Ok(Added::Filed(filed));
        }
        let first = library.before_add.take();
        let kept = library
            .artifacts
            .get_mut(artifact)
            .ok_or(BuildersProblem::ArtifactNotFound)?;
        kept.versions.extend(first);
        let newest = number(kept.versions.len());
        if newest != over {
            return Ok(Added::Stale { newest });
        }
        kept.versions.push(file.bytes);
        let filed = Filed {
            artifact: artifact.to_owned(),
            version: newest + 1,
        };
        library
            .requests
            .insert(request.to_owned(), (asked, filed.clone()));
        Ok(Added::Filed(filed))
    }
}

pub struct StandInKeys {
    handed: Mutex<Handed>,
    refuse: Arc<Mutex<Option<&'static str>>>,
    told: Arc<Mutex<Vec<Told>>>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Told {
    Turn,
    TurnOver,
    PeopleChanged,
    TakenBack(String, String),
}

struct StandInTurn {
    page: String,
    refuse: Arc<Mutex<Option<&'static str>>>,
    told: Arc<Mutex<Vec<Told>>>,
}

impl Drop for StandInTurn {
    fn drop(&mut self) {
        hold(&self.told).push(Told::TurnOver);
    }
}

#[async_trait]
impl KeyTurn for StandInTurn {
    async fn take_back(&self, _: &Caller, account: &str) -> Result<(), &'static str> {
        if let Some(cause) = *hold(&self.refuse) {
            return Err(cause);
        }
        hold(&self.told).push(Told::TakenBack(self.page.clone(), account.to_owned()));
        Ok(())
    }
}

impl StandInKeys {
    #[must_use]
    pub fn new(handed: Handed) -> Arc<Self> {
        Arc::new(Self {
            handed: Mutex::new(handed),
            refuse: Arc::default(),
            told: Arc::default(),
        })
    }

    pub fn answer(&self, handed: Handed) {
        *hold(&self.handed) = handed;
    }

    pub fn refuse(&self, cause: &'static str) {
        *hold(&self.refuse) = Some(cause);
    }

    pub fn allow(&self) {
        *hold(&self.refuse) = None;
    }

    pub fn taken_back(&self) -> Vec<(String, String)> {
        self.told()
            .into_iter()
            .filter_map(|told| match told {
                Told::TakenBack(page, account) => Some((page, account)),
                _ => None,
            })
            .collect()
    }

    pub fn told(&self) -> Vec<Told> {
        hold(&self.told).clone()
    }

    #[must_use]
    pub fn lock(page: &str, what: Locked<'_>, bytes: &[u8]) -> Vec<u8> {
        let bound = format!("{page} {what:?}\n").into_bytes();
        bound.iter().chain(bytes).map(|byte| byte ^ 0x5a).collect()
    }
}

#[async_trait]
impl PageKeys for StandInKeys {
    async fn handed(&self, _: &str) -> Handed {
        hold(&self.handed).clone()
    }

    async fn turn(&self, page: &str) -> Box<dyn KeyTurn> {
        hold(&self.told).push(Told::Turn);
        Box::new(StandInTurn {
            page: page.to_owned(),
            refuse: self.refuse.clone(),
            told: self.told.clone(),
        })
    }

    async fn people_changed(&self, _: &str) {
        hold(&self.told).push(Told::PeopleChanged);
    }

    async fn open(
        &self,
        page: &Page,
        _: &KeyRef,
        what: Locked<'_>,
        locked: Vec<u8>,
    ) -> Result<Vec<u8>, BuildersProblem> {
        if hold(&self.refuse).is_some() {
            return Err(BuildersProblem::KeyMissing);
        }
        let opened: Vec<u8> = locked.iter().map(|byte| byte ^ 0x5a).collect();
        let bound = format!("{} {what:?}\n", page.page);
        let plain = opened.strip_prefix(bound.as_bytes());
        plain
            .map(<[u8]>::to_vec)
            .ok_or(BuildersProblem::Pages(PagesProblem::Malformed))
    }
}

pub struct StandInMaker {
    pages: Arc<StandInPages>,
    shelf: Arc<StandInShelf>,
    records: Arc<dyn ReleaseRecords>,
    sent: AtomicU64,
}

impl StandInMaker {
    #[must_use]
    pub fn new(
        pages: Arc<StandInPages>,
        shelf: Arc<StandInShelf>,
        records: Arc<dyn ReleaseRecords>,
    ) -> Arc<Self> {
        Arc::new(Self {
            pages,
            shelf,
            records,
            sent: AtomicU64::new(0),
        })
    }
}

#[async_trait]
impl ReleaseMaker for StandInMaker {
    async fn make_release(
        &self,
        _: &Caller,
        request: &str,
        page: &str,
        artifact: &str,
        version: u32,
    ) -> Result<MadeRelease, BuildersProblem> {
        let versions = self.shelf.versions_of(artifact);
        let bytes = version
            .checked_sub(1)
            .and_then(|at| versions.get(at as usize))
            .cloned()
            .ok_or(BuildersProblem::ArtifactNotFound)?;
        let sealed = self.sent.fetch_add(1, Ordering::Relaxed);
        let release = self.pages.service().start_release(
            page,
            self.pages.as_whom(),
            &request_id_for("start_release", page, &format!("{request} {sealed}")),
            StandInService::plain_content(PageKind::App, &bytes),
            vec![bytes.clone()],
        )?;
        let record = ReleaseRecord {
            release: release.clone(),
            digest: digest_of(&bytes),
            was_live: false,
        };
        self.records.keep(page, &record).await?;
        Ok(MadeRelease { release })
    }
}
