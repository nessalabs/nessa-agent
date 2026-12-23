use std::future::Future;
use std::sync::Arc;

use async_trait::async_trait;
use nessa_account_key::application::{
    AccountKeeper, CopySignature, Initiator, KeySecret, Status, UnsignedCopy,
};
use nessa_account_key::domain::{AccountKeyProblem, KeyServiceProblem};
use nessa_cloud_contract::{KeyRef, KeyUse};
use nessa_copies::application::{CopyKey, CopyKeys, Signature, Unsigned};
use nessa_copies::domain::{KeyProblem, Place};
use nessa_telemetry::Run;
use tokio::sync::watch;

pub struct AccountCopyKeys {
    keeper: Arc<AccountKeeper>,
    under_way: watch::Sender<usize>,
}

struct UnderWay(watch::Sender<usize>);

impl UnderWay {
    fn on(works: &watch::Sender<usize>) -> Self {
        works.send_modify(|count| *count += 1);
        Self(works.clone())
    }
}

impl Drop for UnderWay {
    fn drop(&mut self) {
        self.0.send_modify(|count| *count -= 1);
    }
}

impl AccountCopyKeys {
    pub fn new(keeper: Arc<AccountKeeper>) -> Self {
        Self {
            keeper,
            under_way: watch::Sender::new(0),
        }
    }

    async fn to_its_end<Made, Work>(
        &self,
        work: impl FnOnce(Arc<AccountKeeper>) -> Work,
    ) -> Result<Made, KeyProblem>
    where
        Made: Send + 'static,
        Work: Future<Output = Result<Made, AccountKeyProblem>> + Send + 'static,
    {
        let under_way = UnderWay::on(&self.under_way);
        let work = work(self.keeper.clone());
        let ended = tokio::spawn(Run::here().carry(async move {
            let _under_way = under_way;
            work.await
        }));
        ended
            .await
            .map_err(|_| KeyProblem::Unavailable)?
            .map_err(problem_of)
    }
}

#[async_trait]
impl CopyKeys for AccountCopyKeys {
    async fn ready(&self) -> Result<(), KeyProblem> {
        let status = self.to_its_end(|keeper| async move {
            let order = keeper.admits(Initiator::Upkeep).await?;
            keeper.status(&order).await
        });
        match status.await?.status {
            Status::Ready | Status::Changing => Ok(()),
            Status::NoneYet | Status::Missing | Status::Waiting | Status::Replaced { .. } => {
                Err(KeyProblem::Missing)
            }
        }
    }

    async fn key_for(&self, key: &str) -> Result<CopyKey, KeyProblem> {
        let key = key.to_owned();
        let made = self.to_its_end(|keeper| async move {
            let order = keeper.admits(Initiator::Upkeep).await?;
            let keys = keeper.keys().await?;
            keys.artifact_key_for(order, &key, KeyUse::Copy).await
        });
        made.await.map(copy_key)
    }

    async fn open_key(&self, owner: &str, key: &KeyRef) -> Result<CopyKey, KeyProblem> {
        let (owner, key) = (owner.to_owned(), key.clone());
        let opened = self.to_its_end(|keeper| async move {
            let keys = keeper.keys().await?;
            keys.open_artifact_key(&owner, &key.key, KeyUse::Copy, Some(key.version))
                .await
        });
        opened.await.map(copy_key)
    }

    async fn remove_key(&self, key: &str) -> Result<(), KeyProblem> {
        let key = key.to_owned();
        let removed = self.to_its_end(|keeper| async move {
            let order = keeper.admits(Initiator::Upkeep).await?;
            keeper.keys().await?.remove_artifact_key(order, &key).await
        });
        removed.await
    }

    async fn sign(&self, copy: Unsigned<'_>) -> Result<Signature, KeyProblem> {
        let copy = OwnCopy::of(copy);
        let signed = self.to_its_end(|keeper| async move {
            keeper.keys().await?.sign_copy(copy.unsigned()).await
        });
        let signed = signed.await?;
        Ok(Signature {
            account_key_version: signed.account_key_version,
            signature: signed.signature,
        })
    }

    async fn is_signed(
        &self,
        copy: Unsigned<'_>,
        signature: &Signature,
    ) -> Result<bool, KeyProblem> {
        let signed = CopySignature {
            account_key_version: signature.account_key_version,
            signature: signature.signature.clone(),
        };
        let copy = OwnCopy::of(copy);
        let answer = self.to_its_end(|keeper| async move {
            let keys = keeper.keys().await?;
            keys.copy_is_signed(&copy.place.owner, copy.unsigned(), &signed)
                .await
        });
        match answer.await {
            Err(KeyProblem::NotTrusted) => Ok(false),
            answer => answer,
        }
    }

    async fn all_ended(&self) {
        let mut under_way = self.under_way.subscribe();
        let _ = under_way.wait_for(|count| *count == 0).await;
    }
}

struct OwnCopy {
    place: Place,
    revision: u64,
    key: KeyRef,
    details: String,
    contents: String,
}

impl OwnCopy {
    fn of(copy: Unsigned<'_>) -> Self {
        Self {
            place: copy.place.clone(),
            revision: copy.revision,
            key: copy.key.clone(),
            details: copy.details.to_owned(),
            contents: copy.contents.to_owned(),
        }
    }

    fn unsigned(&self) -> UnsignedCopy<'_> {
        UnsignedCopy {
            gateway: &self.place.gateway,
            artifact: &self.place.artifact,
            revision: self.revision,
            key: &self.key,
            details: &self.details,
            contents: &self.contents,
        }
    }
}

pub(super) fn copy_key(found: KeySecret) -> CopyKey {
    CopyKey {
        key: found.key,
        secret: found.secret,
    }
}

fn problem_of(problem: AccountKeyProblem) -> KeyProblem {
    use AccountKeyProblem as Problem;
    match problem {
        Problem::VaultLocked | Problem::NeedsUnlock => KeyProblem::VaultLocked,
        Problem::NotConnected | Problem::Service(KeyServiceProblem::SignInRequired) => {
            KeyProblem::NotSignedIn
        }
        Problem::Missing | Problem::Replaced { .. } => KeyProblem::Missing,
        Problem::KeyChanging => KeyProblem::Changing,
        Problem::KeyNotFound | Problem::Service(KeyServiceProblem::NotFound) => {
            KeyProblem::NotFound
        }
        Problem::NotTrusted => KeyProblem::NotTrusted,
        Problem::Service(KeyServiceProblem::SlowDown { seconds }) => {
            KeyProblem::SlowDown { seconds }
        }
        Problem::StorageUnavailable | Problem::AuditUnavailable | Problem::NoRandomness => {
            KeyProblem::StorageUnavailable
        }
        _ => KeyProblem::Unavailable,
    }
}
