use super::{Fault, Faults, SeededEntropy};
use crate::application::{CopyKey, CopyKeys, Signature, Unsigned};
use crate::domain::KeyProblem;
use async_trait::async_trait;
use nessa_cloud_contract::KeyRef;
use nessa_cloud_sealing::{
    copy_statement, from_text, signed_by, to_text, AccountKeys, AccountSecret, ArtifactSecret,
    CopyStatement,
};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::Duration;

struct Kept {
    owner: String,
    problem: Option<KeyProblem>,
    account: Vec<AccountKeys>,
    artifacts: BTreeMap<String, Vec<(u32, ArtifactSecret)>>,
    removed: BTreeSet<String>,
    last_work_lasts: Duration,
}

pub struct StandInKeys {
    pub faults: Faults,
    entropy: SeededEntropy,
    kept: Mutex<Kept>,
}

fn statement(owner: &str, copy: Unsigned<'_>, version: u32) -> Result<Vec<u8>, KeyProblem> {
    copy_statement(CopyStatement {
        owner,
        gateway: &copy.place.gateway,
        artifact: &copy.place.artifact,
        revision: copy.revision,
        key: copy.key,
        account_key_version: version,
        details: copy.details,
        contents: &copy.contents.to_owned(),
    })
    .map_err(|_| KeyProblem::NotTrusted)
}

pub trait KeyRecords: Send + Sync {
    fn newest(&self, key: &str) -> Option<u32>;

    fn account_version(&self) -> u32;

    fn accepts(&self, copy: Unsigned<'_>, signature: &Signature) -> bool;
}

impl StandInKeys {
    pub fn new(owner: &str) -> Self {
        let keys = Self {
            faults: Faults::default(),
            entropy: SeededEntropy::default(),
            kept: Mutex::new(Kept {
                owner: owner.to_owned(),
                problem: None,
                account: Vec::new(),
                artifacts: BTreeMap::new(),
                removed: BTreeSet::new(),
                last_work_lasts: Duration::ZERO,
            }),
        };
        keys.replace_account_key();
        keys
    }

    fn lock(&self) -> MutexGuard<'_, Kept> {
        self.kept.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn replace_account_key(&self) {
        let keys = AccountSecret::random(&self.entropy)
            .and_then(|secret| AccountKeys::of(&secret))
            .expect("seeded bytes make a key");
        self.lock().account.push(keys);
    }

    pub fn answer_with(&self, problem: Option<KeyProblem>) {
        self.lock().problem = problem;
    }

    pub fn new_version(&self, key: &str) -> CopyKey {
        let secret = ArtifactSecret::random(&self.entropy).expect("seeded bytes make a key");
        let mut kept = self.lock();
        let versions = kept.artifacts.entry(key.to_owned()).or_default();
        let version = versions.last().map_or(0, |one| one.0) + 1;
        versions.push((version, secret.clone()));
        CopyKey {
            key: KeyRef {
                key: key.to_owned(),
                version,
            },
            secret,
        }
    }

    pub fn last_work_lasts(&self, lasts: Duration) {
        self.lock().last_work_lasts = lasts;
    }

    pub fn lose(&self, key: &str) {
        let mut kept = self.lock();
        kept.artifacts.remove(key);
        kept.removed.insert(key.to_owned());
    }

    pub fn count(&self) -> usize {
        self.lock().artifacts.len()
    }

    async fn check(&self) -> Result<Option<Fault>, KeyProblem> {
        let fault = self.faults.next().await;
        if let Some(problem) = self.lock().problem {
            return Err(problem);
        }
        match fault {
            Some(Fault::Refuse | Fault::Malformed) => Err(KeyProblem::Unavailable),
            other => Ok(other),
        }
    }
}

async fn after<T>(fault: Option<Fault>, answer: T) -> Result<T, KeyProblem> {
    match fault {
        Some(Fault::HangAfter) => std::future::pending().await,
        Some(_) => Err(KeyProblem::Unavailable),
        None => Ok(answer),
    }
}

impl KeyRecords for StandInKeys {
    fn newest(&self, key: &str) -> Option<u32> {
        let kept = self.lock();
        kept.artifacts.get(key)?.last().map(|one| one.0)
    }

    fn account_version(&self) -> u32 {
        self.lock().account.len() as u32
    }

    fn accepts(&self, copy: Unsigned<'_>, signature: &Signature) -> bool {
        let kept = self.lock();
        let version = signature.account_key_version;
        let Some(keys) = (version as usize)
            .checked_sub(1)
            .and_then(|index| kept.account.get(index))
        else {
            return false;
        };
        let (Ok(statement), Ok(signature)) = (
            statement(&kept.owner, copy, version),
            from_text(&signature.signature),
        ) else {
            return false;
        };
        signed_by(&keys.halves().signing, &statement, &signature)
    }
}

#[async_trait]
impl CopyKeys for StandInKeys {
    async fn ready(&self) -> Result<(), KeyProblem> {
        let fault = self.check().await?;
        after(fault, ()).await
    }

    async fn key_for(&self, key: &str) -> Result<CopyKey, KeyProblem> {
        let fault = self.check().await?;
        let newest = {
            let kept = self.lock();
            let versions = kept.artifacts.get(key);
            versions.and_then(|all| all.last()).cloned()
        };
        let answer = match newest {
            Some((version, secret)) => CopyKey {
                key: KeyRef {
                    key: key.to_owned(),
                    version,
                },
                secret,
            },
            None if self.lock().removed.contains(key) => return Err(KeyProblem::NotFound),
            None => self.new_version(key),
        };
        after(fault, answer).await
    }

    async fn open_key(&self, owner: &str, key: &KeyRef) -> Result<CopyKey, KeyProblem> {
        let fault = self.check().await?;
        let found = {
            let kept = self.lock();
            if kept.owner != owner {
                return Err(KeyProblem::NotTrusted);
            }
            let versions = kept.artifacts.get(&key.key).ok_or(KeyProblem::NotFound)?;
            let one = versions.iter().find(|one| one.0 == key.version);
            one.map(|one| one.1.clone())
        };
        let answer = CopyKey {
            key: key.clone(),
            secret: found.ok_or(KeyProblem::NotFound)?,
        };
        after(fault, answer).await
    }

    async fn remove_key(&self, key: &str) -> Result<(), KeyProblem> {
        let fault = self.check().await?;
        self.lose(key);
        after(fault, ()).await
    }

    async fn sign(&self, copy: Unsigned<'_>) -> Result<Signature, KeyProblem> {
        let fault = self.check().await?;
        let answer = {
            let kept = self.lock();
            let account_key_version = kept.account.len() as u32;
            let keys = kept.account.last().ok_or(KeyProblem::Missing)?;
            Signature {
                account_key_version,
                signature: to_text(&keys.sign(&statement(&kept.owner, copy, account_key_version)?)),
            }
        };
        after(fault, answer).await
    }

    async fn is_signed(
        &self,
        copy: Unsigned<'_>,
        signature: &Signature,
    ) -> Result<bool, KeyProblem> {
        let fault = self.check().await?;
        after(fault, self.accepts(copy, signature)).await
    }

    async fn all_ended(&self) {
        let lasts = self.lock().last_work_lasts;
        nessa_timer::clock::sleep(lasts).await;
    }
}
