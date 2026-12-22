use super::halt::Halt;
use super::{CopyKey, CopyPorts};
use crate::domain::KeyProblem;

impl CopyPorts {
    pub(super) async fn own_key(&self, account: &str, key: &str) -> Result<CopyKey, Halt> {
        let seen = self.store.key_seen(account, key).await?;
        let (opened, now) = self.keys.key_for(key, seen).await?;
        if seen != Some(now) {
            self.store.saw_key(account, key, now).await?;
        }
        Ok(opened)
    }

    pub(super) async fn remove_key(&self, account: &str, key: &str) -> Result<(), Halt> {
        match self.keys.remove_key(key).await {
            Ok(()) | Err(KeyProblem::NotFound) => {}
            Err(problem) => return Err(problem.into()),
        }
        Ok(self.store.forget_key(account, key).await?)
    }
}
