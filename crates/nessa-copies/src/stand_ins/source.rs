use super::{Fault, Faults};
use crate::application::{CopySource, OwnedArtifact, SourceArtifact, SourceVersion};
use crate::domain::SourceProblem;
use async_trait::async_trait;
use std::collections::BTreeMap;
use std::sync::{Mutex, MutexGuard, PoisonError};

#[derive(Clone)]
struct Kept {
    person: String,
    artifact: SourceArtifact,
    contents: BTreeMap<u32, Vec<u8>>,
    shared_with: Vec<String>,
    is_unreadable: bool,
}

#[derive(Default)]
pub struct MemorySource {
    pub faults: Faults,
    kept: Mutex<BTreeMap<String, Kept>>,
}

impl MemorySource {
    fn lock(&self) -> MutexGuard<'_, BTreeMap<String, Kept>> {
        self.kept.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn write(&self, person: &str, artifact: &str, bytes: Vec<u8>) -> u32 {
        let mut kept = self.lock();
        let one = kept.entry(artifact.to_owned()).or_insert_with(|| Kept {
            person: person.to_owned(),
            artifact: SourceArtifact {
                change: 0,
                conversation: None,
                chat_title: None,
                oldest_first: Vec::new(),
                comments: None,
            },
            contents: BTreeMap::new(),
            shared_with: Vec::new(),
            is_unreadable: false,
        });
        let number = one.artifact.oldest_first.len() as u32 + 1;
        one.artifact.change += 1;
        one.artifact.oldest_first.push(SourceVersion {
            number,
            name: format!("{artifact}.md"),
            mime_type: "text/markdown".into(),
            bytes: bytes.len() as u64,
            recorded_at_ms: u64::from(number),
        });
        one.contents.insert(number, bytes);
        number
    }

    pub fn comment(&self, artifact: &str, comments: &[u8]) {
        if let Some(one) = self.lock().get_mut(artifact) {
            one.artifact.change += 1;
            one.artifact.comments = Some(comments.to_vec());
        }
    }

    pub fn give(&self, artifact: &str, person: &str) {
        if let Some(one) = self.lock().get_mut(artifact) {
            one.artifact.change += 1;
            one.person = person.to_owned();
        }
    }

    pub fn share(&self, artifact: &str, person: &str) {
        if let Some(one) = self.lock().get_mut(artifact) {
            one.shared_with.push(person.to_owned());
        }
    }

    pub fn make_readable(&self, artifact: &str, is_readable: bool) {
        if let Some(one) = self.lock().get_mut(artifact) {
            one.is_unreadable = !is_readable;
        }
    }

    pub fn delete(&self, artifact: &str) {
        self.lock().remove(artifact);
    }

    async fn check(&self) -> Result<(), SourceProblem> {
        match self.faults.next().await {
            None => Ok(()),
            Some(Fault::HangAfter) => std::future::pending().await,
            Some(_) => Err(SourceProblem::Unavailable("stand-in".into())),
        }
    }
}

#[async_trait]
impl CopySource for MemorySource {
    async fn owned(
        &self,
        person: &str,
        after: Option<&str>,
        limit: usize,
    ) -> Result<Vec<OwnedArtifact>, SourceProblem> {
        self.check().await?;
        Ok(self
            .lock()
            .iter()
            .filter(|(id, one)| {
                one.person == person && after.is_none_or(|after| id.as_str() > after)
            })
            .take(limit)
            .map(|(id, one)| OwnedArtifact {
                artifact: id.clone(),
                change: one.artifact.change,
            })
            .collect())
    }

    async fn change_of(&self, person: &str, artifact: &str) -> Result<Option<u64>, SourceProblem> {
        self.check().await?;
        Ok(self
            .lock()
            .get(artifact)
            .filter(|one| one.person == person)
            .map(|one| one.artifact.change))
    }

    async fn sees(&self, person: &str, artifact: &str) -> Result<bool, SourceProblem> {
        self.check().await?;
        let is_theirs = |one: &Kept| {
            one.person == person || one.shared_with.iter().any(|other| other == person)
        };
        Ok(self.lock().get(artifact).is_some_and(is_theirs))
    }

    async fn artifact(
        &self,
        person: &str,
        artifact: &str,
    ) -> Result<SourceArtifact, SourceProblem> {
        self.check().await?;
        self.lock()
            .get(artifact)
            .filter(|one| one.person == person)
            .map(|one| one.artifact.clone())
            .ok_or(SourceProblem::Gone)
    }

    async fn read(
        &self,
        artifact: &str,
        version: u32,
        offset: u64,
        most: usize,
    ) -> Result<Vec<u8>, SourceProblem> {
        self.check().await?;
        let kept = self.lock();
        if kept.get(artifact).is_some_and(|one| one.is_unreadable) {
            return Err(SourceProblem::Unavailable("stand-in".into()));
        }
        let bytes = kept
            .get(artifact)
            .and_then(|one| one.contents.get(&version))
            .ok_or(SourceProblem::Gone)?;
        let from = bytes.len().min(offset as usize);
        let to = bytes.len().min(from.saturating_add(most));
        Ok(bytes[from..to].to_vec())
    }
}
