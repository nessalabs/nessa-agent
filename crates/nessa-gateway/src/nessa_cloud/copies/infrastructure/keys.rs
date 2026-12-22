use std::future::Future;
use std::sync::Arc;

use async_trait::async_trait;
use nessa_account_key::application::{
    AccountKeeper, CopySignature, Initiator, KeySecret, Order, Status, UnsignedCopy,
};
use nessa_account_key::domain::{AccountKeyProblem, KeyServiceProblem};
use nessa_cloud_contract::{KeyRef, KeyUse};
use nessa_copies::application::{CopyKey, CopyKeys, Signature, Unsigned};
use nessa_copies::domain::KeyProblem;

pub struct AccountCopyKeys(pub Arc<AccountKeeper>);

impl AccountCopyKeys {
    async fn order(&self) -> Result<Order, KeyProblem> {
        let order = self.0.admits(Initiator::Upkeep).await;
        order.map_err(problem_of)
    }
}

#[async_trait]
impl CopyKeys for AccountCopyKeys {
    async fn ready(&self) -> Result<(), KeyProblem> {
        let status = self.0.status(&self.order().await?).await;
        match status.map_err(problem_of)?.status {
            Status::Ready | Status::Changing => Ok(()),
            Status::NoneYet | Status::Missing | Status::Waiting => Err(KeyProblem::Missing),
        }
    }

    async fn key_for(&self, key: &str) -> Result<CopyKey, KeyProblem> {
        let order = self.order().await?;
        let (keeper, key) = (self.0.clone(), key.to_owned());
        let made = to_its_end(async move {
            let keys = keeper.keys().await?;
            keys.artifact_key_for(order, &key, KeyUse::Copy).await
        });
        made.await.map(copy_key)
    }

    async fn open_key(&self, owner: &str, key: &KeyRef) -> Result<CopyKey, KeyProblem> {
        let keys = self.0.keys().await.map_err(problem_of)?;
        let opened = keys.open_artifact_key(owner, &key.key, KeyUse::Copy, Some(key.version));
        opened.await.map(copy_key).map_err(problem_of)
    }

    async fn remove_key(&self, key: &str) -> Result<(), KeyProblem> {
        let order = self.order().await?;
        let (keeper, key) = (self.0.clone(), key.to_owned());
        to_its_end(async move { keeper.keys().await?.remove_artifact_key(order, &key).await }).await
    }

    async fn sign(&self, copy: Unsigned<'_>) -> Result<Signature, KeyProblem> {
        let keys = self.0.keys().await.map_err(problem_of)?;
        let contents = copy.contents.to_owned();
        let signed = keys.sign_copy(unsigned(copy, &contents));
        let signed = signed.await.map_err(problem_of)?;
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
        let keys = self.0.keys().await.map_err(problem_of)?;
        let signed = CopySignature {
            account_key_version: signature.account_key_version,
            signature: signature.signature.clone(),
        };
        let contents = copy.contents.to_owned();
        let copied = unsigned(copy, &contents);
        let answer = keys.copy_is_signed(&copy.place.owner, copied, &signed);
        match answer.await.map_err(problem_of) {
            Err(KeyProblem::NotTrusted) => Ok(false),
            answer => answer,
        }
    }
}

async fn to_its_end<Made: Send + 'static>(
    change: impl Future<Output = Result<Made, AccountKeyProblem>> + Send + 'static,
) -> Result<Made, KeyProblem> {
    let ended = tokio::spawn(change).await;
    ended
        .map_err(|_| KeyProblem::Unavailable)?
        .map_err(problem_of)
}

fn unsigned<'a>(copy: Unsigned<'a>, contents: &'a String) -> UnsignedCopy<'a> {
    UnsignedCopy {
        gateway: &copy.place.gateway,
        artifact: &copy.place.artifact,
        revision: copy.revision,
        key: copy.key,
        details: copy.details,
        contents,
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
        Problem::Missing => KeyProblem::Missing,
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
