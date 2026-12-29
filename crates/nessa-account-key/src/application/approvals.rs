use nessa_account_key_core::{may_answer, Joining, LettingIn};
use nessa_cloud_contract::{
    AccountKeyHalves, AnswerApprovalRequest, Approval, ApprovalAnswer, ApprovalShown,
    AskForApprovalRequest, CloseApprovalRequest, ShowApprovalRequest,
};
use nessa_cloud_sealing::{
    approval_number, approval_promise, from_text_32, random_id, signing_half, to_text,
    AccountKeys as KeyPairs, Answering, ApprovalNonce, Asking, Halves, SealingProblem,
    DEVICE_PREFIX,
};

use super::{
    following::Trusted,
    keys::{Checked, In, Open},
    line::{Line, Recorded},
    upkeep::code_waits,
    AccountKeys, Action, Initiator, Order, Person, Session, Status, StatusView,
};
use crate::domain::{
    has_hex, with_device, AccountKeyProblem, Answered, ComparedDevice, DeviceCard, Kept,
    KeptJoining, KeptLettingIn, KeyServiceProblem, SentYes, APPROVAL_LASTS_MS,
};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct JoiningView {
    pub approval: String,
    pub number: Option<String>,
    pub confirmed: bool,
    pub expires_at_ms: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ApprovalView {
    pub approval: String,
    pub device: String,
    pub number: Option<String>,
    pub expires_at_ms: u64,
}

struct Record {
    approval: String,
    device: String,
    revision: u64,
    expires_at_ms: u64,
    step: Step,
}

enum Step {
    Asked(String),
    Answered(ApprovalAnswer),
    Shown(ApprovalShown),
    Closed,
}

fn read(approval: Approval) -> Result<Record, KeyServiceProblem> {
    let (approval, device, revision, expires_at_ms, step) = match approval {
        Approval::Asked {
            approval,
            device,
            revision,
            expires_at_ms,
            promise,
        } => (
            approval,
            device,
            revision,
            expires_at_ms,
            Step::Asked(promise),
        ),
        Approval::Answered {
            approval,
            device,
            revision,
            expires_at_ms,
            answer,
        } => (
            approval,
            device,
            revision,
            expires_at_ms,
            Step::Answered(answer),
        ),
        Approval::Shown {
            approval,
            device,
            revision,
            expires_at_ms,
            shown,
        } => (
            approval,
            device,
            revision,
            expires_at_ms,
            Step::Shown(shown),
        ),
        Approval::Closed {
            approval,
            device,
            revision,
            expires_at_ms,
        } => (approval, device, revision, expires_at_ms, Step::Closed),
    };
    let fits = has_hex(&approval, "approval_", 32)
        && has_hex(&device, DEVICE_PREFIX, 32)
        && match &step {
            Step::Asked(promise) => has_hex(promise, "sha256:", 64),
            Step::Answered(answer) => has_hex(&answer.by, DEVICE_PREFIX, 32),
            Step::Shown(_) | Step::Closed => true,
        };
    fits.then_some(Record {
        approval,
        device,
        revision,
        expires_at_ms,
        step,
    })
    .ok_or(KeyServiceProblem::Malformed)
}

fn read_answer(answer: &ApprovalAnswer) -> Result<Answered, SealingProblem> {
    Ok(Answered {
        by: answer.by.clone(),
        signing: from_text_32(&answer.signing)?,
        nonce: from_text_32(&answer.nonce)?,
        version: answer.account_key.version,
        halves: Halves {
            sealing: from_text_32(&answer.account_key.sealing)?,
            signing: from_text_32(&answer.account_key.signing)?,
        },
    })
}

fn read_shown(
    device: &str,
    shown: &ApprovalShown,
) -> Result<(DeviceCard, ApprovalNonce), SealingProblem> {
    Ok((
        DeviceCard {
            device: device.to_owned(),
            sealing: from_text_32(&shown.sealing)?,
            signing: from_text_32(&shown.signing)?,
        },
        ApprovalNonce::read(&from_text_32(&shown.nonce)?)?,
    ))
}

fn fits(account: &str, device: &str, promise: &str, shown: &ApprovalShown) -> bool {
    read_shown(device, shown)
        .is_ok_and(|(card, nonce)| approval_promise(asking(account, &card, &nonce)) == promise)
}

fn asking<'a>(account: &'a str, card: &'a DeviceCard, nonce: &'a ApprovalNonce) -> Asking<'a> {
    Asking {
        account,
        device: &card.device,
        sealing: &card.sealing,
        signing: &card.signing,
        nonce,
    }
}

fn number(
    account: &str,
    card: &DeviceCard,
    nonce: &ApprovalNonce,
    answer: &Answered,
) -> Result<String, SealingProblem> {
    let answer_nonce = ApprovalNonce::read(&answer.nonce)?;
    Ok(approval_number(
        asking(account, card, nonce),
        Answering {
            by: &answer.by,
            signing: &answer.signing,
            nonce: &answer_nonce,
            version: answer.version,
            halves: &answer.halves,
        },
    ))
}

fn joining_number(line: &Line, joining: &KeptJoining) -> Result<Option<String>, SealingProblem> {
    let Joining::Answered { answer, .. } = &joining.progress else {
        return Ok(None);
    };
    number(
        &line.session().account,
        &line.card()?,
        &joining.nonce,
        answer,
    )
    .map(Some)
}

fn letting_in_number(
    session: &Session,
    one: &KeptLettingIn,
) -> Result<Option<String>, SealingProblem> {
    let Some(shown) = one.progress.shown() else {
        return Ok(None);
    };
    let (card, nonce) = read_shown(&one.device, shown)?;
    number(&session.account, &card, &nonce, &one.answer).map(Some)
}

fn joining_view(open: &Open) -> Result<Option<JoiningView>, AccountKeyProblem> {
    let Some(joining) = &open.kept.joining else {
        return Ok(None);
    };
    Ok(Some(JoiningView {
        approval: joining.approval.clone().unwrap_or_default(),
        number: joining_number(&open.line, joining)?,
        confirmed: matches!(
            joining.progress,
            Joining::Answered {
                confirmed: true,
                ..
            }
        ),
        expires_at_ms: joining.expires_at_ms,
    }))
}

fn ends(kept: &mut Kept, approval: &str) {
    for one in &mut kept.letting_in {
        one.over |= one.approval == approval;
    }
}

impl AccountKeys {
    pub async fn status(&self) -> Result<StatusView, AccountKeyProblem> {
        let holding = self.holds().await?;
        let _turn = self.turn.lock().await;
        let open = self.open(&holding).await?;
        self.status_of(open).await
    }

    pub async fn status_for(&self, order: &Order) -> Result<StatusView, AccountKeyProblem> {
        let _turn = self.turn.lock().await;
        let open = self.open(&order.holding).await?;
        self.status_of(open).await
    }

    async fn status_of(&self, mut open: Open) -> Result<StatusView, AccountKeyProblem> {
        if open.kept.joining.is_some() {
            self.go_on_joining(&mut open).await?;
        }
        let found = match self.refresh(&mut open).await {
            Err(AccountKeyProblem::Replaced { version }) => {
                return Ok(StatusView {
                    status: Status::Replaced { version },
                    server_access: None,
                    new_code_waits: false,
                    joining: None,
                    closed_version: None,
                    nessa_helps: None,
                })
            }
            found => found?,
        };
        if let Some(now) = found {
            let code = self.vault_code(&open.line).await?;
            let nessa_helps = self.nessa_helps(&open.line, Some(&now.record)).await?;
            return Ok(StatusView {
                new_code_waits: code_waits(code, now.code()),
                status: if open.kept.keys_left() {
                    Status::Changing
                } else {
                    Status::Ready
                },
                server_access: Some(now.has_servers()),
                joining: None,
                closed_version: None,
                nessa_helps,
            });
        }
        let joining = joining_view(&open)?;
        let record = open.line.account_key().await?;
        let status = if joining.is_some() {
            Status::Waiting
        } else if record.is_some() {
            Status::Missing
        } else {
            Status::NoneYet
        };
        let nessa_helps = self.nessa_helps(&open.line, record.as_ref()).await?;
        Ok(StatusView {
            status,
            server_access: None,
            new_code_waits: false,
            joining,
            closed_version: record.map(|record| record.public_key.version),
            nessa_helps,
        })
    }

    pub async fn ask_to_be_let_in(&self, order: Order) -> Result<JoiningView, AccountKeyProblem> {
        let _turn = self.turn.lock().await;
        let action = Action::AskToBeLetIn;
        let (mut open, by) = self.open_for(&order, &action).await?;
        let line = open.line.clone();
        self.audited(&line, by, action, async |_| {
            if self.refresh(&mut open).await?.is_some() {
                return Err(AccountKeyProblem::AlreadyExists);
            }
            if open.line.account_key().await?.is_none() {
                return Err(AccountKeyProblem::Missing);
            }
            open.kept.joining = Some(KeptJoining {
                request: random_id(&*self.world.entropy, "request_")?,
                nonce: ApprovalNonce::random(&*self.world.entropy)?,
                approval: None,
                expires_at_ms: self.world.clock.now_ms() + APPROVAL_LASTS_MS,
                progress: Joining::Asked,
            });
            self.save(&open).await
        })
        .await?;
        self.go_on_joining(&mut open).await?;
        joining_view(&open)?.ok_or(AccountKeyProblem::ApprovalNotFound)
    }

    pub async fn confirm_number(
        &self,
        order: Order,
        approval: &str,
        typed: &str,
    ) -> Result<(), AccountKeyProblem> {
        let _turn = self.turn.lock().await;
        let action = Action::ConfirmNumber {
            approval: approval.to_owned(),
        };
        let (mut open, by) = self.open_for(&order, &action).await?;
        let line = open.line.clone();
        self.audited(&line, by, action, async |_| {
            let now = self.world.clock.now_ms();
            let mut joining = open
                .kept
                .joining
                .clone()
                .filter(|one| one.approval.as_deref() == Some(approval))
                .filter(|one| now < one.expires_at_ms)
                .ok_or(AccountKeyProblem::ApprovalNotFound)?;
            let shown = joining_number(&line, &joining)?;
            if shown.as_deref() != Some(typed) {
                return Err(AccountKeyProblem::ApprovalNumberWrong);
            }
            joining.progress = joining.progress.confirms(true);
            open.kept.joining = Some(joining);
            self.save(&open).await
        })
        .await?;
        match self.go_on_joining(&mut open).await {
            Err(AccountKeyProblem::Service(_)) | Ok(()) => Ok(()),
            Err(problem) => Err(problem),
        }
    }

    pub async fn stop_asking(&self, order: Order) -> Result<(), AccountKeyProblem> {
        let _turn = self.turn.lock().await;
        let action = Action::StopAsking;
        let (mut open, by) = self.open_for(&order, &action).await?;
        let line = open.line.clone();
        self.audited(&line, by, action, async |on| {
            let Some(joining) = open.kept.joining.take() else {
                return Ok(());
            };
            self.save(&open).await?;
            if let Some(approval) = joining.approval {
                self.close(&on, &open, &approval).await?;
            }
            Ok(())
        })
        .await
    }

    async fn close(
        &self,
        on: &Recorded,
        open: &Open,
        approval: &str,
    ) -> Result<(), AccountKeyProblem> {
        for _ in 0..2 {
            let found = open.line.approval(approval).await?;
            let Some(record) = found.map(read).transpose()? else {
                return Ok(());
            };
            if matches!(record.step, Step::Closed) {
                return Ok(());
            }
            let request = CloseApprovalRequest {
                request_id: random_id(&*self.world.entropy, "request_")?,
                revision: record.revision,
            };
            match open.line.close_approval(on, approval, &request).await {
                Ok(()) | Err(AccountKeyProblem::Service(KeyServiceProblem::NotFound)) => {
                    return Ok(())
                }
                Err(AccountKeyProblem::Service(KeyServiceProblem::Changed { .. })) => {}
                Err(problem) => return Err(problem),
            }
        }
        Err(KeyServiceProblem::Unavailable.into())
    }

    async fn go_on_joining(&self, open: &mut Open) -> Result<(), AccountKeyProblem> {
        let Some(mut joining) = open.kept.joining.clone() else {
            return Ok(());
        };
        let confirmed = matches!(
            joining.progress,
            Joining::Answered {
                confirmed: true,
                ..
            }
        );
        if confirmed {
            return self.finish_joining(open, &joining).await;
        }
        if self.world.clock.now_ms() >= joining.expires_at_ms {
            return self.stop_joining(open).await;
        }
        let device = open.line.session().device.clone();
        let card = open.line.card()?;
        let record = match &joining.approval {
            Some(approval) => open.line.approval(approval).await?.map(read).transpose()?,
            None => {
                let request = AskForApprovalRequest {
                    request_id: joining.request.clone(),
                    device: device.clone(),
                    promise: approval_promise(asking(
                        &open.line.session().account,
                        &card,
                        &joining.nonce,
                    )),
                };
                let line = open.line.clone();
                let asked = self
                    .audited(
                        &line,
                        Initiator::Upkeep,
                        Action::AskForApproval,
                        async |on| line.ask_for_approval(&on, &request).await,
                    )
                    .await?;
                Some(read(asked)?)
            }
        };
        let Some(record) = record.filter(|one| !matches!(one.step, Step::Closed)) else {
            return self.stop_joining(open).await;
        };
        if record.device != device {
            return Err(KeyServiceProblem::Malformed.into());
        }
        if joining.approval.is_none() {
            joining.approval = Some(record.approval.clone());
            joining.expires_at_ms = joining.expires_at_ms.min(record.expires_at_ms);
            open.kept.joining = Some(joining.clone());
            self.save(open).await?;
        }
        let Step::Answered(answer) = &record.step else {
            return Ok(());
        };
        joining.progress = joining.progress.reads(read_answer(answer)?);
        open.kept.joining = Some(joining.clone());
        self.save(open).await?;
        if !joining.progress.may_show() {
            return Ok(());
        }
        let shown = ShowApprovalRequest {
            request_id: random_id(&*self.world.entropy, "request_")?,
            revision: record.revision,
            shown: ApprovalShown {
                sealing: to_text(&card.sealing),
                signing: to_text(&card.signing),
                nonce: to_text(joining.nonce.expose()),
            },
        };
        let line = open.line.clone();
        let action = Action::ShowApproval {
            approval: record.approval.clone(),
        };
        let sent = self
            .audited(&line, Initiator::Upkeep, action, async |on| {
                line.show_approval(&on, &record.approval, &shown).await
            })
            .await;
        match sent {
            Ok(_) | Err(AccountKeyProblem::Service(KeyServiceProblem::Changed { .. })) => Ok(()),
            Err(AccountKeyProblem::Service(KeyServiceProblem::NotFound)) => {
                self.stop_joining(open).await
            }
            Err(problem) => Err(problem),
        }
    }

    async fn stop_joining(&self, open: &mut Open) -> Result<(), AccountKeyProblem> {
        open.kept.joining = None;
        self.save(open).await
    }

    async fn finish_joining(
        &self,
        open: &mut Open,
        joining: &KeptJoining,
    ) -> Result<(), AccountKeyProblem> {
        let Joining::Answered { answer, .. } = &joining.progress else {
            return Ok(());
        };
        if self.world.clock.now_ms() >= joining.expires_at_ms + APPROVAL_LASTS_MS {
            return self.stop_joining(open).await;
        }
        let named = Person {
            version: answer.version,
            halves: answer.halves,
        };
        let Some(record) = open.line.account_key().await? else {
            return Ok(());
        };
        let newest = &record.public_key;
        let Some((_, known)) = self.key_with(&open.line, newest, &named).await? else {
            return Err(AccountKeyProblem::NotTrusted);
        };
        let trusted = Trusted::known(&known);
        let found = match self.check(open, &trusted, record).await? {
            Checked::In(found) => found,
            Checked::OutOfReach(_) => return Err(AccountKeyProblem::NotTrusted),
            Checked::LeftOut(_) | Checked::Replaced { .. } | Checked::TooFar(_) => return Ok(()),
        };
        let opened = Answered {
            halves: found.keys_of(answer.version)?.halves(),
            ..answer.clone()
        };
        if !joining.progress.is_in_with(&opened) {
            return Err(AccountKeyProblem::NotTrusted);
        }
        let line = open.line.clone();
        let approver = ComparedDevice {
            device: answer.by.clone(),
            signing: answer.signing,
        };
        self.audited(&line, Initiator::Upkeep, Action::GetIn, async |_| {
            open.kept.compares(approver);
            self.goes_on_with(open, found).await
        })
        .await
        .map(|_| ())
    }

    pub async fn approvals(&self, order: &Order) -> Result<Vec<ApprovalView>, AccountKeyProblem> {
        let _turn = self.turn.lock().await;
        let mut open = self.open(&order.holding).await?;
        let now = self.is_in(&mut open).await?;
        let listed = open.line.approvals().await?;
        let time = self.world.clock.now_ms();
        let before = open.kept.letting_in.len();
        open.kept
            .letting_in
            .retain(|one| time < one.counts_until_ms);
        if open.kept.letting_in.len() != before {
            self.save(&open).await?;
        }
        for record in listed.into_iter().map(read) {
            let record = record?;
            if record.device != open.line.session().device && time < record.expires_at_ms {
                self.read_approval(&mut open, &now, record, time).await?;
            }
        }
        open.kept
            .letting_in
            .iter()
            .filter(|one| !one.over && time < one.expires_at_ms)
            .map(|one| {
                Ok(ApprovalView {
                    approval: one.approval.clone(),
                    device: one.device.clone(),
                    number: letting_in_number(open.line.session(), one)?,
                    expires_at_ms: one.expires_at_ms,
                })
            })
            .collect()
    }

    async fn read_approval(
        &self,
        open: &mut Open,
        now: &In,
        record: Record,
        time: u64,
    ) -> Result<(), AccountKeyProblem> {
        let at = open
            .kept
            .letting_in
            .iter()
            .position(|one| one.approval == record.approval);
        if at.is_some_and(|at| open.kept.letting_in[at].over) {
            return Ok(());
        }
        match (record.step, at) {
            (Step::Asked(promise), None) => {
                let counted = open.kept.letting_in.iter().map(|one| one.counts_until_ms);
                if !may_answer(counted, time, Kept::MOST_LETTING_IN) {
                    return Ok(());
                }
                let halves = KeyPairs::of(&now.own.secret)?.halves();
                let one = KeptLettingIn {
                    approval: record.approval,
                    device: record.device,
                    expires_at_ms: record.expires_at_ms.min(time + APPROVAL_LASTS_MS),
                    counts_until_ms: time + APPROVAL_LASTS_MS,
                    over: false,
                    answer_request: random_id(&*self.world.entropy, "request_")?,
                    answer: Answered {
                        by: open.line.session().device.clone(),
                        signing: signing_half(&open.line.keys().signing),
                        nonce: *ApprovalNonce::random(&*self.world.entropy)?.expose(),
                        version: now.record.public_key.version,
                        halves,
                    },
                    progress: LettingIn::keeps(promise),
                };
                self.answer(open, &one, record.revision).await
            }
            (Step::Asked(_), Some(at)) => {
                let one = open.kept.letting_in[at].clone();
                self.answer(open, &one, record.revision).await
            }
            (Step::Shown(shown), Some(at)) => {
                let account = open.line.session().account.clone();
                let one = &mut open.kept.letting_in[at];
                if one.progress.shown().is_some() {
                    return Ok(());
                }
                let device = one.device.clone();
                one.progress = one.progress.clone().reads(shown, |promise, shown| {
                    fits(&account, &device, promise, shown)
                });
                self.save(open).await
            }
            (Step::Closed, Some(at)) => {
                open.kept.letting_in[at].over = true;
                self.save(open).await
            }
            (Step::Answered(answer), Some(at)) if answer.by != open.line.session().device => {
                open.kept.letting_in[at].over = true;
                self.save(open).await
            }
            (Step::Answered(_), Some(_))
            | (Step::Answered(_) | Step::Shown(_) | Step::Closed, None) => Ok(()),
        }
    }

    async fn answer(
        &self,
        open: &mut Open,
        one: &KeptLettingIn,
        revision: u64,
    ) -> Result<(), AccountKeyProblem> {
        let request = AnswerApprovalRequest {
            request_id: one.answer_request.clone(),
            revision,
            answer: ApprovalAnswer {
                by: one.answer.by.clone(),
                signing: to_text(&one.answer.signing),
                nonce: to_text(&one.answer.nonce),
                account_key: AccountKeyHalves {
                    version: one.answer.version,
                    sealing: to_text(&one.answer.halves.sealing),
                    signing: to_text(&one.answer.halves.signing),
                },
            },
        };
        let line = open.line.clone();
        let action = Action::AnswerApproval {
            approval: one.approval.clone(),
            device: one.device.clone(),
        };
        let sent = self
            .audited(&line, Initiator::Upkeep, action, async |on| {
                let is_kept = |kept: &KeptLettingIn| kept.approval == one.approval;
                if !open.kept.letting_in.iter().any(is_kept) {
                    open.kept.letting_in.push(one.clone());
                    self.save(open).await?;
                }
                open.line
                    .answer_approval(&on, &one.approval, &request)
                    .await
            })
            .await;
        match sent {
            Ok(_) => Ok(()),
            Err(AccountKeyProblem::Service(
                KeyServiceProblem::Changed { .. } | KeyServiceProblem::NotFound,
            )) => {
                ends(&mut open.kept, &one.approval);
                self.save(open).await
            }
            Err(problem) => Err(problem),
        }
    }

    pub async fn let_in(
        &self,
        order: Order,
        approval: &str,
        typed: &str,
    ) -> Result<(), AccountKeyProblem> {
        let _turn = self.turn.lock().await;
        let unread = Action::LetIn {
            approval: approval.to_owned(),
            device: None,
        };
        let (mut open, by) = self.open_for(&order, &unread).await?;
        let line = open.line.clone();
        let one = open
            .kept
            .letting_in
            .iter()
            .find(|one| one.approval == approval && !one.over)
            .cloned();
        let action = Action::LetIn {
            approval: approval.to_owned(),
            device: one.as_ref().map(|one| one.device.clone()),
        };
        self.audited(&line, by, action, async |on| {
            let one = one.ok_or(AccountKeyProblem::ApprovalNotFound)?;
            let time = self.world.clock.now_ms();
            if time >= one.expires_at_ms {
                return Err(AccountKeyProblem::ApprovalNotFound);
            }
            let same = letting_in_number(line.session(), &one)?.as_deref() == Some(typed);
            let shown = one
                .progress
                .may_let_in(same, time, one.expires_at_ms)
                .ok_or(AccountKeyProblem::ApprovalNumberWrong)?;
            let (card, _) = read_shown(&one.device, shown)?;
            let version = self.is_in(&mut open).await?.version();
            let sent = SentYes {
                approval: approval.to_owned(),
                device: one.device.clone(),
                version,
            };
            if !open.kept.sent_yes.contains(&sent) {
                if open.kept.sent_yes.len() == Kept::MOST_LETTING_IN {
                    return Err(KeyServiceProblem::Unavailable.into());
                }
                open.kept.sent_yes.push(sent);
            }
            open.kept.compares(card.compared());
            self.save(&open).await?;
            let introduction = line.introducer(&open.kept).introduces(&card);
            self.change(&on, &mut open, |now| {
                if now.version() != version {
                    return Err(AccountKeyProblem::KeyChanging);
                }
                Ok(Some(with_device(
                    &*self.world.entropy,
                    &now.record,
                    &now.own.secret,
                    &card,
                    vec![introduction.clone()],
                )?))
            })
            .await?;
            ends(&mut open.kept, approval);
            open.kept.sent_yes.retain(|one| one.approval != approval);
            self.save(&open).await
        })
        .await
    }

    pub async fn turn_away(&self, order: Order, approval: &str) -> Result<(), AccountKeyProblem> {
        let _turn = self.turn.lock().await;
        let action = Action::TurnAway {
            approval: approval.to_owned(),
        };
        let (mut open, by) = self.open_for(&order, &action).await?;
        let line = open.line.clone();
        self.audited(&line, by, action, async |on| {
            self.is_in(&mut open).await?;
            let is_open = |one: &KeptLettingIn| one.approval == approval && !one.over;
            let is_open = open.kept.letting_in.iter().any(is_open);
            let mut yes = open.kept.sent_yes.iter();
            if yes.any(|one| one.approval == approval) {
                return Err(AccountKeyProblem::RecoveryCodeNeeded);
            }
            if !is_open {
                return Err(AccountKeyProblem::ApprovalNotFound);
            }
            self.close(&on, &open, approval).await?;
            ends(&mut open.kept, approval);
            self.save(&open).await
        })
        .await
    }
}
