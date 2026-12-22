use std::sync::{Arc, Weak};
use std::time::Duration;

use nessa_account_key_core::{Ended, Pace};
use nessa_timer::clock;
use tokio::sync::{Mutex, Notify};
use zeroize::Zeroizing;

use super::requests::{digest_of, ForSomethingElse, Request, Requests};
use super::{
    AccountKeys, ApprovalView, Caller, DeviceView, Initiator, Order, Progress, Session, SignedIn,
    Status, StatusView, StoreProblem, Upkept,
};
use crate::domain::AccountKeyProblem;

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

    pub async fn status(&self, order: &Order) -> Result<StatusView, AccountKeyProblem> {
        self.keys.status_for(order).await
    }

    pub async fn approvals(&self, order: &Order) -> Result<Vec<ApprovalView>, AccountKeyProblem> {
        self.keys.approvals(order).await
    }

    pub async fn devices(&self, order: &Order) -> Result<Vec<DeviceView>, AccountKeyProblem> {
        self.keys.devices(order).await
    }

    pub async fn change(
        &self,
        caller: Caller,
        request: &str,
        change: Change,
    ) -> Result<StatusView, ChangeProblem> {
        let order = self.admits(Initiator::Person(caller.clone())).await?;
        if matches!(
            change,
            Change::SetServerAccess {
                on: true,
                confirmed: false
            }
        ) {
            return Err(ChangeProblem::NotConfirmed);
        }
        let request = Request {
            account: order.session().account.clone(),
            principal: caller.principal_id,
            id: request.to_owned(),
        };
        let mut requests = self.requests.lock().await;
        self.keys.still(&order)?;
        let before = requests
            .starts(&request, digest_of(&change.words()))
            .map_err(|ForSomethingElse| ChangeProblem::RequestReused)?;
        if before != Progress::Done {
            let removes = matches!(change, Change::RemoveDevice { .. });
            let gets_in = matches!(change, Change::Create | Change::Recover { .. });
            let mut changed = self.makes(order.clone(), change).await;
            self.looks_soon();
            if before == Progress::Sent {
                changed = match changed {
                    Err(AccountKeyProblem::DeviceNotFound) if removes => Ok(()),
                    Err(AccountKeyProblem::AlreadyExists)
                        if gets_in && self.is_in(&order).await? =>
                    {
                        Ok(())
                    }
                    changed => changed,
                };
            }
            requests.reaches(
                &request,
                match &changed {
                    Ok(()) => Progress::Done,
                    Err(_) => before.max(order.progress()),
                },
            );
            changed?;
        } else {
            self.keys.writes_every_end().await?;
        }
        drop(requests);
        Ok(self.keys.status_for(&order).await?)
    }

    async fn is_in(&self, order: &Order) -> Result<bool, AccountKeyProblem> {
        let status = self.keys.status_for(order).await?.status;
        Ok(matches!(status, Status::Ready | Status::Changing))
    }

    async fn makes(&self, order: Order, change: Change) -> Result<(), AccountKeyProblem> {
        let keys = &self.keys;
        match change {
            Change::Create => keys.create(order).await?,
            Change::Ask => keys.ask_to_be_let_in(order).await.map(drop)?,
            Change::ConfirmNumber { approval, number } => {
                keys.confirm_number(order, &approval, &number).await?;
            }
            Change::StopAsking => keys.stop_asking(order).await?,
            Change::LetIn { approval, number } => {
                keys.let_in(order, &approval, &number).await?;
            }
            Change::TurnAway { approval } => keys.turn_away(order, &approval).await?,
            Change::Recover { code } => keys.recover(order, &code).await?,
            Change::RemoveDevice { device } => keys.remove_device(order, &device).await?,
            Change::SetServerAccess { on, .. } => keys.set_server_access(order, on).await?,
        }
        Ok(())
    }

    pub async fn admits(&self, initiator: Initiator) -> Result<Order, AccountKeyProblem> {
        self.present().await?;
        self.keys.admits(initiator)
    }

    pub fn still(&self, order: &Order) -> Result<(), AccountKeyProblem> {
        self.keys.still(order)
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
        if self.keys.writes_every_end().await.is_err() {
            return Ended::Failed;
        }
        match self.keys.status().await {
            Ok(view) => match view.status {
                Status::Waiting => return Ended::WaitsForApproval,
                Status::NoneYet | Status::Missing => return Ended::Rested,
                Status::Ready | Status::Changing => {}
            },
            Err(_) => return Ended::Failed,
        }
        match self.keys.keep_up().await {
            Ok(Upkept::Resting | Upkept::NeedsUnlock) => Ended::Rested,
            Ok(Upkept::MoreToDo) => Ended::LeftWork,
            Err(_) => Ended::Failed,
        }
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
        let looked = keeper.signed_in.look().await;
        let is_known = looked != Err(StoreProblem::Unavailable);
        let present = keeper.signed_in.generation().zip(looked.ok().flatten());
        if is_known && (present.is_none() || self.present != present) {
            keeper.keys.nobody_is_ready();
        }
        if is_known && self.present != present {
            self.present = present;
            self.pace = Pace::default();
        }
        let wait = match &self.present {
            Some((_, session)) if is_known => Duration::from_millis(
                self.pace
                    .wait_ms(self.signalled, self.now_ms())
                    .max(keeper.keys.pause_left_ms(&session.account)),
            ),
            _ => LOOKS_AT_THE_VAULT_EVERY,
        };
        if wait.is_zero() {
            self.signalled = false;
            let ended = keeper.works_once().await;
            self.pace = self.pace.after(ended, self.now_ms());
            return;
        }
        tokio::select! {
            () = keeper.signal.notified() => self.signalled = true,
            () = keeper.signed_in.changed() => self.signalled = true,
            () = clock::sleep(wait.min(LOOKS_AT_THE_VAULT_EVERY)) => {}
        }
    }
}
