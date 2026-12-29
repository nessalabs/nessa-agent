use std::collections::BTreeMap;
use std::future::Future;
use std::sync::{Arc, Mutex};

use nessa_account_key_core::ServicePause;
use nessa_cloud_contract::{
    AccountKey, AccountKeyOpenings, AccountPublicKey, AnswerApprovalRequest, Approval, ArtifactKey,
    AskForApprovalRequest, ChangeArtifactKeyRequest, CloseApprovalRequest, KeyRef,
    LockForServersRequest, MakeArtifactKeyRequest, OpenAccountKeyRequest, OpenedAccountKey,
    OwnedKeyPage, RemoveArtifactKeyRequest, SaveAccountKeyRequest, ServerLock, ShowApprovalRequest,
};
use nessa_cloud_sealing::{from_text_32, SealingProblem};
use nessa_timer::clock;
use tokio::sync::watch;

use super::{keys::hold, Holding, Initiator, KeptStore, KeyDirectory, Over, Session, StoreProblem};
use crate::domain::{
    AccountKeyProblem, DeviceCard, DeviceKeys, Introducer, Kept, KeyServiceProblem,
};

type Answer<Value> = Result<Value, AccountKeyProblem>;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub enum Progress {
    #[default]
    NothingSent,
    Sent,
    Done,
}

#[derive(Clone, Debug, Default)]
pub(super) struct Reached(Arc<Mutex<Progress>>);

impl Reached {
    pub(super) fn now(&self) -> Progress {
        *hold(&self.0)
    }

    pub(super) fn reaches(&self, progress: Progress) {
        let mut reached = hold(&self.0);
        *reached = progress.max(*reached);
    }
}

pub(super) struct By {
    pub(super) initiator: Initiator,
    pub(super) reached: Reached,
}

impl From<Initiator> for By {
    fn from(initiator: Initiator) -> Self {
        Self {
            initiator,
            reached: Reached::default(),
        }
    }
}

pub(super) struct Recorded(Reached);

impl Recorded {
    pub(super) fn after_the_audit(reached: Reached) -> Self {
        Self(reached)
    }

    pub(super) fn sends(&self) {
        self.0.reaches(Progress::Sent);
    }
}

pub(super) struct Pauses {
    began: clock::Instant,
    asked: Mutex<BTreeMap<String, ServicePause>>,
}

impl Pauses {
    pub(super) fn new() -> Self {
        Self {
            began: clock::now(),
            asked: Mutex::default(),
        }
    }

    fn now_ms(&self) -> u64 {
        let since = clock::now().saturating_duration_since(self.began);
        u64::try_from(since.as_millis()).unwrap_or(u64::MAX)
    }

    fn hears(&self, account: &str, seconds: u32) {
        let now_ms = self.now_ms();
        let mut asked = hold(&self.asked);
        asked.retain(|_, pause| pause.left_ms(now_ms) > 0);
        let pause = asked.entry(account.to_owned()).or_default();
        *pause = pause.asked(u64::from(seconds) * 1_000, now_ms);
    }

    pub(super) fn left_ms(&self, account: &str) -> u64 {
        let asked = hold(&self.asked);
        asked
            .get(account)
            .map_or(0, |pause| pause.left_ms(self.now_ms()))
    }
}

type Told = Option<(u64, u32)>;

pub(super) struct Ready {
    told: Mutex<Told>,
    version: watch::Sender<Option<u32>>,
}

impl Ready {
    pub(super) fn new() -> Self {
        Self {
            told: Mutex::default(),
            version: watch::Sender::new(None),
        }
    }

    pub(super) fn subscribe(&self) -> watch::Receiver<Option<u32>> {
        self.version.subscribe()
    }

    fn change(&self, change: impl FnOnce(&mut Told)) {
        let mut told = hold(&self.told);
        change(&mut told);
        let version = told.as_ref().map(|(_, version)| *version);
        self.version.send_if_modified(|now| {
            let changed = *now != version;
            *now = version;
            changed
        });
    }

    pub(super) fn tells_nobody(&self) {
        self.change(|told| *told = None);
    }

    pub(super) fn tells(&self, pass: u64, version: Option<u32>) {
        self.change(|told| match version {
            Some(version) => *told = Some((pass, version)),
            None => {
                told.take_if(|(whose, _)| *whose == pass);
            }
        });
    }
}

#[derive(Clone)]
pub(super) struct Line {
    pub(super) holding: Arc<Holding>,
    pub(super) directory: Arc<dyn KeyDirectory>,
    pub(super) kept: Arc<dyn KeptStore>,
    pub(super) ready: Arc<Ready>,
    pub(super) pauses: Arc<Pauses>,
}

impl Line {
    pub(super) fn session(&self) -> &Session {
        self.holding.pass().session()
    }

    pub(super) fn keys(&self) -> &DeviceKeys {
        self.holding.keys()
    }

    pub(super) fn card(&self) -> Result<DeviceCard, SealingProblem> {
        self.keys().card(&self.session().device)
    }

    pub(super) fn introducer<'a>(&'a self, kept: &'a Kept) -> Introducer<'a> {
        let Session { account, device } = self.session();
        Introducer {
            account,
            device,
            signing: &self.keys().signing,
            compared: &kept.compared,
        }
    }

    pub(super) fn generation(&self) -> u64 {
        self.holding.generation()
    }

    pub(super) fn still(&self) -> Answer<()> {
        self.holding.still().map_err(|over| self.ends(over))
    }

    fn ends(&self, over: Over) -> AccountKeyProblem {
        self.tells(None);
        over.into()
    }

    pub(super) fn tells(&self, version: Option<u32>) {
        self.ready.tells(self.holding.pass().number(), version);
    }

    pub(super) async fn ask<Value>(
        &self,
        call: impl Future<Output = Result<Value, KeyServiceProblem>>,
    ) -> Answer<Value> {
        let answer = self.holding.while_it_lasts(call).await;
        self.hears(answer.map_err(|over| self.ends(over))?)
    }

    pub(super) async fn finishes<Value>(
        &self,
        call: impl Future<Output = Result<Value, KeyServiceProblem>>,
    ) -> Answer<Value> {
        self.still()?;
        self.hears(call.await)
    }

    fn hears<Value>(&self, answer: Result<Value, KeyServiceProblem>) -> Answer<Value> {
        if let Err(KeyServiceProblem::SlowDown { seconds }) = &answer {
            self.pauses.hears(&self.session().account, *seconds);
        }
        Ok(answer?)
    }

    pub(super) async fn store<Value>(
        &self,
        call: impl Future<Output = Result<Value, StoreProblem>>,
    ) -> Answer<Value> {
        self.still()?;
        let kept = call.await;
        self.still()?;
        Ok(kept?)
    }

    pub(super) async fn account_key(&self) -> Answer<Option<AccountKey>> {
        self.ask(self.directory.account_key()).await
    }

    pub(super) async fn approved_account_key(&self) -> Answer<Option<AccountKey>> {
        self.ask(self.directory.approved_account_key()).await
    }

    pub(super) async fn nessa_half(&self) -> Answer<Option<[u8; 32]>> {
        let key = self.ask(self.directory.nessa_key()).await?;
        let half = key.map(|key| from_text_32(&key.sealing)).transpose();
        half.map_err(|_| KeyServiceProblem::Malformed.into())
    }

    pub(super) async fn open_account_key(
        &self,
        on: &Recorded,
        request: &OpenAccountKeyRequest,
    ) -> Answer<OpenedAccountKey> {
        on.sends();
        self.ask(self.directory.open_account_key(request)).await
    }

    pub(super) async fn account_key_openings(&self) -> Answer<AccountKeyOpenings> {
        self.ask(self.directory.account_key_openings()).await
    }

    pub(super) async fn account_public_key(
        &self,
        account: &str,
        version: Option<u32>,
    ) -> Answer<Option<AccountPublicKey>> {
        self.ask(self.directory.account_public_key(account, version))
            .await
    }

    pub(super) async fn approvals(&self) -> Answer<Vec<Approval>> {
        self.ask(self.directory.approvals()).await
    }

    pub(super) async fn approval(&self, approval: &str) -> Answer<Option<Approval>> {
        self.ask(self.directory.approval(approval)).await
    }

    pub(super) async fn artifact_keys(&self, after: Option<&str>) -> Answer<OwnedKeyPage> {
        self.ask(self.directory.artifact_keys(after)).await
    }

    pub(super) async fn artifact_key(
        &self,
        key: &str,
        version: Option<u32>,
    ) -> Answer<Option<ArtifactKey>> {
        self.ask(self.directory.artifact_key(key, version)).await
    }

    pub(super) async fn save_account_key(
        &self,
        on: &Recorded,
        request: &SaveAccountKeyRequest,
    ) -> Answer<AccountKey> {
        on.sends();
        match self.ask(self.directory.save_account_key(request)).await {
            Err(AccountKeyProblem::Service(KeyServiceProblem::Unavailable)) => {
                self.ask(self.directory.save_account_key(request)).await
            }
            answer => answer,
        }
    }

    pub(super) async fn ask_for_approval(
        &self,
        on: &Recorded,
        request: &AskForApprovalRequest,
    ) -> Answer<Approval> {
        on.sends();
        self.ask(self.directory.ask_for_approval(request)).await
    }

    pub(super) async fn answer_approval(
        &self,
        on: &Recorded,
        approval: &str,
        request: &AnswerApprovalRequest,
    ) -> Answer<Approval> {
        on.sends();
        self.ask(self.directory.answer_approval(approval, request))
            .await
    }

    pub(super) async fn show_approval(
        &self,
        on: &Recorded,
        approval: &str,
        request: &ShowApprovalRequest,
    ) -> Answer<Approval> {
        on.sends();
        self.ask(self.directory.show_approval(approval, request))
            .await
    }

    pub(super) async fn close_approval(
        &self,
        on: &Recorded,
        approval: &str,
        request: &CloseApprovalRequest,
    ) -> Answer<()> {
        on.sends();
        self.ask(self.directory.close_approval(approval, request))
            .await
    }

    pub(super) async fn make_artifact_key(
        &self,
        on: &Recorded,
        request: &MakeArtifactKeyRequest,
    ) -> Answer<ArtifactKey> {
        on.sends();
        match self.ask(self.directory.make_artifact_key(request)).await {
            Err(AccountKeyProblem::Service(KeyServiceProblem::Unavailable)) => {
                self.ask(self.directory.make_artifact_key(request)).await
            }
            answer => answer,
        }
    }

    pub(super) async fn change_artifact_key(
        &self,
        on: &Recorded,
        key: &KeyRef,
        request: &ChangeArtifactKeyRequest,
    ) -> Answer<ArtifactKey> {
        on.sends();
        match self
            .ask(self.directory.change_artifact_key(key, request))
            .await
        {
            Err(AccountKeyProblem::Service(KeyServiceProblem::Unavailable)) => {
                self.ask(self.directory.change_artifact_key(key, request))
                    .await
            }
            answer => answer,
        }
    }

    pub(super) async fn remove_artifact_key(
        &self,
        on: &Recorded,
        key: &KeyRef,
        request: &RemoveArtifactKeyRequest,
    ) -> Answer<()> {
        on.sends();
        self.ask(self.directory.remove_artifact_key(key, request))
            .await
    }

    pub(super) async fn lock_for_servers(
        &self,
        on: &Recorded,
        request: &LockForServersRequest,
    ) -> Answer<ServerLock> {
        on.sends();
        self.ask(self.directory.lock_for_servers(request)).await
    }
}
