use super::engine::storage_failed;
use super::opening::{OpenProblem, Opened};
use super::paging::{Pages, MOST_SHELF_PAGES};
use super::sealing::{open_part, FilesOf};
use super::{CopyKey, CopyPorts, Signature, Unsigned};
use crate::domain::{CloudProblem, KeyProblem, Place, SignedIn, StoreProblem};
use nessa_cloud_contract::{Copy, CopyDetails, CopyEntry, CopyPart, KeyRef};
use nessa_copies_core::files::PART_BYTES;
use std::sync::{Arc, Mutex as StdMutex, MutexGuard, PoisonError};
use zeroize::Zeroizing;

pub const MOST_READ_BYTES: usize = 32 * 1024;
const MOST_KEYS_HELD: usize = 256;
const WHOLE_LASTS_MS: u64 = 10 * 1000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReadProblem {
    VaultLocked,
    NotConnected,
    AccountKeyMissing,
    CloudUnavailable,
    ComputerNotFound,
    CopyNotFound,
    Unreadable,
    InvalidRequest,
    StorageUnavailable,
}

impl From<CloudProblem> for ReadProblem {
    fn from(problem: CloudProblem) -> Self {
        match problem {
            CloudProblem::SignInRequired => Self::NotConnected,
            CloudProblem::NotFound => Self::CopyNotFound,
            CloudProblem::CursorExpired => Self::InvalidRequest,
            _ => Self::CloudUnavailable,
        }
    }
}

impl From<KeyProblem> for ReadProblem {
    fn from(problem: KeyProblem) -> Self {
        match problem {
            KeyProblem::VaultLocked => Self::VaultLocked,
            KeyProblem::Missing => Self::AccountKeyMissing,
            KeyProblem::NotSignedIn => Self::NotConnected,
            KeyProblem::Changing | KeyProblem::Unavailable | KeyProblem::SlowDown { .. } => {
                Self::CloudUnavailable
            }
            KeyProblem::StorageUnavailable => Self::StorageUnavailable,
            KeyProblem::NotFound => Self::CopyNotFound,
            KeyProblem::NotTrusted => Self::Unreadable,
        }
    }
}

impl From<OpenProblem> for ReadProblem {
    fn from(problem: OpenProblem) -> Self {
        match problem {
            OpenProblem::Key(problem) => problem.into(),
            OpenProblem::Store(problem) => problem.into(),
        }
    }
}

impl From<StoreProblem> for ReadProblem {
    fn from(problem: StoreProblem) -> Self {
        if let StoreProblem::Unavailable(detail) | StoreProblem::Corrupt(detail) = &problem {
            storage_failed(detail);
        }
        Self::StorageUnavailable
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CopyComputer {
    pub computer: String,
    pub copies: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CopyRow {
    pub artifact: String,
    pub name: String,
    pub mime_type: String,
    pub bytes: u64,
    pub version: u32,
    pub recorded_at_ms: u64,
    pub copied_at_ms: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CopyRows {
    pub rows: Vec<CopyRow>,
    pub unreadable: u32,
    pub next: Option<String>,
}

type Plain = Arc<Zeroizing<Vec<u8>>>;

struct Part {
    place: Place,
    digest: String,
    plain: Plain,
}

#[derive(Clone)]
struct Whole {
    at_ms: u64,
    place: Place,
    copy: Arc<Copy>,
    details: Arc<CopyDetails>,
    key: CopyKey,
}

#[derive(Default)]
struct Held {
    forgotten: u64,
    keys: Vec<(String, CopyKey)>,
    whole: Option<Whole>,
    part: Option<Part>,
}

pub struct CopyReader {
    ports: CopyPorts,
    held: StdMutex<Held>,
}

pub struct Reading {
    signed_in: SignedIn,
    forgotten: u64,
}

impl CopyReader {
    pub fn new(ports: CopyPorts) -> Self {
        Self {
            ports,
            held: StdMutex::default(),
        }
    }

    fn held(&self) -> MutexGuard<'_, Held> {
        self.held.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn forget(&self) {
        let mut held = self.held();
        *held = Held {
            forgotten: held.forgotten + 1,
            ..Held::default()
        };
    }

    pub async fn reading(&self) -> Result<Reading, ReadProblem> {
        let forgotten = self.held().forgotten;
        let signed_in = self.ports.signed_in().await?;
        Ok(Reading {
            signed_in: signed_in.ok_or(ReadProblem::NotConnected)?,
            forgotten,
        })
    }

    pub async fn still(&self, reading: &Reading) -> Result<(), ReadProblem> {
        let now = self.reading().await?.signed_in;
        let before = &reading.signed_in;
        if now.account != before.account || now.span.sign_in != before.span.sign_in {
            Err(ReadProblem::NotConnected)
        } else if now.span.vault != before.span.vault {
            Err(ReadProblem::VaultLocked)
        } else {
            Ok(())
        }
    }

    pub async fn computers(
        &self,
        after: Option<&str>,
    ) -> Result<(Vec<CopyComputer>, Option<String>), ReadProblem> {
        let reading = self.reading().await?;
        let signed_in = &reading.signed_in;
        let page = self.ports.service.shelves(signed_in, after).await?;
        let computers = page
            .items
            .into_iter()
            .filter(|one| one.gateway != signed_in.gateway)
            .map(|one| CopyComputer {
                computer: one.gateway,
                copies: one.copies.into(),
            })
            .collect();
        self.still(&reading).await?;
        Ok((computers, page.next))
    }

    pub async fn list(&self, computer: &str, after: Option<&str>) -> Result<CopyRows, ReadProblem> {
        let reading = self.reading().await?;
        let signed_in = &reading.signed_in;
        let page = self
            .ports
            .service
            .copies(signed_in, Some(computer), after)
            .await?;
        if page.items.is_empty() && page.next.is_none() && after.is_none() {
            self.expect_computer(signed_in, computer).await?;
        }
        let mut unreadable = 0;
        let mut rows = Vec::with_capacity(page.items.len());
        for entry in page.items {
            if entry.gateway != computer || entry.owner != signed_in.account {
                return Err(ReadProblem::CloudUnavailable);
            }
            match self.row(&reading, &entry).await {
                Ok(row) => rows.push(row),
                Err(ReadProblem::Unreadable | ReadProblem::CopyNotFound) => {
                    unreadable += 1;
                    tracing::warn!(artifact = %entry.artifact, "cloud copies: a copy can't be read");
                }
                Err(problem) => return Err(problem),
            }
        }
        self.still(&reading).await?;
        Ok(CopyRows {
            rows,
            unreadable,
            next: page.next,
        })
    }

    async fn expect_computer(
        &self,
        signed_in: &SignedIn,
        computer: &str,
    ) -> Result<(), ReadProblem> {
        let mut pages = Pages::at_most(MOST_SHELF_PAGES);
        loop {
            let page = self.ports.service.shelves(signed_in, pages.after()).await?;
            if page.items.iter().any(|one| one.gateway == computer) {
                return Ok(());
            }
            if !pages.has_more(page.next)? {
                return Err(ReadProblem::ComputerNotFound);
            }
        }
    }

    async fn row(&self, reading: &Reading, entry: &CopyEntry) -> Result<CopyRow, ReadProblem> {
        let place = Place {
            owner: entry.owner.clone(),
            gateway: entry.gateway.clone(),
            artifact: entry.artifact.clone(),
        };
        let unsigned = Unsigned {
            place: &place,
            revision: entry.revision,
            key: &entry.key,
            details: &entry.details,
            contents: &entry.contents,
        };
        let signature = Signature {
            account_key_version: entry.account_key_version,
            signature: entry.signature.clone(),
        };
        let known = self.known_key(&place.owner, &entry.key);
        let opened = self.ports.open_copy(unsigned, &signature, known).await?;
        let (_, details) = self.trusted(reading, &place.owner, opened)?;
        let newest = details.newest().ok_or(ReadProblem::Unreadable)?;
        Ok(CopyRow {
            artifact: place.artifact.clone(),
            name: newest.name.clone(),
            mime_type: newest.mime_type.clone(),
            bytes: newest.bytes,
            version: newest.version,
            recorded_at_ms: newest.recorded_at_ms,
            copied_at_ms: entry.saved_at_ms,
        })
    }

    fn known_key(&self, owner: &str, key: &KeyRef) -> Option<CopyKey> {
        let held = self.held();
        let mut keys = held.keys.iter();
        keys.find(|(of, held)| of == owner && held.key == *key)
            .map(|(_, held)| held.clone())
    }

    fn trusted(
        &self,
        reading: &Reading,
        owner: &str,
        opened: Opened,
    ) -> Result<(CopyKey, CopyDetails), ReadProblem> {
        let (key, details) = opened.ok_or(ReadProblem::Unreadable)?;
        let mut held = self.held();
        let is_known = held
            .keys
            .iter()
            .any(|(of, one)| of == owner && one.key == key.key);
        if held.forgotten == reading.forgotten && !is_known {
            if held.keys.len() >= MOST_KEYS_HELD {
                held.keys.remove(0);
            }
            held.keys.push((owner.to_owned(), key.clone()));
        }
        Ok((key, details))
    }

    pub async fn read(
        &self,
        computer: &str,
        artifact: &str,
        version: u32,
        offset: u64,
    ) -> Result<Vec<u8>, ReadProblem> {
        let reading = self.reading().await?;
        let place = Place {
            owner: reading.signed_in.account.clone(),
            gateway: computer.to_owned(),
            artifact: artifact.to_owned(),
        };
        let piece = match self.read_once(&reading, &place, version, offset).await {
            Err(ReadProblem::CopyNotFound) => {
                self.held().whole = None;
                self.read_once(&reading, &place, version, offset).await
            }
            done => done,
        }?;
        self.still(&reading).await?;
        Ok(piece)
    }

    async fn whole(&self, reading: &Reading, place: &Place) -> Result<Whole, ReadProblem> {
        let now_ms = self.ports.clock.now_ms();
        let held = self.held().whole.clone().filter(|one| {
            one.place == *place && (one.at_ms..one.at_ms + WHOLE_LASTS_MS).contains(&now_ms)
        });
        if let Some(whole) = held {
            return Ok(whole);
        }
        let service = &self.ports.service;
        let copy = service.copy(&reading.signed_in, place).await?;
        let copy: Copy = copy.ok_or(ReadProblem::CopyNotFound)?;
        let known = self.known_key(&place.owner, &copy.key);
        let opened = self.ports.open_whole(place, &copy, known).await?;
        let (key, details) = self.trusted(reading, &place.owner, opened)?;
        let whole = Whole {
            at_ms: now_ms,
            place: place.clone(),
            copy: Arc::new(copy),
            details: Arc::new(details),
            key,
        };
        let mut held = self.held();
        if held.forgotten == reading.forgotten {
            held.whole = Some(whole.clone());
        }
        Ok(whole)
    }

    async fn read_once(
        &self,
        reading: &Reading,
        place: &Place,
        version: u32,
        offset: u64,
    ) -> Result<Vec<u8>, ReadProblem> {
        let Whole {
            copy, details, key, ..
        } = self.whole(reading, place).await?;
        let (index, file) = details.content(version).ok_or(ReadProblem::CopyNotFound)?;
        if offset > file.bytes {
            return Err(ReadProblem::InvalidRequest);
        }
        let ranges = details.part_ranges();
        let first = ranges.get(index).ok_or(ReadProblem::Unreadable)?.start;
        let mut piece = Vec::with_capacity(MOST_READ_BYTES);
        let end = file.bytes.min(offset + MOST_READ_BYTES as u64);
        let mut at = offset;
        while at < end {
            let nth = at / PART_BYTES;
            let expected = (file.bytes - nth * PART_BYTES).min(PART_BYTES);
            let index = usize::try_from(nth).map_err(|_| ReadProblem::InvalidRequest)?;
            let part = copy
                .parts
                .get(first + index)
                .ok_or(ReadProblem::Unreadable)?;
            let plain = self.part(reading, place, &key, part).await?;
            if plain.len() as u64 != expected {
                return Err(ReadProblem::Unreadable);
            }
            let from = (at % PART_BYTES) as usize;
            let to = plain.len().min(from + (end - at) as usize);
            piece.extend_from_slice(&plain[from..to]);
            at += (to - from) as u64;
        }
        Ok(piece)
    }

    async fn part(
        &self,
        reading: &Reading,
        place: &Place,
        key: &CopyKey,
        part: &CopyPart,
    ) -> Result<Plain, ReadProblem> {
        let known = {
            let held = self.held();
            let same = held
                .part
                .as_ref()
                .filter(|one| one.place == *place && one.digest == part.digest);
            same.map(|one| one.plain.clone())
        };
        if let Some(plain) = known {
            return Ok(plain);
        }
        let service = &self.ports.service;
        let sealed = service
            .part(&reading.signed_in, place, &part.digest)
            .await?;
        let plain =
            open_part(place, key.pair(), part, &sealed).map_err(|_| ReadProblem::Unreadable)?;
        let plain = Arc::new(plain);
        let mut held = self.held();
        if held.forgotten == reading.forgotten {
            held.part = Some(Part {
                place: place.clone(),
                digest: part.digest.clone(),
                plain: plain.clone(),
            });
        }
        Ok(plain)
    }
}
