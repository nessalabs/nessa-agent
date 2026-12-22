use super::{Fault, Faults};
use crate::application::{DocVersions, NewVersion, NewestVersion, VersionRefusal};
use crate::domain::DocId;
use async_trait::async_trait;
use std::collections::HashMap;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

#[derive(Clone, Default)]
struct Kept {
    texts: Vec<Arc<str>>,
    made: Vec<(u64, u32)>,
    versions: Vec<NewVersion>,
    deleted: bool,
}

#[derive(Clone)]
pub struct MemoryVersions {
    pub faults: Faults,
    cap: Arc<AtomicUsize>,
    docs: Arc<Mutex<HashMap<DocId, Kept>>>,
}

impl MemoryVersions {
    pub fn new(cap: usize) -> Self {
        Self {
            faults: Faults::default(),
            cap: Arc::new(AtomicUsize::new(cap)),
            docs: Arc::default(),
        }
    }

    pub fn raise_cap(&self, cap: usize) {
        self.cap.store(cap, Ordering::SeqCst);
    }

    fn cap(&self) -> usize {
        self.cap.load(Ordering::SeqCst)
    }

    pub fn publish(&self, doc: &DocId, text: &str) {
        let mut docs = self.lock();
        docs.entry(doc.clone()).or_default().texts.push(text.into());
    }

    pub fn delete(&self, doc: &DocId) {
        if let Some(kept) = self.lock().get_mut(doc) {
            kept.deleted = true;
        }
    }

    pub fn texts(&self, doc: &DocId) -> Vec<String> {
        let docs = self.lock();
        let texts = docs.get(doc).map(|kept| kept.texts.as_slice());
        let texts = texts.unwrap_or_default().iter();
        texts.map(|text| text.to_string()).collect()
    }

    pub fn recorded(&self, doc: &DocId) -> Vec<NewVersion> {
        let docs = self.lock();
        docs.get(doc)
            .map(|kept| kept.versions.clone())
            .unwrap_or_default()
    }

    fn lock(&self) -> MutexGuard<'_, HashMap<DocId, Kept>> {
        self.docs.lock().unwrap_or_else(PoisonError::into_inner)
    }

    async fn reach(&self) -> Result<bool, VersionRefusal> {
        match self.faults.take().await {
            Some(Fault::Offline | Fault::Malformed) => Err(VersionRefusal::Unavailable),
            Some(Fault::AnswerLost) => Ok(false),
            _ => Ok(true),
        }
    }

    fn with<T>(
        &self,
        doc: &DocId,
        step: impl FnOnce(&mut Kept) -> Result<T, VersionRefusal>,
    ) -> Result<T, VersionRefusal> {
        let mut docs = self.lock();
        match docs.get_mut(doc) {
            Some(kept) if !kept.deleted => step(kept),
            _ => Err(VersionRefusal::Gone),
        }
    }
}

fn number(count: usize) -> Result<u32, VersionRefusal> {
    u32::try_from(count).map_err(|_| VersionRefusal::Capped)
}

#[async_trait]
impl DocVersions for MemoryVersions {
    async fn newest(&self, doc: &DocId) -> Result<NewestVersion, VersionRefusal> {
        let answers = self.reach().await?;
        let newest = self.with(doc, |kept| {
            Ok(NewestVersion {
                version: number(kept.texts.len())?,
                text: kept
                    .texts
                    .last()
                    .map(|text| text.to_string())
                    .unwrap_or_default(),
            })
        });
        answers
            .then_some(newest)
            .ok_or(VersionRefusal::Unavailable)?
    }

    async fn left(&self, doc: &DocId) -> Result<u32, VersionRefusal> {
        self.reach().await?;
        self.with(doc, |kept| {
            number(self.cap().saturating_sub(kept.texts.len()))
        })
    }

    async fn record(&self, doc: &DocId, version: NewVersion) -> Result<u32, VersionRefusal> {
        let answers = self.reach().await?;
        let recorded = self.with(doc, |kept| {
            if let Some((_, made)) = kept.made.iter().find(|(seq, _)| *seq == version.seq) {
                return Ok(*made);
            }
            let newest = number(kept.texts.len())?;
            if version.base != newest {
                return Err(VersionRefusal::MovedOn);
            }
            if kept.texts.last() == Some(&version.text) {
                kept.made.push((version.seq, newest));
                return Ok(newest);
            }
            if kept.texts.len() >= self.cap() {
                return Err(VersionRefusal::Capped);
            }
            kept.texts.push(version.text.clone());
            kept.made.push((version.seq, newest + 1));
            kept.versions.push(version);
            Ok(newest + 1)
        });
        answers
            .then_some(recorded)
            .ok_or(VersionRefusal::Unavailable)?
    }
}
