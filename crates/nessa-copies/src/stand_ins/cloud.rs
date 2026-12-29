use super::{Fault, Faults, KeyRecords};
use crate::application::SignedIn;
use crate::application::{contents_digest, digest_of};
use crate::application::{CopyService, NewPart, Signature, Unsigned};
use crate::domain::{CloudProblem, Place};
use async_trait::async_trait;
use nessa_cloud_contract::{
    Copy, CopyEntry, CopyPage, CopyPart, CopyShelf, CopyShelfPage, SaveCopyRequest, StartedCopy,
};
use nessa_copies_core::files::MOST_PARTS;
use serde::{de::DeserializeOwned, Serialize};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

type At = (String, String);

#[derive(Clone, Copy, Default)]
struct Shelf {
    run: u64,
    open: bool,
}

#[derive(Clone, Copy, Default)]
struct Attempts {
    newest: u64,
    last_revision: Option<u64>,
}

#[derive(Clone)]
struct Part {
    key_version: u32,
    sealed: Vec<u8>,
}

#[derive(Clone)]
pub struct Kept {
    shelves: BTreeMap<String, Shelf>,
    attempts: BTreeMap<At, Attempts>,
    copies: BTreeMap<At, Copy>,
    parts: BTreeMap<At, BTreeMap<String, Part>>,
    remembered: HashMap<String, (String, serde_json::Value)>,
    allowed_bytes: u64,
    page: usize,
    now_ms: u64,
    parts_sent: usize,
}

type Late = Box<dyn FnOnce(&mut Kept, &dyn KeyRecords) + Send>;

pub struct StandInCloud {
    pub faults: Faults,
    account: String,
    keys: Arc<dyn KeyRecords>,
    kept: Mutex<Kept>,
    late: Mutex<Vec<Late>>,
}

fn refused(code: &'static str) -> CloudProblem {
    CloudProblem::Refused { code }
}

fn at(place: &Place) -> At {
    (place.gateway.clone(), place.artifact.clone())
}

impl Kept {
    fn once<T: Serialize + DeserializeOwned>(
        &mut self,
        request: &str,
        what: String,
        work: impl FnOnce(&mut Self) -> Result<T, CloudProblem>,
    ) -> Result<T, CloudProblem> {
        if let Some((asked, answer)) = self.remembered.get(request) {
            if *asked != what {
                return Err(refused("request_reused"));
            }
            return serde_json::from_value(answer.clone()).map_err(|_| CloudProblem::Malformed);
        }
        let answer = work(self)?;
        let kept = serde_json::to_value(&answer).map_err(|_| CloudProblem::Malformed)?;
        self.remembered.insert(request.to_owned(), (what, kept));
        Ok(answer)
    }

    fn is_open(&self, gateway: &str, run: u64) -> Result<(), CloudProblem> {
        let shelf = self.shelves.get(gateway).copied().unwrap_or_default();
        if shelf.open && shelf.run == run {
            Ok(())
        } else {
            Err(CloudProblem::CopiesStopped)
        }
    }

    fn saved_parts(&self, at: &At) -> HashSet<&str> {
        let copy = self.copies.get(at);
        copy.into_iter()
            .flat_map(|copy| &copy.parts)
            .map(|part| part.digest.as_str())
            .collect()
    }

    fn bytes(&self) -> u64 {
        let counted = |(at, parts): (&At, &BTreeMap<String, Part>)| {
            let saved = self.saved_parts(at);
            let (mut in_use, mut waiting) = (0, 0);
            for (digest, part) in parts {
                let bytes = part.sealed.len() as u64;
                if saved.contains(digest.as_str()) {
                    in_use += bytes;
                } else {
                    waiting += bytes;
                }
            }
            u64::max(in_use, waiting)
        };
        self.parts.iter().map(counted).sum()
    }

    fn fits(&self, before: u64) -> bool {
        self.bytes() <= self.allowed_bytes.max(before)
    }

    fn keep_saved_parts(&mut self, at: &At) {
        let saved: Vec<String> = self
            .copies
            .get(at)
            .map(|copy| copy.parts.iter().map(|part| part.digest.clone()).collect())
            .unwrap_or_default();
        if let Some(parts) = self.parts.get_mut(at) {
            parts.retain(|digest, _| saved.contains(digest));
        }
    }

    fn shelf_of(&self, gateway: &str, shelf: &Shelf) -> CopyShelf {
        let mine = || self.copies.iter().filter(|(at, _)| at.0 == gateway);
        CopyShelf {
            gateway: gateway.to_owned(),
            run: shelf.run,
            copies: mine().count() as u32,
            bytes: mine()
                .flat_map(|(_, copy)| &copy.parts)
                .map(|part| part.bytes)
                .sum(),
        }
    }
}

fn save(
    kept: &mut Kept,
    keys: &dyn KeyRecords,
    place: &Place,
    save: &SaveCopyRequest,
) -> Result<Copy, CloudProblem> {
    kept.is_open(&place.gateway, save.run)?;
    let at = at(place);
    let attempts = kept.attempts.get(&at).copied().unwrap_or_default();
    if attempts.last_revision != save.revision {
        return Err(match attempts.last_revision {
            None => CloudProblem::NotFound,
            Some(_) => CloudProblem::Changed,
        });
    }
    if attempts.newest != save.attempt {
        return Err(CloudProblem::AttemptReplaced);
    }
    match keys.newest(&save.key.key) {
        None => return Err(CloudProblem::NotFound),
        Some(newest) if newest != save.key.version => return Err(CloudProblem::KeyReplaced),
        Some(_) => {}
    }
    if keys.account_version() != save.account_key_version {
        return Err(CloudProblem::AccountKeyReplaced);
    }
    let parts = kept.parts.entry(at.clone()).or_default();
    let is_there = |part: &CopyPart| {
        parts.get(&part.digest).is_some_and(|held| {
            held.key_version == save.key.version && held.sealed.len() as u64 == part.bytes
        })
    };
    if save.parts.len() > MOST_PARTS as usize || !save.parts.iter().all(is_there) {
        return Err(CloudProblem::PartsMissing);
    }
    let revision = attempts.last_revision.unwrap_or_default() + 1;
    let contents = contents_digest(&save.parts).map_err(|_| refused("invalid_request"))?;
    let unsigned = Unsigned {
        place,
        revision,
        key: &save.key,
        details: &save.details,
        contents: &contents,
    };
    let signature = Signature {
        account_key_version: save.account_key_version,
        signature: save.signature.clone(),
    };
    if !keys.accepts(unsigned, &signature) {
        return Err(refused("proof_refused"));
    }
    let copy = Copy {
        owner: place.owner.clone(),
        gateway: place.gateway.clone(),
        artifact: place.artifact.clone(),
        revision,
        key: save.key.clone(),
        details: save.details.clone(),
        account_key_version: save.account_key_version,
        signature: save.signature.clone(),
        saved_at_ms: kept.now_ms,
        parts: save.parts.clone(),
    };
    let bytes_before = kept.bytes();
    let parts_before = kept.parts.get(&at).cloned();
    let copy_before = kept.copies.insert(at.clone(), copy.clone());
    kept.keep_saved_parts(&at);
    if !kept.fits(bytes_before) {
        kept.parts
            .insert(at.clone(), parts_before.unwrap_or_default());
        match copy_before {
            Some(copy) => kept.copies.insert(at, copy),
            None => kept.copies.remove(&at),
        };
        return Err(CloudProblem::LimitReached);
    }
    kept.attempts.insert(
        at,
        Attempts {
            newest: attempts.newest,
            last_revision: Some(revision),
        },
    );
    Ok(copy)
}

impl StandInCloud {
    pub fn new(account: &str, keys: Arc<dyn KeyRecords>) -> Self {
        Self {
            faults: Faults::default(),
            account: account.to_owned(),
            keys,
            kept: Mutex::new(Kept {
                shelves: BTreeMap::new(),
                attempts: BTreeMap::new(),
                copies: BTreeMap::new(),
                parts: BTreeMap::new(),
                remembered: HashMap::new(),
                allowed_bytes: u64::MAX,
                page: 2,
                now_ms: 1,
                parts_sent: 0,
            }),
            late: Mutex::default(),
        }
    }

    fn lock(&self) -> MutexGuard<'_, Kept> {
        self.kept.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn late(&self) -> MutexGuard<'_, Vec<Late>> {
        self.late.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn late_requests_arrive(&self) {
        let late = std::mem::take(&mut *self.late());
        let mut kept = self.lock();
        for request in late {
            request(&mut kept, &*self.keys);
        }
    }

    pub fn allow_bytes(&self, bytes: u64) {
        self.lock().allowed_bytes = bytes;
    }

    pub fn forget_requests(&self) {
        self.lock().remembered.clear();
    }

    pub fn is_open(&self, gateway: &str) -> bool {
        self.lock().shelves.get(gateway).is_some_and(|one| one.open)
    }

    pub fn copy_at(&self, gateway: &str, artifact: &str) -> Option<Copy> {
        let at = (gateway.to_owned(), artifact.to_owned());
        self.lock().copies.get(&at).cloned()
    }

    pub fn put_back(&self, copy: Copy) {
        let at = (copy.gateway.clone(), copy.artifact.clone());
        self.lock().copies.insert(at, copy);
    }

    pub fn change_part(&self, gateway: &str, artifact: &str, digest: &str) {
        let at = (gateway.to_owned(), artifact.to_owned());
        let mut kept = self.lock();
        let part = kept.parts.get_mut(&at).and_then(|all| all.get_mut(digest));
        if let Some(last) = part.and_then(|part| part.sealed.last_mut()) {
            *last ^= 1;
        }
    }

    pub fn backup(&self) -> Kept {
        self.lock().clone()
    }

    pub fn restore(&self, backup: Kept) {
        *self.lock() = backup;
    }

    pub fn lose_copy(&self, gateway: &str, artifact: &str) {
        let at = (gateway.to_owned(), artifact.to_owned());
        self.lock().copies.remove(&at);
    }

    pub fn copies_held(&self) -> usize {
        self.lock().copies.len()
    }

    pub fn parts_sent(&self) -> usize {
        self.lock().parts_sent
    }

    async fn call<T: Send + 'static>(
        &self,
        signed_in: &SignedIn,
        work: impl FnOnce(&mut Kept, &dyn KeyRecords) -> Result<T, CloudProblem> + Send + 'static,
    ) -> Result<T, CloudProblem> {
        if signed_in.account != self.account {
            return Err(CloudProblem::SignInRequired);
        }
        match self.faults.next().await {
            Some(Fault::Refuse) => Err(CloudProblem::Unavailable),
            Some(Fault::ArriveLate) => {
                self.late().push(Box::new(move |kept, keys| {
                    drop(work(kept, keys));
                }));
                Err(CloudProblem::Unavailable)
            }
            Some(Fault::LoseAnswer) => {
                let _ = work(&mut self.lock(), &*self.keys);
                Err(CloudProblem::Unavailable)
            }
            Some(Fault::Malformed) => {
                let _ = work(&mut self.lock(), &*self.keys);
                Err(CloudProblem::Malformed)
            }
            Some(Fault::HangAfter) => {
                let _ = work(&mut self.lock(), &*self.keys);
                std::future::pending().await
            }
            Some(Fault::HangBefore | Fault::Slow(_)) | None => work(&mut self.lock(), &*self.keys),
        }
    }
}

fn page_of<T>(
    all: impl Iterator<Item = (String, T)>,
    after: Option<&str>,
    limit: usize,
) -> (Vec<T>, Option<String>) {
    let mut items = Vec::new();
    let mut last: Option<String> = None;
    for (id, item) in all.filter(|(id, _)| after.is_none_or(|after| id.as_str() > after)) {
        if items.len() == limit {
            return (items, last);
        }
        items.push(item);
        last = Some(id);
    }
    (items, None)
}

#[async_trait]
impl CopyService for StandInCloud {
    async fn shelves(
        &self,
        signed_in: &SignedIn,
        after: Option<&str>,
    ) -> Result<CopyShelfPage, CloudProblem> {
        let after = after.map(str::to_owned);
        self.call(signed_in, move |kept, _| {
            let open = kept
                .shelves
                .iter()
                .filter(|(_, shelf)| shelf.open)
                .map(|(gateway, shelf)| (gateway.clone(), kept.shelf_of(gateway, shelf)));
            let (items, next) = page_of(open, after.as_deref(), kept.page);
            Ok(CopyShelfPage { items, next })
        })
        .await
    }

    async fn start_copies(
        &self,
        signed_in: &SignedIn,
        request: &str,
    ) -> Result<CopyShelf, CloudProblem> {
        let (gateway, request) = (signed_in.gateway.clone(), request.to_owned());
        self.call(signed_in, move |kept, _| {
            kept.once(&request, format!("start {gateway}"), |kept| {
                let shelf = kept.shelves.entry(gateway.clone()).or_default();
                shelf.run += 1;
                shelf.open = true;
                let shelf = *shelf;
                Ok(kept.shelf_of(&gateway, &shelf))
            })
        })
        .await
    }

    async fn stop_copies(
        &self,
        signed_in: &SignedIn,
        gateway: &str,
        run: u64,
        request: &str,
    ) -> Result<(), CloudProblem> {
        let (gateway, request) = (gateway.to_owned(), request.to_owned());
        self.call(signed_in, move |kept, _| {
            kept.once(&request, format!("stop {gateway} {run}"), |kept| {
                let shelf = kept
                    .shelves
                    .get_mut(&gateway)
                    .ok_or(CloudProblem::NotFound)?;
                if shelf.run != run {
                    return Err(CloudProblem::Changed);
                }
                shelf.open = false;
                kept.copies.retain(|at, _| at.0 != gateway);
                kept.parts.retain(|at, _| at.0 != gateway);
                Ok(())
            })
        })
        .await
    }

    async fn copies(
        &self,
        signed_in: &SignedIn,
        gateway: Option<&str>,
        after: Option<&str>,
    ) -> Result<CopyPage, CloudProblem> {
        let (gateway, after) = (gateway.map(str::to_owned), after.map(str::to_owned));
        self.call(signed_in, move |kept, _| {
            let mine = kept
                .copies
                .iter()
                .filter(|(at, _)| gateway.as_ref().is_none_or(|gateway| at.0 == *gateway))
                .map(|(at, copy)| {
                    let entry = CopyEntry {
                        owner: copy.owner.clone(),
                        gateway: copy.gateway.clone(),
                        artifact: copy.artifact.clone(),
                        revision: copy.revision,
                        key: copy.key.clone(),
                        details: copy.details.clone(),
                        account_key_version: copy.account_key_version,
                        signature: copy.signature.clone(),
                        saved_at_ms: copy.saved_at_ms,
                        contents: contents_digest(&copy.parts).unwrap_or_default(),
                        bytes: copy.parts.iter().map(|part| part.bytes).sum(),
                    };
                    (format!("{}/{}", at.0, at.1), entry)
                });
            let (items, next) = page_of(mine, after.as_deref(), kept.page);
            Ok(CopyPage { items, next })
        })
        .await
    }

    async fn copy(
        &self,
        signed_in: &SignedIn,
        place: &Place,
    ) -> Result<Option<Copy>, CloudProblem> {
        let at = at(place);
        self.call(signed_in, move |kept, _| Ok(kept.copies.get(&at).cloned()))
            .await
    }

    async fn start_copy(
        &self,
        signed_in: &SignedIn,
        place: &Place,
        run: u64,
        request: &str,
    ) -> Result<StartedCopy, CloudProblem> {
        let (place, request) = (place.clone(), request.to_owned());
        self.call(signed_in, move |kept, _| {
            kept.once(&request, format!("begin {place:?} {run}"), |kept| {
                kept.is_open(&place.gateway, run)?;
                let at = at(&place);
                kept.keep_saved_parts(&at);
                let attempts = kept.attempts.entry(at).or_default();
                attempts.newest += 1;
                Ok(StartedCopy {
                    attempt: attempts.newest,
                    revision: attempts.last_revision,
                })
            })
        })
        .await
    }

    async fn save_copy(
        &self,
        signed_in: &SignedIn,
        place: &Place,
        request: &SaveCopyRequest,
    ) -> Result<Copy, CloudProblem> {
        let (place, request) = (place.clone(), request.clone());
        self.call(signed_in, move |kept, keys| {
            let what = format!("save {place:?} {request:?}");
            kept.once(&request.request_id.clone(), what, |kept| {
                save(kept, keys, &place, &request)
            })
        })
        .await
    }

    async fn remove_copy(
        &self,
        signed_in: &SignedIn,
        place: &Place,
        revision: u64,
        request: &str,
    ) -> Result<(), CloudProblem> {
        let (place, request) = (place.clone(), request.to_owned());
        self.call(signed_in, move |kept, _| {
            kept.once(&request, format!("remove {place:?} {revision}"), |kept| {
                let at = at(&place);
                let copy = kept.copies.get(&at).ok_or(CloudProblem::NotFound)?;
                if copy.revision != revision {
                    return Err(CloudProblem::Changed);
                }
                kept.copies.remove(&at);
                kept.parts.remove(&at);
                let attempts = kept.attempts.entry(at).or_default();
                attempts.newest += 1;
                attempts.last_revision = Some(revision + 1);
                Ok(())
            })
        })
        .await
    }

    async fn put_part(
        &self,
        signed_in: &SignedIn,
        place: &Place,
        part: NewPart<'_>,
    ) -> Result<(), CloudProblem> {
        let at = at(place);
        let (run, attempt, key_version) = (part.run, part.attempt, part.key_version);
        let (digest, sealed) = (part.digest.to_owned(), part.sealed.to_vec());
        self.call(signed_in, move |kept, _| {
            if digest_of(&sealed) != digest {
                return Err(refused("wrong_digest"));
            }
            kept.is_open(&at.0, run)?;
            let newest = kept.attempts.get(&at).copied().unwrap_or_default().newest;
            if newest != attempt {
                return Err(CloudProblem::AttemptReplaced);
            }
            let parts = kept.parts.get(&at);
            if parts.is_some_and(|parts| parts.contains_key(&digest)) {
                return Ok(());
            }
            let saved = kept.saved_parts(&at);
            let waiting = parts.map_or(0, |parts| {
                let is_waiting = |digest: &&String| !saved.contains(digest.as_str());
                parts.keys().filter(is_waiting).count()
            });
            if waiting >= MOST_PARTS as usize {
                return Err(refused("invalid_request"));
            }
            let bytes_before = kept.bytes();
            let part = Part {
                key_version,
                sealed,
            };
            let parts = kept.parts.entry(at.clone()).or_default();
            parts.insert(digest.clone(), part);
            if !kept.fits(bytes_before) {
                if let Some(parts) = kept.parts.get_mut(&at) {
                    parts.remove(&digest);
                }
                return Err(CloudProblem::LimitReached);
            }
            kept.parts_sent += 1;
            Ok(())
        })
        .await
    }

    async fn part(
        &self,
        signed_in: &SignedIn,
        place: &Place,
        digest: &str,
    ) -> Result<Vec<u8>, CloudProblem> {
        let (at, digest) = (at(place), digest.to_owned());
        self.call(signed_in, move |kept, _| {
            let parts = kept.parts.get(&at).ok_or(CloudProblem::NotFound)?;
            let part = parts.get(&digest).ok_or(CloudProblem::NotFound)?;
            Ok(part.sealed.clone())
        })
        .await
    }
}
