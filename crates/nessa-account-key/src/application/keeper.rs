use std::sync::{Arc, Weak};
use std::time::Duration;

use nessa_account_key_core::{Ended, Pace};
use nessa_timer::clock;
use tokio::sync::{Mutex, Notify};
use zeroize::Zeroizing;

use super::requests::{digest_of, Asked, Requests};
use super::{
    AccountKeys, ApprovalView, Caller, DeviceView, Session, SignedIn, Status, StatusView, Upkept,
};
use crate::domain::{AccountKeyProblem, KeyServiceProblem};

const LOOKS_AT_THE_VAULT_EVERY: Duration = Duration::from_secs(5);

pub enum Change {
    Create,
    Ask,
    ConfirmNumber { approval: String, number: String },
    StopAsking,
    LetIn { approval: String, number: String },
    TurnAway { approval: String },
    Recover { code: Zeroizing<String> },
    RemoveDevice { device: String },
    SetServerAccess { on: bool, confirmed: bool },
}

impl Change {
    fn words(&self) -> Zeroizing<String> {
        Zeroizing::new(match self {
            Self::Create => "create".to_owned(),
            Self::Ask => "ask".to_owned(),
            Self::ConfirmNumber { approval, number } => format!("confirm {approval} {number}"),
            Self::StopAsking => "stop asking".to_owned(),
            Self::LetIn { approval, number } => format!("let in {approval} {number}"),
            Self::TurnAway { approval } => format!("turn away {approval}"),
            Self::Recover { code } => format!("recover {}", code.as_str()),
            Self::RemoveDevice { device } => format!("remove {device}"),
            Self::SetServerAccess { on, confirmed } => format!("servers {on} {confirmed}"),
        })
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ChangeProblem {
    NotConfirmed,
    RequestReused,
    Key(AccountKeyProblem),
}

impl From<AccountKeyProblem> for ChangeProblem {
    fn from(problem: AccountKeyProblem) -> Self {
        Self::Key(problem)
    }
}

pub struct AccountKeeper {
    keys: Arc<AccountKeys>,
    signed_in: Arc<SignedIn>,
    signal: Notify,
    requests: Mutex<Requests>,
}

impl AccountKeeper {
    #[must_use]
    pub fn new(keys: Arc<AccountKeys>, signed_in: Arc<SignedIn>) -> Self {
        Self {
            keys,
            signed_in,
            signal: Notify::new(),
            requests: Mutex::default(),
        }
    }

    pub async fn keys(&self) -> Result<&AccountKeys, AccountKeyProblem> {
        self.present().await?;
        Ok(&self.keys)
    }

    pub fn looks_soon(&self) {
        self.signal.notify_one();
    }

    pub async fn status(&self) -> Result<StatusView, AccountKeyProblem> {
        self.keys().await?.status().await
    }

    pub async fn approvals(&self) -> Result<Vec<ApprovalView>, AccountKeyProblem> {
        self.keys().await?.approvals().await
    }

    pub async fn devices(&self) -> Result<Vec<DeviceView>, AccountKeyProblem> {
        self.keys().await?.devices().await
    }

    pub async fn change(
        &self,
        caller: Caller,
        request: &str,
        change: Change,
    ) -> Result<StatusView, ChangeProblem> {
        let what = digest_of(&change.words());
        let mut requests = self.requests.lock().await;
        let session = self.present().await?;
        let by = [
            session.account,
            caller.principal_id.clone(),
            request.to_owned(),
        ];
        match requests.asked(&by, &what) {
            Asked::DoneBefore => return Ok(self.keys.status().await?),
            Asked::ForSomethingElse => return Err(ChangeProblem::RequestReused),
            Asked::New => {}
        }
        let changed = self.makes(caller, change).await;
        self.looks_soon();
        changed?;
        requests.done(by, what);
        drop(requests);
        Ok(self.keys.status().await?)
    }

    async fn makes(&self, caller: Caller, change: Change) -> Result<(), ChangeProblem> {
        let keys = &self.keys;
        match change {
            Change::Create => keys.create(caller).await?,
            Change::Ask => keys.ask_to_be_let_in(caller).await.map(drop)?,
            Change::ConfirmNumber { approval, number } => {
                keys.confirm_number(caller, &approval, &number).await?;
            }
            Change::StopAsking => keys.stop_asking(caller).await?,
            Change::LetIn { approval, number } => {
                keys.let_in(caller, &approval, &number).await?;
            }
            Change::TurnAway { approval } => keys.turn_away(caller, &approval).await?,
            Change::Recover { code } => keys.recover(caller, &code).await?,
            Change::RemoveDevice { device } => keys.remove_device(caller, &device).await?,
            Change::SetServerAccess {
                on: true,
                confirmed: false,
            } => return Err(ChangeProblem::NotConfirmed),
            Change::SetServerAccess { on, .. } => keys.set_server_access(caller, on).await?,
        }
        Ok(())
    }

    async fn present(&self) -> Result<Session, AccountKeyProblem> {
        self.signed_in
            .look()
            .await?
            .ok_or(AccountKeyProblem::NotConnected)
    }

    pub async fn run(keeper: Weak<Self>) {
        let mut works = Works::new();
        loop {
            let Some(keeper) = keeper.upgrade() else {
                return;
            };
            works.looks(&keeper).await;
        }
    }

    async fn works_once(&self) -> Ended {
        match self.keys.status().await {
            Ok(view) => match view.status {
                Status::Waiting => return Ended::WaitsForApproval,
                Status::NoneYet | Status::Missing => return Ended::Rested,
                Status::Ready | Status::Changing => {}
            },
            Err(problem) => return ended_with(&problem),
        }
        match self.keys.keep_up().await {
            Ok(Upkept::Resting | Upkept::NeedsUnlock) => Ended::Rested,
            Ok(Upkept::MoreToDo) => Ended::LeftWork,
            Err(problem) => ended_with(&problem),
        }
    }
}

fn ended_with(problem: &AccountKeyProblem) -> Ended {
    match problem {
        AccountKeyProblem::Service(KeyServiceProblem::SlowDown { seconds }) => Ended::AskedToWait {
            ms: u64::from(*seconds) * 1_000,
        },
        _ => Ended::Failed,
    }
}

struct Works {
    began: clock::Instant,
    present: Option<(u64, Session)>,
    pace: Pace,
    signalled: bool,
}

impl Works {
    fn new() -> Self {
        Self {
            began: clock::now(),
            present: None,
            pace: Pace::default(),
            signalled: false,
        }
    }

    fn now_ms(&self) -> u64 {
        let since = clock::now().saturating_duration_since(self.began);
        u64::try_from(since.as_millis()).unwrap_or(u64::MAX)
    }

    async fn looks(&mut self, keeper: &AccountKeeper) {
        let session = keeper.signed_in.look().await.ok().flatten();
        let present = keeper.signed_in.generation().zip(session);
        if self.present != present {
            self.present = present;
            self.pace = Pace::default();
        }
        let wait_ms = self.pace.wait_ms(self.signalled, self.now_ms());
        if self.present.is_some() && wait_ms == 0 {
            self.signalled = false;
            let ended = keeper.works_once().await;
            let session = keeper.signed_in.look().await.ok().flatten();
            if self.present == keeper.signed_in.generation().zip(session) {
                self.pace = self.pace.after(ended, self.now_ms());
            }
            return;
        }
        let wait = LOOKS_AT_THE_VAULT_EVERY.min(match self.present {
            Some(_) => Duration::from_millis(wait_ms),
            None => LOOKS_AT_THE_VAULT_EVERY,
        });
        tokio::select! {
            () = keeper.signal.notified() => self.signalled = true,
            () = keeper.signed_in.changed() => {}
            () = clock::sleep(wait) => {}
        }
    }
}
