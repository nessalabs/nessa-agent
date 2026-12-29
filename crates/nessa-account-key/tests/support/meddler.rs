use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use nessa_account_key::application::{AccountKeys, KeyDirectory};
use nessa_account_key::domain::KeyServiceProblem;
use nessa_account_key::infrastructure::stand_in::{Pause, StandInDirectory};
use nessa_cloud_contract::*;
use nessa_cloud_sealing::to_text;

use super::Device;

type Answer<T> = Result<T, KeyServiceProblem>;

pub struct Meddler {
    pub inner: Arc<StandInDirectory>,
    pub stops: Mutex<Vec<(&'static str, usize, Arc<Pause>)>>,
    pub late_person: Mutex<Option<AccountPublicKey>>,
    pub changes: Mutex<Vec<ChangeArtifactKeyRequest>>,
    pub removals: Mutex<usize>,
    pub saved: Mutex<Option<AccountKey>>,
    pub longer_by_ms: Mutex<u64>,
    pub refuses_a_save_for: Mutex<Option<u64>>,
    pub named_version: Mutex<Option<ArtifactKey>>,
    pub holds_changes: Mutex<bool>,
    pub held: Mutex<Vec<(KeyRef, ChangeArtifactKeyRequest)>>,
    pub takes_any_new_version: Mutex<bool>,
    pub takes_any_change: Mutex<bool>,
    pub spoils_a_signature: Mutex<bool>,
    pub made: Mutex<Vec<ArtifactKey>>,
}

impl Meddler {
    pub fn over(device: &Device) -> (Arc<Self>, AccountKeys) {
        let one = Arc::new(Self {
            inner: device.directory.clone(),
            stops: Mutex::default(),
            late_person: Mutex::default(),
            changes: Mutex::default(),
            removals: Mutex::default(),
            saved: Mutex::default(),
            longer_by_ms: Mutex::default(),
            refuses_a_save_for: Mutex::default(),
            named_version: Mutex::default(),
            holds_changes: Mutex::default(),
            held: Mutex::default(),
            takes_any_new_version: Mutex::default(),
            takes_any_change: Mutex::default(),
            spoils_a_signature: Mutex::default(),
            made: Mutex::default(),
        });
        let keys = device.keys_over(one.clone());
        (one, keys)
    }
    pub fn stop(&self, name: &'static str, nth: usize) -> Arc<Pause> {
        let pause = Arc::new(Pause::default());
        self.stops.lock().unwrap().push((name, nth, pause.clone()));
        pause
    }
    pub fn held_change_on(&self, before: &ArtifactKey) -> ArtifactKey {
        let (key, change) = self.held.lock().unwrap().last().unwrap().clone();
        ArtifactKey {
            key,
            revision: change.revision + 1,
            holders: change.holders,
            signature: change.signature,
            ..before.clone()
        }
    }
    fn spoils(&self, stored: &mut ArtifactKey) {
        if std::mem::take(&mut *self.spoils_a_signature.lock().unwrap()) {
            stored.signature = to_text(&[7; 64]);
        }
    }
    async fn at(&self, name: &str) -> bool {
        let hit = {
            let mut stops = self.stops.lock().unwrap();
            let mut hit = None;
            for (at, one) in stops.iter_mut().enumerate() {
                if one.0 == name {
                    one.1 -= 1;
                    if one.1 == 0 {
                        hit = Some(at);
                        break;
                    }
                }
            }
            hit.map(|at| stops.remove(at).2)
        };
        if let Some(pause) = &hit {
            pause.reached.notify_one();
            pause.go_on.notified().await;
        }
        hit.is_some()
    }
}

fn as_stored(request: &MakeArtifactKeyRequest) -> ArtifactKey {
    let owner = request.holders.iter().find_map(|one| match &one.holder {
        KeyHolder::Account { account, .. } => Some(account.clone()),
        KeyHolder::Server { .. } => None,
    });
    ArtifactKey {
        owner: owner.unwrap(),
        r#use: request.r#use,
        key: request.key.clone(),
        revision: 1,
        holders: request.holders.clone(),
        signature: request.signature.clone(),
    }
}

#[async_trait]
impl KeyDirectory for Meddler {
    async fn account_key(&self) -> Answer<Option<AccountKey>> {
        self.at("account_key").await;
        self.inner.account_key().await
    }
    async fn approved_account_key(&self) -> Answer<Option<AccountKey>> {
        self.inner.approved_account_key().await
    }
    async fn save_account_key(&self, r: &SaveAccountKeyRequest) -> Answer<AccountKey> {
        self.at("save").await;
        if let Some(saved) = self.saved.lock().unwrap().take() {
            return Ok(saved);
        }
        if let Some(current) = self.refuses_a_save_for.lock().unwrap().take() {
            return Err(KeyServiceProblem::Changed { current });
        }
        self.inner.save_account_key(r).await
    }
    async fn nessa_key(&self) -> Answer<Option<NessaKey>> {
        self.inner.nessa_key().await
    }
    async fn open_account_key(&self, r: &OpenAccountKeyRequest) -> Answer<OpenedAccountKey> {
        self.at("open").await;
        self.inner.open_account_key(r).await
    }
    async fn account_key_openings(&self) -> Answer<AccountKeyOpenings> {
        self.inner.account_key_openings().await
    }
    async fn account_public_key(
        &self,
        a: &str,
        v: Option<u32>,
    ) -> Answer<Option<AccountPublicKey>> {
        if self.at("account_public_key").await {
            if let Some(late) = self.late_person.lock().unwrap().take() {
                return Ok(Some(late));
            }
        }
        self.inner.account_public_key(a, v).await
    }
    async fn approvals(&self) -> Answer<Vec<Approval>> {
        self.at("approvals").await;
        self.inner.approvals().await
    }
    async fn approval(&self, a: &str) -> Answer<Option<Approval>> {
        self.inner.approval(a).await
    }
    async fn ask_for_approval(&self, r: &AskForApprovalRequest) -> Answer<Approval> {
        let mut asked = self.inner.ask_for_approval(r).await?;
        if let Approval::Asked { expires_at_ms, .. } = &mut asked {
            *expires_at_ms += *self.longer_by_ms.lock().unwrap();
        }
        Ok(asked)
    }
    async fn answer_approval(&self, a: &str, r: &AnswerApprovalRequest) -> Answer<Approval> {
        self.inner.answer_approval(a, r).await
    }
    async fn show_approval(&self, a: &str, r: &ShowApprovalRequest) -> Answer<Approval> {
        self.inner.show_approval(a, r).await
    }
    async fn close_approval(&self, a: &str, r: &CloseApprovalRequest) -> Answer<()> {
        self.inner.close_approval(a, r).await
    }
    async fn artifact_keys(&self, after: Option<&str>) -> Answer<OwnedKeyPage> {
        self.at("artifact_keys").await;
        self.inner.artifact_keys(after).await
    }
    async fn artifact_key(&self, k: &str, v: Option<u32>) -> Answer<Option<ArtifactKey>> {
        self.at("artifact_key").await;
        if v.is_some() {
            if let Some(named) = self.named_version.lock().unwrap().clone() {
                return Ok(Some(named));
            }
        }
        self.inner.artifact_key(k, v).await
    }
    async fn make_artifact_key(&self, r: &MakeArtifactKeyRequest) -> Answer<ArtifactKey> {
        self.at("make").await;
        let made = as_stored(r);
        self.made.lock().unwrap().push(made.clone());
        if *self.takes_any_new_version.lock().unwrap() {
            return Ok(made);
        }
        let mut stored = self.inner.make_artifact_key(r).await?;
        self.spoils(&mut stored);
        Ok(stored)
    }
    async fn change_artifact_key(
        &self,
        k: &KeyRef,
        r: &ChangeArtifactKeyRequest,
    ) -> Answer<ArtifactKey> {
        self.at("change").await;
        self.changes.lock().unwrap().push(r.clone());
        if *self.holds_changes.lock().unwrap() {
            self.held.lock().unwrap().push((k.clone(), r.clone()));
            return Err(KeyServiceProblem::SlowDown { seconds: 1 });
        }
        if *self.takes_any_change.lock().unwrap() {
            let now = self.inner.artifact_key(&k.key, None).await?.unwrap();
            return Ok(ArtifactKey {
                key: k.clone(),
                revision: r.revision + 1,
                holders: r.holders.clone(),
                signature: r.signature.clone(),
                ..now
            });
        }
        let mut stored = self.inner.change_artifact_key(k, r).await?;
        self.spoils(&mut stored);
        Ok(stored)
    }
    async fn remove_artifact_key(&self, k: &KeyRef, r: &RemoveArtifactKeyRequest) -> Answer<()> {
        *self.removals.lock().unwrap() += 1;
        self.inner.remove_artifact_key(k, r).await
    }
    async fn lock_for_servers(&self, r: &LockForServersRequest) -> Answer<ServerLock> {
        self.inner.lock_for_servers(r).await
    }
}
