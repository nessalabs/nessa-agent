use std::sync::{Arc, Weak};
use std::time::Duration;

use nessa_account_key_core::{Ended, Pace};
use nessa_timer::clock;
use tokio::sync::{Mutex, Notify};
use zeroize::Zeroizing;

use super::keys::hold;
use super::requests::{digest_of, ForSomethingElse, Request, Requests};
use super::{
    AccountKeys, Action, ApprovalView, Caller, DeviceView, Holding, Initiator, Order, Pass,
    Progress, Session, SignedIn, Status, StatusView, StoreProblem, Upkept,
};
use crate::domain::{AccountKeyProblem, KeyServiceProblem};

const LOOKS_AT_THE_VAULT_EVERY: Duration = Duration::from_secs(5);

pub enum Change {
    Create {
        nessa_helps: bool,
    },
    SetNessaHelp {
        on: bool,
        confirmed: bool,
    },
    GetInWithNessa,
    Ask,
    ConfirmNumber {
        approval: String,
        number: String,
    },
    StopAsking,
    LetIn {
        approval: String,
        number: String,
    },
    TurnAway {
        approval: String,
    },
    Recover {
        code: Zeroizing<String>,
    },
    StartOver {
        version: u32,
        confirmed: bool,
    },
    RemoveDevice {
        device: String,
        code: Option<Zeroizing<String>>,
    },
    ReplaceCode {
        code: Option<Zeroizing<String>>,
    },
    AcceptReplaced {
        version: u32,
    },
    SetServerAccess {
        on: bool,
        confirmed: bool,
    },
}

fn words_of(code: &Option<Zeroizing<String>>) -> &str {
    code.as_ref().map_or("", |code| code.as_str())
}

impl Change {
    fn action(&self) -> Action {
        match self {
            Self::Create { nessa_helps } => Action::MakeAccountKey {
                nessa_helps: *nessa_helps,
            },
            Self::SetNessaHelp { on, .. } => Action::SetNessaHelp { on: *on },
            Self::GetInWithNessa => Action::GetInWithNessa,
            Self::Ask => Action::AskToBeLetIn,
            Self::ConfirmNumber { approval, .. } => Action::ConfirmNumber {
                approval: approval.clone(),
            },
            Self::StopAsking => Action::StopAsking,
            Self::LetIn { approval, .. } => Action::LetIn {
                approval: approval.clone(),
                device: None,
            },
            Self::TurnAway { approval } => Action::TurnAway {
                approval: approval.clone(),
            },
            Self::Recover { .. } => Action::Recover,
            Self::StartOver { version, .. } => Action::StartOver { version: *version },
            Self::RemoveDevice { device, .. } => Action::RemoveDevice {
                device: device.clone(),
            },
            Self::ReplaceCode { code } => Action::ReplaceRecoveryCode {
                approved: code.is_some(),
            },
            Self::AcceptReplaced { version } => Action::AcceptReplaced { version: *version },
            Self::SetServerAccess { on, .. } => Action::SetServerAccess { on: *on },
        }
    }

    fn words(&self) -> Zeroizing<String> {
        Zeroizing::new(match self {
            Self::Create { nessa_helps } => format!("create {nessa_helps}"),
            Self::SetNessaHelp { on, confirmed } => format!("nessa helps {on} {confirmed}"),
            Self::GetInWithNessa => "get in with nessa".to_owned(),
            Self::Ask => "ask".to_owned(),
            Self::ConfirmNumber { approval, number } => format!("confirm {approval} {number}"),
            Self::StopAsking => "stop asking".to_owned(),
            Self::LetIn { approval, number } => format!("let in {approval} {number}"),
            Self::TurnAway { approval } => format!("turn away {approval}"),
            Self::Recover { code } => format!("recover {}", code.as_str()),
            Self::StartOver { version, confirmed } => {
                format!("start over {version} {confirmed}")
            }
            Self::RemoveDevice { device, code } => format!("remove {device} {}", words_of(code)),
            Self::ReplaceCode { code } => format!("replace the code {}", words_of(code)),
            Self::AcceptReplaced { version } => format!("accept {version}"),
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
    known: std::sync::Mutex<Option<Known>>,
}

struct Known {
    pass: u64,
    status: StatusView,
}

fn as_told_after_sending(problem: AccountKeyProblem) -> AccountKeyProblem {
    match problem {
        AccountKeyProblem::VaultLocked
        | AccountKeyProblem::NotConnected
        | AccountKeyProblem::Service(KeyServiceProblem::SignInRequired) => {
            KeyServiceProblem::Unavailable.into()
        }
        problem => problem,
    }
}

impl AccountKeeper {
    #[must_use]
    pub fn new(keys: Arc<AccountKeys>, signed_in: Arc<SignedIn>) -> Self {
        Self {
            keys,
            signed_in,
            signal: Notify::new(),
            requests: Mutex::default(),
            known: std::sync::Mutex::default(),
        }
    }

    #[must_use]
    pub fn keys(&self) -> &AccountKeys {
        &self.keys
    }

    pub fn looks_soon(&self) {
        self.signal.notify_one();
    }

    pub async fn status(&self, order: &Order) -> Result<StatusView, AccountKeyProblem> {
        let Err(pause) = self.keys.may_go_on_by_itself(&order.session().account) else {
            return self.reads_status(order).await;
        };
        order.holding.still()?;
        let known = hold(&self.known);
        let known = known.as_ref().filter(|one| one.pass == order.pass());
        known.map(|one| one.status.clone()).ok_or(pause)
    }

    pub async fn can_make_keys(&self, order: &Order) -> Result<(), AccountKeyProblem> {
        self.keys.may_go_on_by_itself(&order.session().account)?;
        self.keys.can_record().await?;
        match self.reads_status(order).await?.status {
            status if status.is_in() => Ok(()),
            Status::Replaced { version } => Err(AccountKeyProblem::Replaced { version }),
            _ => Err(AccountKeyProblem::Missing),
        }
    }

    async fn reads_status(&self, order: &Order) -> Result<StatusView, AccountKeyProblem> {
        let status = self.keys.status_for(order).await?;
        *hold(&self.known) = Some(Known {
            pass: order.pass(),
            status: status.clone(),
        });
        Ok(status)
    }

    pub async fn approvals(&self, order: &Order) -> Result<Vec<ApprovalView>, AccountKeyProblem> {
        self.keys.may_go_on_by_itself(&order.session().account)?;
        self.keys.approvals(order).await
    }

    pub async fn devices(&self, order: &Order) -> Result<Vec<DeviceView>, AccountKeyProblem> {
        self.keys.may_go_on_by_itself(&order.session().account)?;
        self.keys.devices(order).await
    }

    pub async fn change(
        &self,
        caller: Caller,
        holding: Arc<Holding>,
        request: &str,
        change: Change,
    ) -> Result<StatusView, ChangeProblem> {
        if matches!(
            change,
            Change::SetServerAccess {
                on: true,
                confirmed: false
            } | Change::SetNessaHelp {
                on: true,
                confirmed: false
            } | Change::StartOver {
                confirmed: false,
                ..
            }
        ) {
            return Err(ChangeProblem::NotConfirmed);
        }
        let request = Request {
            account: holding.pass().session().account.clone(),
            principal: caller.principal_id.clone(),
            id: request.to_owned(),
        };
        let mut requests = self.requests.lock().await;
        let order = Order::new(Initiator::Person(caller), holding);
        let before = requests
            .starts(&request, digest_of(&change.words()))
            .map_err(|ForSomethingElse| ChangeProblem::RequestReused)?;
        if before != Progress::Done {
            let removes = matches!(change, Change::RemoveDevice { .. });
            let gets_in = matches!(
                change,
                Change::Create { .. }
                    | Change::Recover { .. }
                    | Change::StartOver { .. }
                    | Change::GetInWithNessa
            );
            let helps = match &change {
                Change::Create { nessa_helps } => Some(*nessa_helps),
                _ => None,
            };
            let mut changed = self.makes(order.clone(), change).await;
            *hold(&self.known) = None;
            self.looks_soon();
            if before == Progress::Sent {
                changed = match changed {
                    Err(AccountKeyProblem::DeviceNotFound) if removes => Ok(()),
                    Err(AccountKeyProblem::AlreadyExists)
                        if gets_in && self.is_in_as_asked(&order, helps).await? =>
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
            if order.progress() == Progress::NothingSent {
                changed?;
            } else {
                changed.map_err(as_told_after_sending)?;
            }
        } else {
            self.keys.writes_every_end().await?;
        }
        drop(requests);
        let status = self.reads_status(&order).await;
        Ok(status.map_err(as_told_after_sending)?)
    }

    pub async fn status_after_sending(
        &self,
        initiator: Initiator,
    ) -> Result<StatusView, AccountKeyProblem> {
        let status = match self.admits(initiator).await {
            Ok(order) => self.status(&order).await,
            Err(problem) => Err(problem),
        };
        status.map_err(as_told_after_sending)
    }

    pub async fn records_refusal(
        &self,
        caller: Caller,
        session: Session,
        change: Change,
        cause: &'static str,
    ) -> Result<(), AccountKeyProblem> {
        let by = Initiator::Person(caller);
        let action = change.action();
        self.keys.records_refusal(session, by, action, cause).await
    }

    async fn is_in_as_asked(
        &self,
        order: &Order,
        helps: Option<bool>,
    ) -> Result<bool, AccountKeyProblem> {
        let now = self.keys.status_for(order).await?;
        let as_asked = helps.is_none_or(|helps| helps == (now.nessa_helps == Some(true)));
        Ok(now.status.is_in() && as_asked)
    }

    async fn makes(&self, order: Order, change: Change) -> Result<(), AccountKeyProblem> {
        let keys = &self.keys;
        match change {
            Change::Create { nessa_helps } => keys.create(order, nessa_helps).await?,
            Change::SetNessaHelp { on, .. } => keys.set_nessa_help(order, on).await?,
            Change::GetInWithNessa => keys.get_in_with_nessa(order).await?,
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
            Change::StartOver { version, .. } => keys.start_over(order, version).await?,
            Change::RemoveDevice { device, code } => {
                let code = code.as_ref().map(|code| code.as_str());
                keys.remove_device(order, &device, code).await?;
            }
            Change::ReplaceCode { code } => {
                let code = code.as_ref().map(|code| code.as_str());
                keys.replace_code(order, code).await?;
            }
            Change::AcceptReplaced { version } => keys.accept_replaced(order, version).await?,
            Change::SetServerAccess { on, .. } => keys.set_server_access(order, on).await?,
        }
        Ok(())
    }

    #[must_use]
    pub fn signed_in(&self) -> &SignedIn {
        &self.signed_in
    }

    pub async fn admits(&self, initiator: Initiator) -> Result<Order, AccountKeyProblem> {
        self.keys.admits(initiator).await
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
        let status = match self.keys.admits(Initiator::Upkeep).await {
            Ok(order) => self.reads_status(&order).await,
            Err(problem) => Err(problem),
        };
        match status {
            Ok(view) => match view.status {
                Status::Waiting => return Ended::WaitsForApproval,
                status if !status.is_in() => return Ended::Rested,
                _ => {}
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
    present: Option<Pass>,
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
        let looked = keeper.signed_in.pass().await;
        let is_known = !matches!(looked, Err(StoreProblem::Unavailable));
        let present = looked.ok().flatten();
        let is_the_same =
            self.present.as_ref().map(Pass::number) == present.as_ref().map(Pass::number);
        if is_known && (present.is_none() || !is_the_same) {
            keeper.keys.nobody_is_ready();
        }
        if is_known && !is_the_same {
            self.present = present;
            self.pace = Pace::default();
        }
        let wait = match &self.present {
            Some(pass) if is_known => Duration::from_millis(
                self.pace
                    .wait_ms(self.signalled, self.now_ms())
                    .max(keeper.keys.pause_left_ms(&pass.session().account)),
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
