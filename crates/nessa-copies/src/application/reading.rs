use super::sealing::{contents_digest, open_details, open_part, SealedDetails};
use super::{CopyKey, CopyPorts, Signature, Unsigned};
use crate::domain::{CloudProblem, KeyProblem, Place, SignedIn, StoreProblem};
use nessa_cloud_contract::{Copy, CopyEntry, KeyRef};
use nessa_copies_core::files::PART_BYTES;
use std::sync::{Arc, Mutex as StdMutex, PoisonError};
use zeroize::Zeroizing;

pub const MOST_READ_BYTES: usize = 256 * 1024;
const MOST_KEYS_HELD: usize = 256;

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
            KeyProblem::Changing | KeyProblem::Unavailable => Self::CloudUnavailable,
            KeyProblem::NotFound => Self::CopyNotFound,
            KeyProblem::NotTrusted => Self::Unreadable,
        }
    }
}

impl From<StoreProblem> for ReadProblem {
    fn from(_: StoreProblem) -> Self {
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

struct Held {
    place: Place,
    digest: String,
    plain: Arc<Zeroizing<Vec<u8>>>,
}

pub struct CopyReader {
    ports: CopyPorts,
    keys: StdMutex<Vec<(String, CopyKey)>>,
    held: StdMutex<Option<Held>>,
}

impl CopyReader {
    pub fn new(ports: CopyPorts) -> Self {
        Self {
            ports,
            keys: StdMutex::default(),
            held: StdMutex::default(),
        }
    }

    pub fn forget(&self) {
        self.keys
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clear();
        *self.held.lock().unwrap_or_else(PoisonError::into_inner) = None;
    }

    async fn signed_in(&self) -> Result<SignedIn, ReadProblem> {
        let signed_in = self.ports.sign_ins.current().await?;
        signed_in.ok_or(ReadProblem::NotConnected)
    }

    pub async fn computers(
        &self,
        after: Option<&str>,
    ) -> Result<(Vec<CopyComputer>, Option<String>), ReadProblem> {
        let signed_in = self.signed_in().await?;
        let page = self.ports.service.shelves(&signed_in, after).await?;
        let computers = page
            .items
            .into_iter()
            .filter(|one| one.gateway != signed_in.gateway)
            .map(|one| CopyComputer {
                computer: one.gateway,
                copies: one.copies.into(),
            })
            .collect();
        Ok((computers, page.next))
    }

    pub async fn list(
        &self,
        computer: &str,
        after: Option<&str>,
    ) -> Result<(Vec<CopyRow>, Option<String>), ReadProblem> {
        let signed_in = self.signed_in().await?;
        let page = self
            .ports
            .service
            .copies(&signed_in, Some(computer), after)
            .await?;
        if page.items.is_empty() && page.next.is_none() && after.is_none() {
            self.expect_computer(&signed_in, computer).await?;
        }
        let mut rows = Vec::with_capacity(page.items.len());
        for entry in page.items {
            if entry.gateway != computer || entry.owner != signed_in.account {
                return Err(ReadProblem::CloudUnavailable);
            }
            match self.row(&signed_in, &entry).await {
                Ok(row) => rows.push(row),
                Err(ReadProblem::Unreadable | ReadProblem::CopyNotFound) => {
                    tracing::warn!(artifact = %entry.artifact, "cloud copies: a copy can't be read");
                }
                Err(problem) => return Err(problem),
            }
        }
        Ok((rows, page.next))
    }

    async fn expect_computer(
        &self,
        signed_in: &SignedIn,
        computer: &str,
    ) -> Result<(), ReadProblem> {
        let mut after: Option<String> = None;
        loop {
            let page = self
                .ports
                .service
                .shelves(signed_in, after.as_deref())
                .await?;
            if page.items.iter().any(|one| one.gateway == computer) {
                return Ok(());
            }
            if page.next.is_none() || page.next == after {
                return Err(ReadProblem::ComputerNotFound);
            }
            after = page.next;
        }
    }

    async fn row(&self, signed_in: &SignedIn, entry: &CopyEntry) -> Result<CopyRow, ReadProblem> {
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
        let (_, details) = self.open(signed_in, unsigned, &signature).await?;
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

    async fn open(
        &self,
        signed_in: &SignedIn,
        copy: Unsigned<'_>,
        signature: &Signature,
    ) -> Result<(CopyKey, SealedDetails), ReadProblem> {
        if copy.place.owner != signed_in.account {
            return Err(ReadProblem::Unreadable);
        }
        if !self.ports.keys.is_signed(copy, signature).await? {
            return Err(ReadProblem::Unreadable);
        }
        let key = self.key(&copy.place.owner, copy.key).await?;
        let details = open_details(
            copy.place,
            key.pair(),
            copy.revision,
            copy.contents,
            copy.details,
        )
        .map_err(|_| ReadProblem::Unreadable)?;
        if !self.ports.store.saw(copy.place, copy.revision).await? {
            return Err(ReadProblem::Unreadable);
        }
        Ok((key, details))
    }

    async fn key(&self, owner: &str, key: &KeyRef) -> Result<CopyKey, ReadProblem> {
        let held = {
            let keys = self.keys.lock().unwrap_or_else(PoisonError::into_inner);
            keys.iter()
                .find(|(of, held)| of == owner && held.key == *key)
                .map(|(_, held)| held.clone())
        };
        if let Some(held) = held {
            return Ok(held);
        }
        let opened = self.ports.keys.open_key(owner, key).await?;
        let mut keys = self.keys.lock().unwrap_or_else(PoisonError::into_inner);
        if keys.len() >= MOST_KEYS_HELD {
            keys.remove(0);
        }
        keys.push((owner.to_owned(), opened.clone()));
        Ok(opened)
    }

    pub async fn read(
        &self,
        computer: &str,
        artifact: &str,
        version: u32,
        offset: u64,
    ) -> Result<Vec<u8>, ReadProblem> {
        let signed_in = self.signed_in().await?;
        let place = Place {
            owner: signed_in.account.clone(),
            gateway: computer.to_owned(),
            artifact: artifact.to_owned(),
        };
        match self.read_once(&signed_in, &place, version, offset).await {
            Err(ReadProblem::CopyNotFound) => {
                self.read_once(&signed_in, &place, version, offset).await
            }
            done => done,
        }
    }

    async fn read_once(
        &self,
        signed_in: &SignedIn,
        place: &Place,
        version: u32,
        offset: u64,
    ) -> Result<Vec<u8>, ReadProblem> {
        let copy: Copy = self
            .ports
            .service
            .copy(signed_in, place)
            .await?
            .ok_or(ReadProblem::CopyNotFound)?;
        let contents = contents_digest(&copy.parts).map_err(|_| ReadProblem::Unreadable)?;
        let unsigned = Unsigned {
            place,
            revision: copy.revision,
            key: &copy.key,
            details: &copy.details,
            contents: &contents,
        };
        let signature = Signature {
            account_key_version: copy.account_key_version,
            signature: copy.signature.clone(),
        };
        let (key, details) = self.open(signed_in, unsigned, &signature).await?;
        if !details.is_whole(copy.parts.len()) {
            return Err(ReadProblem::Unreadable);
        }
        let (index, file) = details.content(version).ok_or(ReadProblem::CopyNotFound)?;
        if offset > file.bytes {
            return Err(ReadProblem::InvalidRequest);
        }
        if offset == file.bytes {
            return Ok(Vec::new());
        }
        let ranges = details.part_ranges();
        let first = ranges.get(index).ok_or(ReadProblem::Unreadable)?.start;
        let nth = usize::try_from(offset / PART_BYTES).map_err(|_| ReadProblem::InvalidRequest)?;
        let part = copy.parts.get(first + nth).ok_or(ReadProblem::Unreadable)?;
        let plain = match self.held(place, &part.digest) {
            Some(plain) => plain,
            None => {
                let sealed = self
                    .ports
                    .service
                    .part(signed_in, place, &part.digest)
                    .await?;
                let plain = open_part(place, key.pair(), part, &sealed)
                    .map_err(|_| ReadProblem::Unreadable)?;
                self.hold(place, &part.digest, plain)
            }
        };
        let expected = (file.bytes - nth as u64 * PART_BYTES).min(PART_BYTES);
        if plain.len() as u64 != expected {
            return Err(ReadProblem::Unreadable);
        }
        let from = (offset % PART_BYTES) as usize;
        let to = plain.len().min(from + MOST_READ_BYTES);
        Ok(plain[from..to].to_vec())
    }

    fn held(&self, place: &Place, digest: &str) -> Option<Arc<Zeroizing<Vec<u8>>>> {
        let held = self.held.lock().unwrap_or_else(PoisonError::into_inner);
        held.as_ref()
            .filter(|held| held.place == *place && held.digest == digest)
            .map(|held| held.plain.clone())
    }

    fn hold(
        &self,
        place: &Place,
        digest: &str,
        plain: Zeroizing<Vec<u8>>,
    ) -> Arc<Zeroizing<Vec<u8>>> {
        let plain = Arc::new(plain);
        *self.held.lock().unwrap_or_else(PoisonError::into_inner) = Some(Held {
            place: place.clone(),
            digest: digest.to_owned(),
            plain: plain.clone(),
        });
        plain
    }
}
