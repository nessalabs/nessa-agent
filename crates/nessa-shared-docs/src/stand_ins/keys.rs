use crate::application::{KeyProblem, PageKeys};
use async_trait::async_trait;
use nessa_account_key::application::{Initiator, KeySecret};
use nessa_cloud_contract::KeyRef;
use nessa_cloud_sealing::ArtifactSecret;
use ring::digest::{digest, SHA256};
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use zeroize::Zeroizing;

#[derive(Default)]
struct Kept {
    versions: BTreeMap<String, u32>,
    changed: BTreeMap<String, KeyProblem>,
    readers: BTreeMap<String, BTreeSet<String>>,
    problems: VecDeque<KeyProblem>,
    stopped: Vec<(Initiator, String)>,
}

#[derive(Clone, Default)]
pub struct StandInKeys(Arc<Mutex<Kept>>);

impl StandInKeys {
    pub fn stopped(&self) -> Vec<(Initiator, String)> {
        self.lock().stopped.clone()
    }

    fn lock(&self) -> MutexGuard<'_, Kept> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn fail_next(&self, problem: KeyProblem) {
        self.lock().problems.push_back(problem);
    }

    pub fn made(&self) -> Vec<String> {
        self.lock().readers.keys().cloned().collect()
    }

    pub fn held_by(&self, key: &str) -> Vec<String> {
        let kept = self.lock();
        let readers = kept.readers.get(key);
        readers.into_iter().flatten().cloned().collect()
    }

    pub fn renew(&self, key: &str) {
        *self.lock().versions.entry(key.to_owned()).or_insert(1) += 1;
    }

    pub fn fail_for(&self, account: &str, problem: KeyProblem) {
        self.lock().changed.insert(account.to_owned(), problem);
    }

    pub fn trust(&self, account: &str) {
        self.lock().changed.remove(account);
    }

    fn call(&self) -> Result<MutexGuard<'_, Kept>, KeyProblem> {
        let mut kept = self.lock();
        match kept.problems.pop_front() {
            Some(problem) => Err(problem),
            None => Ok(kept),
        }
    }
}

fn secret(key: &KeyRef) -> KeySecret {
    let named = format!("{}.{}", key.key, key.version);
    let mut bytes = Zeroizing::new([0; 32]);
    bytes.copy_from_slice(digest(&SHA256, named.as_bytes()).as_ref());
    KeySecret {
        key: key.clone(),
        secret: ArtifactSecret::from_bytes(bytes),
    }
}

#[async_trait]
impl PageKeys for StandInKeys {
    async fn key_for(&self, key: &str) -> Result<KeySecret, KeyProblem> {
        let mut kept = self.call()?;
        kept.readers.entry(key.to_owned()).or_default();
        let version = kept.versions.get(key).copied().unwrap_or(1);
        Ok(secret(&KeyRef {
            key: key.to_owned(),
            version,
        }))
    }

    async fn open(&self, key: &KeyRef) -> Result<KeySecret, KeyProblem> {
        if !self.call()?.readers.contains_key(&key.key) {
            return Err(KeyProblem::Later);
        }
        Ok(secret(key))
    }

    async fn readers(&self, key: &str) -> Result<BTreeSet<String>, KeyProblem> {
        self.call()?
            .readers
            .get(key)
            .cloned()
            .ok_or(KeyProblem::Later)
    }

    async fn share(&self, key: &str, account: &str) -> Result<(), KeyProblem> {
        let mut kept = self.call()?;
        if let Some(problem) = kept.changed.get(account) {
            return Err(*problem);
        }
        let readers = kept.readers.get_mut(key).ok_or(KeyProblem::Later)?;
        readers.insert(account.to_owned());
        Ok(())
    }

    async fn stop_sharing(
        &self,
        by: Initiator,
        key: &str,
        account: &str,
    ) -> Result<(), KeyProblem> {
        let mut kept = self.call()?;
        kept.stopped.push((by, account.to_owned()));
        let readers = kept.readers.get_mut(key).ok_or(KeyProblem::Later)?;
        readers.remove(account);
        Ok(())
    }
}
