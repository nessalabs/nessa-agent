use std::sync::{Arc, OnceLock, Weak};

use async_trait::async_trait;
use nessa_account_key::application::{CopyLock, KeySecret, LockedCopies, Uploaded};
use nessa_account_key::domain::KeyServiceProblem;
use nessa_cloud_contract::CopyShelf;
use nessa_copies::application::{Copies, LockProblem};
use nessa_copies::domain::Place;

use super::keys::copy_key;

#[derive(Default)]
pub struct CloudCopyLocks {
    copies: OnceLock<Weak<Copies>>,
}

impl CloudCopyLocks {
    pub fn bind(&self, copies: &Arc<Copies>) {
        let _ = self.copies.set(Arc::downgrade(copies));
    }

    pub async fn open_shelves(&self, account: &str) -> Result<Vec<CopyShelf>, KeyServiceProblem> {
        let shelves = self.copies()?.open_shelves(account).await;
        shelves.map_err(problem_of)
    }

    pub async fn stop_shelf(
        &self,
        account: &str,
        gateway: &str,
        run: u64,
    ) -> Result<(), KeyServiceProblem> {
        let stopped = self.copies()?.stop_shelf(account, gateway, run).await;
        stopped.map_err(problem_of)
    }

    fn copies(&self) -> Result<Arc<Copies>, KeyServiceProblem> {
        let copies = self.copies.get().and_then(Weak::upgrade);
        copies.ok_or(KeyServiceProblem::Unavailable)
    }
}

#[async_trait]
impl LockedCopies for CloudCopyLocks {
    async fn of_key(&self, key: &str) -> Result<Vec<CopyLock<String>>, KeyServiceProblem> {
        let locked = self.copies()?.locked_with(key).await.map_err(problem_of)?;
        Ok(locked
            .into_iter()
            .map(|one| CopyLock {
                artifact: named(&one.place),
                key_version: one.key_version,
                account_key_version: one.account_key_version,
            })
            .collect())
    }

    async fn seal_again(
        &self,
        artifact: &str,
        from: &KeySecret,
        to: &KeySecret,
    ) -> Result<(), KeyServiceProblem> {
        let place = place_of(artifact)?;
        let (from, to) = (copy_key(from.clone()), copy_key(to.clone()));
        let sealed = self.copies()?.seal_again(&place, &from, &to).await;
        sealed.map_err(problem_of)
    }

    async fn sign_again(&self, artifact: &str, key: &KeySecret) -> Result<(), KeyServiceProblem> {
        let place = place_of(artifact)?;
        let key = copy_key(key.clone());
        let signed = self.copies()?.sign_again(&place, &key).await;
        signed.map_err(problem_of)
    }

    async fn upload_again(
        &self,
        artifact: &str,
        key: &KeySecret,
    ) -> Result<Uploaded, KeyServiceProblem> {
        let place = place_of(artifact)?;
        let key = copy_key(key.clone());
        let is_sent = self.copies()?.send_again(&place, &key).await;
        Ok(if is_sent.map_err(problem_of)? {
            Uploaded::Yes
        } else {
            Uploaded::NotKeptHere
        })
    }
}

fn named(place: &Place) -> String {
    format!("{}/{}/{}", place.owner, place.gateway, place.artifact)
}

fn place_of(named: &str) -> Result<Place, KeyServiceProblem> {
    let mut parts = named.splitn(3, '/').map(str::to_owned);
    match (parts.next(), parts.next(), parts.next()) {
        (Some(owner), Some(gateway), Some(artifact)) => Ok(Place {
            owner,
            gateway,
            artifact,
        }),
        _ => Err(KeyServiceProblem::Malformed),
    }
}

fn problem_of(problem: LockProblem) -> KeyServiceProblem {
    match problem {
        LockProblem::SlowDown { seconds } => KeyServiceProblem::SlowDown { seconds },
        LockProblem::TryLater => KeyServiceProblem::Unavailable,
        LockProblem::NotSignedIn => KeyServiceProblem::SignInRequired,
        LockProblem::Refused => KeyServiceProblem::Refused,
    }
}
