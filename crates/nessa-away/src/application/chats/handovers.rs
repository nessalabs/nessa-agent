use super::{
    moves::keep_looking,
    parcels::{Parcels, Sent},
    Asker, ChatMoves, ChatStands, Handed, InvitationDesk, ParcelFiles, ParcelKeys, Received,
    SignedInAs,
};
use crate::{
    application::{aways::now_ms, keeper::waits},
    domain::{
        ApprovalMode, AwayError, AwayEvent, Between, CameBack, ChatCard, ChatRecord, ChatRuns,
        Giver, HandedChat, ReceivedChat, Seat, Wish, ENDED,
    },
};
use nessa_away_core::ChatPlace;
use nessa_cloud_contract::{Invitation, InvitationState, ParcelState, ParcelWay};
use nessa_cloud_sealing::{random_id, Entropy};
use nessa_handover_core::{Back, GiverStep, SeatEvent, SeatStep, Stands, TakenBy};
use std::{
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Mutex, MutexGuard, PoisonError,
    },
    time::Duration,
};
use tokio::sync::Notify;

const STEPS: usize = 16;
const HERE: &str = "here";

type OnChange = Arc<dyn Fn() + Send + Sync>;

pub struct Handovers {
    moves: Arc<ChatMoves>,
    parcels: Parcels,
    look_every: Duration,
    wakes: Notify,
    is_news: AtomicBool,
    on_change: Mutex<Vec<OnChange>>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Asks {
    pub between: Between,
    pub title: String,
    pub bytes: u64,
    pub since_ms: u64,
}

fn stands(invitation: Option<&Invitation>) -> Stands {
    let Some(invitation) = invitation else {
        return Stands::Unknown;
    };
    match invitation.state {
        InvitationState::Packing => Stands::Packing,
        InvitationState::Waiting => Stands::Waiting,
        InvitationState::Accepted => Stands::Accepted,
        InvitationState::TakenBack => Stands::TakenBack,
        InvitationState::Gone => Stands::Gone,
        InvitationState::Declined | InvitationState::Cancelled | InvitationState::Expired => {
            Stands::Ended
        }
        InvitationState::Returned => {
            Stands::Returned(match invitation.back.as_ref().map(|back| back.state) {
                Some(ParcelState::Packing) => Back::Packing,
                Some(ParcelState::Ready) => Back::Ready,
                Some(ParcelState::Taken) => Back::Taken,
                Some(ParcelState::Expired) => Back::Expired,
                Some(ParcelState::Lost) | None => Back::Lost,
            })
        }
    }
}

fn taken(invitation: Option<&Invitation>, me: &SignedInAs) -> TakenBy {
    match invitation.and_then(|one| one.to_device.as_ref()) {
        None => TakenBy::Nobody,
        Some(device) if *device == me.device => TakenBy::ThisComputer,
        Some(_) => TakenBy::Another,
    }
}

fn chat_of(invitation: &str) -> Result<String, AwayError> {
    let digits = invitation.strip_prefix("invitation_");
    let id = digits.and_then(|digits| uuid::Uuid::try_parse(digits).ok());
    id.map(|id| id.to_string())
        .ok_or_else(|| AwayError::Stays("this isn't an invitation".into()))
}

fn ended_as(invitation: Option<&Invitation>, name: &str) -> Option<String> {
    Some(match invitation?.state {
        InvitationState::Declined => format!("{name} declined"),
        InvitationState::Expired => format!("{name} didn't take it in three days"),
        InvitationState::Gone => format!("{name}'s account was deleted"),
        InvitationState::Returned => match invitation?.back.as_ref()?.state {
            ParcelState::Lost => {
                format!("{name}'s account was deleted before their work came back")
            }
            _ => format!("{name} handed it back"),
        },
        _ => return None,
    })
}

fn at_home() -> ChatRuns {
    ChatRuns::Ours {
        place: ChatPlace::at_home(),
        machine: HERE.to_owned(),
    }
}

fn may_pass(error: &AwayError) -> bool {
    matches!(
        error,
        AwayError::Cloud(_)
            | AwayError::Record(_)
            | AwayError::Unrecorded(_)
            | AwayError::NoSignIn(_)
            | AwayError::AtWork
    )
}

fn is_held(record: &ChatRecord) -> bool {
    matches!(&record.runs, ChatRuns::Received(received) if received.seat == Seat::Held)
}

fn another_account() -> AwayError {
    AwayError::NoSignIn("Sign in to Nessa with the account this chat was handed over with".into())
}

impl Handovers {
    pub fn new(
        moves: Arc<ChatMoves>,
        desk: Arc<dyn InvitationDesk>,
        keys: Arc<dyn ParcelKeys>,
        files: Arc<dyn ParcelFiles>,
        entropy: Arc<dyn Entropy>,
        look_every: Duration,
    ) -> Self {
        Self {
            moves,
            parcels: Parcels {
                desk,
                keys,
                files,
                entropy,
            },
            look_every,
            wakes: Notify::new(),
            is_news: AtomicBool::new(false),
            on_change: Mutex::default(),
        }
    }

    pub async fn may_hand(&self, chat: &str, who: &Asker<'_>) -> Result<bool, AwayError> {
        let here = &self.moves.here;
        match self.read(chat)? {
            Some(record)
                if matches!(record.runs, ChatRuns::Received(_)) && !here.is_known(chat).await? =>
            {
                here.may_move_from(chat, &record.who, who).await
            }
            _ => self.moves.may_move(chat, who).await,
        }
    }

    pub fn chat_of(invitation: &str) -> Result<String, AwayError> {
        chat_of(invitation)
    }

    fn wake(&self) {
        self.wakes.notify_one();
    }

    pub fn may_have_changed(&self) {
        self.is_news.store(true, Ordering::SeqCst);
        self.wake();
        self.changed();
    }

    pub fn on_change(&self, run: impl Fn() + Send + Sync + 'static) {
        self.listeners().push(Arc::new(run));
    }

    fn changed(&self) {
        let listeners = self.listeners().clone();
        for run in listeners {
            run();
        }
    }

    fn listeners(&self) -> MutexGuard<'_, Vec<OnChange>> {
        self.on_change
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }

    pub fn read(&self, chat: &str) -> Result<Option<ChatRecord>, AwayError> {
        self.moves.read(chat)
    }

    pub fn list(&self) -> Result<(Vec<ChatRecord>, Vec<String>), AwayError> {
        let (mut records, unreadable) = self.moves.list()?;
        records.retain(|record| record.between().is_some());
        Ok((records, unreadable))
    }

    async fn me(&self) -> Result<SignedInAs, AwayError> {
        self.parcels.desk.signed_in().await?.ok_or_else(|| {
            AwayError::NoSignIn("Sign in to Nessa on this computer to hand chats over".into())
        })
    }

    async fn asked(&self, id: &str, me: &SignedInAs) -> Result<Option<Invitation>, AwayError> {
        let asked = self.parcels.desk.read(id).await?;
        if self.me().await? == *me {
            Ok(asked)
        } else {
            Err(another_account())
        }
    }

    async fn name_of(&self, account: &str) -> Result<String, AwayError> {
        let person = self.parcels.desk.person(account).await?;
        let username = person.and_then(|person| person.username);
        Ok(username.unwrap_or_else(|| "someone".into()))
    }

    fn keep(
        &self,
        record: &mut ChatRecord,
        runs: ChatRuns,
        action: &'static str,
        cause: &str,
    ) -> Result<(), AwayError> {
        let before = format!("{:?}", record.runs);
        record.runs = runs;
        record.trouble = None;
        record.failures = 0;
        record.waits_until_ms = 0;
        self.note(record, before, action, cause, None)
    }

    fn note(
        &self,
        record: &mut ChatRecord,
        before: String,
        action: &'static str,
        cause: &str,
        failure: Option<&'static str>,
    ) -> Result<(), AwayError> {
        let event = AwayEvent {
            at_ms: now_ms(),
            thread: record.chat.clone(),
            machine: HERE.into(),
            action: action.into(),
            before,
            after: format!("{:?}", record.runs),
            cause: cause.to_owned(),
            failure: failure.map(Into::into),
            initiator: record.who.clone(),
        };
        self.moves.ledger.keep(record, event)?;
        self.changed();
        Ok(())
    }

    fn troubled(&self, chat: &str, error: &AwayError) {
        let Ok(Some(mut record)) = self.moves.ledger.read(chat) else {
            return;
        };
        if record.has_ended() {
            return;
        }
        let is_new = record.trouble.as_deref() != Some(error.to_string().as_str());
        record.trouble = Some(error.to_string());
        record.failures = record.failures.saturating_add(1);
        let first = self.moves.settings.first_wait;
        record.waits_until_ms = waits(record.failures, first).map_or(0, |wait| now_ms() + wait);
        let kept = if is_new {
            let (now, cause) = (format!("{:?}", record.runs), error.to_string());
            let word = Some(error.word());
            self.note(&mut record, now, "chat_handover_failed", &cause, word)
        } else {
            self.moves.ledger.save(&record)
        };
        if let Err(kept) = kept {
            let (kept, error) = (kept.word(), error.word());
            tracing::warn!(
                kept,
                error,
                chat,
                "a failed step of a handover was not recorded"
            );
        }
    }

    pub async fn hand_off(&self, chat: &str, to: &str, who: &str) -> Result<ChatRecord, AwayError> {
        let _held = self.moves.locks.of(chat).lock_owned().await;
        let stays = |why: &str| Err(AwayError::Stays(why.into()));
        let me = self.me().await?;
        let to = to.trim().trim_start_matches('@').to_lowercase();
        let nobody = || AwayError::Stays(format!("nobody on Nessa is called {to}"));
        let person = self.parcels.desk.named(&to).await?.ok_or_else(nobody)?;
        if me.account == person.account {
            return stays("this is your own account");
        }
        let known = self.moves.ledger.read(chat)?;
        if known.is_none() && self.moves.aways.placed(chat)?.is_some() {
            return stays("this thread works on a machine of its own");
        }
        let before = match known.as_ref().map(|record| &record.runs) {
            None => None,
            Some(ChatRuns::Ours { place, machine }) if place.may_run_here() => {
                Some((*place, machine.clone()))
            }
            Some(ChatRuns::Ours { .. } | ChatRuns::Visits(_)) => {
                return stays("bring this chat back to this computer first");
            }
            Some(ChatRuns::HandedTo(_)) => return stays("this chat is handed off already"),
            Some(ChatRuns::Received(_)) => {
                return stays("this chat came from someone else, so it can only go back");
            }
        };
        if !self.moves.here.is_in_a_project(chat).await? {
            return stays("only a chat in a project can be handed off");
        }
        self.moves.here.may_leave(chat).await?;
        let invitation = random_id(self.parcels.entropy.as_ref(), "invitation_")
            .map_err(|_| AwayError::Record("no randomness".into()))?;
        let between = Between {
            invitation,
            giver: me.account,
            receiver: person.account,
            name: to,
        };
        self.parcels
            .keys
            .lock(between.place(ParcelWay::Out))
            .await?;
        let handed = HandedChat::restored(between, Giver::new(), None, before)
            .ok_or_else(|| AwayError::Stays("this chat is away".into()))?;
        let mut record = known.unwrap_or_else(|| ChatRecord::new(chat, at_home(), who));
        who.clone_into(&mut record.who);
        record.told = None;
        self.moves
            .here
            .leave(chat, &|| {
                let runs = ChatRuns::HandedTo(handed.clone());
                self.keep(&mut record.clone(), runs, "chat_handed_off", "asked")
            })
            .await?;
        self.wake();
        self.moves.ledger.read(chat)?.ok_or(AwayError::NoSession)
    }

    pub async fn wishes(&self, chat: &str, wish: Wish, who: &str) -> Result<(), AwayError> {
        let _asked = self.moves.called_off.ask(chat);
        let _held = self.moves.locks.of(chat).lock_owned().await;
        let mut record = self.moves.ledger.read(chat)?.ok_or(AwayError::NoSession)?;
        let ChatRuns::HandedTo(handed) = &record.runs else {
            return Err(AwayError::Stays("this chat isn't handed off".into()));
        };
        let mut handed = handed.clone();
        handed.giver = handed.giver.wishes(wish);
        who.clone_into(&mut record.who);
        let runs = ChatRuns::HandedTo(handed);
        self.keep(&mut record, runs, "chat_wanted_back", "asked")?;
        self.wake();
        Ok(())
    }

    pub async fn hand_back(&self, chat: &str, who: &str) -> Result<(), AwayError> {
        let _held = self.moves.locks.of(chat).lock_owned().await;
        let record = self.moves.ledger.read(chat)?.ok_or(AwayError::NoSession)?;
        let ChatRuns::Received(received) = &record.runs else {
            return Err(AwayError::Stays("this chat is yours".into()));
        };
        if received.seat == Seat::Returning {
            return Ok(());
        }
        self.leaves(&record, received, SeatEvent::HandsBack, None, who)
            .await?;
        self.wake();
        Ok(())
    }

    async fn leaves(
        &self,
        record: &ChatRecord,
        received: &ReceivedChat,
        event: SeatEvent,
        told: Option<String>,
        who: &str,
    ) -> Result<(), AwayError> {
        let seat = received.seat.after(event).map_err(|_| {
            AwayError::Stays("this chat isn't open here, so it can't be handed back".into())
        })?;
        let runs = ChatRuns::Received(ReceivedChat {
            seat,
            ..received.clone()
        });
        let (action, cause) = match event {
            SeatEvent::HandsBack => ("chat_handed_back", "asked"),
            _ => ("chat_shut", "it is with the other person again"),
        };
        let save = || {
            let mut record = record.clone();
            who.clone_into(&mut record.who);
            record.told.clone_from(&told);
            self.keep(&mut record, runs.clone(), action, cause)
        };
        if matches!(event, SeatEvent::HandsBack) {
            self.moves.here.leave(&record.chat, &save).await
        } else {
            save()
        }
    }

    pub async fn received(&self) -> Result<Received<Asks>, AwayError> {
        let me = self.me().await?;
        let mut asks = Vec::new();
        let Received { items, is_whole } = self.parcels.desk.received().await?;
        for invitation in items {
            let is_new = self.read(&chat_of(&invitation.invitation)?)?.is_none();
            let (Some(out), true) = (&invitation.out, is_new) else {
                continue;
            };
            if invitation.state != InvitationState::Waiting || invitation.to != me.account {
                continue;
            }
            let between = Between {
                invitation: invitation.invitation.clone(),
                giver: invitation.from.clone(),
                receiver: invitation.to.clone(),
                name: self.name_of(&invitation.from).await?,
            };
            let label = self.parcels.label(&between, ParcelWay::Out, out).await;
            let title = label.unwrap_or_else(|error| {
                let error = error.word();
                tracing::warn!(error, "what an invitation is about can't be read");
                String::new()
            });
            asks.push(Asks {
                between,
                title,
                bytes: out.bytes,
                since_ms: invitation.since_ms,
            });
        }
        Ok(Received {
            items: asks,
            is_whole,
        })
    }

    pub async fn accept(
        &self,
        invitation: &str,
        project: Option<&str>,
        who: &Asker<'_>,
    ) -> Result<ChatRecord, AwayError> {
        let chat = chat_of(invitation)?;
        {
            let _held = self.moves.locks.of(&chat).lock_owned().await;
            if let Some(record) = self.moves.ledger.read(&chat)? {
                if !self.may_hand(&chat, who).await? {
                    return Err(AwayError::Stays("this invitation is over".into()));
                }
                if !is_held(&record) {
                    return Ok(record);
                }
            } else {
                let me = self.me().await?;
                let stays = |why: &str| AwayError::Stays(why.into());
                let asked = self.parcels.desk.read(invitation).await?;
                let asked = asked
                    .filter(|asked| {
                        asked.state == InvitationState::Waiting && asked.to == me.account
                    })
                    .ok_or_else(|| stays("this invitation is over"))?;
                if self.moves.here.is_known(&chat).await? {
                    return Err(stays("this chat was here already"));
                }
                let name = self.name_of(&asked.from).await?;
                let runs = ChatRuns::Received(ReceivedChat {
                    between: Between {
                        invitation: invitation.to_owned(),
                        giver: asked.from,
                        receiver: asked.to,
                        name,
                    },
                    seat: Seat::Held,
                    project: project.map(str::to_owned),
                });
                let mut record = ChatRecord::new(&chat, runs.clone(), who.principal);
                self.keep(&mut record, runs, "chat_accepted", "asked")?;
            }
        }
        match self.go_on(&chat).await {
            Err(error) if !may_pass(&error) => {
                let _held = self.moves.locks.of(&chat).lock_owned().await;
                if let Some(record) = self.moves.ledger.read(&chat)?.filter(is_held) {
                    self.erase(record, &error.to_string()).await?;
                }
                return Err(error);
            }
            Err(error) => return Err(error),
            Ok(()) => {}
        }
        self.read(&chat)?
            .ok_or_else(|| AwayError::Stays("this invitation is over".into()))
    }

    pub async fn decline(&self, invitation: &str, who: &str) -> Result<(), AwayError> {
        let chat = chat_of(invitation)?;
        let _held = self.moves.locks.of(&chat).lock_owned().await;
        self.me().await?;
        if self.moves.ledger.read(&chat)?.is_some() {
            return Err(AwayError::Stays("this chat was accepted already".into()));
        }
        let over = || AwayError::Stays("this invitation is over".into());
        let asked = self.parcels.desk.read(invitation).await?;
        let may_decline = [InvitationState::Waiting, InvitationState::Declined];
        if !asked.is_some_and(|asked| may_decline.contains(&asked.state)) {
            return Err(over());
        }
        let step = |action: &'static str, after: &str| AwayEvent {
            at_ms: now_ms(),
            thread: chat.clone(),
            machine: HERE.into(),
            action: action.into(),
            before: "waiting".into(),
            after: after.into(),
            cause: "asked".into(),
            failure: None,
            initiator: who.to_owned(),
        };
        let ledger = &self.moves.ledger;
        ledger.note(&step("chat_decline_asked", "waiting"))?;
        let stands = self.parcels.desk.decline(invitation).await?.state;
        if stands != InvitationState::Declined {
            return Err(over());
        }
        self.changed();
        ledger.note(&step("chat_declined", ENDED))
    }

    pub async fn go_on(&self, chat: &str) -> Result<(), AwayError> {
        let _held = self.moves.locks.of(chat).lock_owned().await;
        for _ in 0..STEPS {
            match self.steps(chat).await {
                Ok(true) => {}
                Ok(false) => return Ok(()),
                Err(error) => {
                    self.troubled(chat, &error);
                    return Err(error);
                }
            }
        }
        Ok(())
    }

    async fn steps(&self, chat: &str) -> Result<bool, AwayError> {
        let Some(record) = self.moves.ledger.told(chat)? else {
            return Ok(false);
        };
        let is_deleted = self.moves.here.stands(chat).await? != ChatStands::Kept;
        match record.runs.clone() {
            ChatRuns::HandedTo(handed) => self.giver_steps(record, handed, is_deleted).await,
            ChatRuns::Received(received) => {
                let was_made = self.moves.here.is_known(chat).await?;
                if is_deleted && was_made {
                    self.erase(record, "the chat was deleted").await?;
                    return Ok(false);
                }
                self.receiver_steps(record, received).await
            }
            ChatRuns::Ours { .. } | ChatRuns::Visits(_) => Ok(false),
        }
    }

    async fn giver_steps(
        &self,
        mut record: ChatRecord,
        mut handed: HandedChat,
        is_deleted: bool,
    ) -> Result<bool, AwayError> {
        let me = self.me().await?;
        if me.account != handed.between.giver {
            return Err(another_account());
        }
        let desk = &self.parcels.desk;
        let between = handed.between.clone();
        let id = between.invitation.as_str();
        let asked = self.asked(id, &me).await?;
        let back = asked.as_ref().and_then(|asked| asked.back.as_ref());
        let key = back.map(|back| back.key.as_str());
        let mut theirs = handed.theirs(key);
        if is_deleted {
            handed.giver = handed.giver.wishes(Wish::TakeBack);
            if theirs == crate::domain::Theirs::Unread {
                theirs = crate::domain::Theirs::Unreadable;
            }
        }
        let now = stands(asked.as_ref());
        if now == Stands::Accepted && !handed.is_theirs {
            handed.is_theirs = true;
            let runs = ChatRuns::HandedTo(handed.clone());
            let cause = format!("{} accepted it", between.name);
            self.keep(&mut record, runs, "chat_taken", &cause)?;
        }
        match handed.giver.next(now, theirs) {
            GiverStep::Wait => {
                self.rests(record)?;
                return Ok(false);
            }
            GiverStep::Send => {
                let sends = self.sends(&record.chat, &between, ParcelWay::Out);
                tokio::select! {
                    sent = sends => sent?,
                    () = self.moves.called_off.asked(&record.chat) => return Ok(false),
                }
            }
            GiverStep::AskCancel => desk.cancel(id, &between.receiver).await?,
            GiverStep::AskTakeBack => desk.take_back(id).await?,
            GiverStep::SayTaken | GiverStep::GiveUpTheirs => {
                desk.say_taken(id, key.unwrap_or_default()).await?;
            }
            GiverStep::DropWish => {
                handed.giver = Giver::new();
                record.told = Some(format!("{} has it already", between.name));
                let (runs, cause) = (ChatRuns::HandedTo(handed), "it was accepted before");
                self.keep(&mut record, runs, "chat_not_cancelled", cause)?;
            }
            GiverStep::TakeIn => {
                let Some(back) = back else {
                    return Ok(false);
                };
                let took = self.takes_back_in(&record, &between, back).await;
                let is_saved = took.is_ok();
                let cause = match &took {
                    Ok(()) => "their work is saved here".to_owned(),
                    Err(error) if may_pass(error) => return took.map(|()| false),
                    Err(error) => {
                        record.told = Some(format!("{error}. Take it back to go on without it"));
                        error.to_string()
                    }
                };
                handed.came_back = Some(CameBack {
                    key: back.key.clone(),
                    is_saved,
                });
                let runs = ChatRuns::HandedTo(handed);
                self.keep(&mut record, runs, "chat_came_back", &cause)?;
            }
            GiverStep::Open => {
                record.told = ended_as(asked.as_ref(), &between.name);
                let before = handed.before().cloned();
                let runs = before.map_or_else(at_home, |(place, machine)| ChatRuns::Ours {
                    place,
                    machine,
                });
                let cause = asked.map_or_else(String::new, |asked| format!("{:?}", asked.state));
                self.keep(&mut record, runs, "chat_open_again", &cause)?;
                self.moves.handed.clear(&record.chat, None);
                self.moves.wakes.notify_one();
                return Ok(false);
            }
        }
        Ok(true)
    }

    fn rests(&self, mut record: ChatRecord) -> Result<(), AwayError> {
        let before = record.clone();
        record.waits_until_ms = 0;
        let is_unread = |record: &ChatRecord| {
            matches!(&record.runs, ChatRuns::HandedTo(handed)
                if handed.came_back.as_ref().is_some_and(|came| !came.is_saved))
        };
        if !is_unread(&record) {
            record.trouble = None;
        }
        record.failures = 0;
        if record == before {
            return Ok(());
        }
        self.moves.ledger.save(&record)?;
        self.changed();
        Ok(())
    }

    async fn sends(&self, chat: &str, between: &Between, way: ParcelWay) -> Result<(), AwayError> {
        let name = format!("{chat}-{}", between.invitation);
        let folder = self.moves.handed.folder(&name);
        self.moves.handed.clear(chat, None);
        self.moves.histories.pack(chat, &folder).await?;
        let card = self.moves.here.card(chat).await?;
        let sent = Sent {
            title: self.moves.here.title(chat).await?,
            agent: card.agent,
            model: card.model,
        };
        let gone = self.parcels.send(between, way, &sent, &folder).await;
        self.moves.handed.clear(chat, None);
        gone
    }

    async fn takes_back_in(
        &self,
        record: &ChatRecord,
        between: &Between,
        back: &nessa_cloud_contract::Parcel,
    ) -> Result<(), AwayError> {
        let chat = &record.chat;
        let folder = self.moves.handed.folder(&Handed::back(chat));
        self.parcels
            .fetch(between, ParcelWay::Back, back, &folder)
            .await?;
        self.moves.histories.unpack_as(chat, &folder).await?;
        self.moves.handed.clear(chat, None);
        let card = self.moves.here.card(chat).await?;
        self.moves.here.settle(chat, &card, None, &record.who).await
    }

    async fn receiver_steps(
        &self,
        mut record: ChatRecord,
        received: ReceivedChat,
    ) -> Result<bool, AwayError> {
        if received.seat.is_settled() {
            self.moves.here.halt(&record.chat, &record.who).await?;
            if record.trouble.take().is_some() {
                record.failures = 0;
                self.moves.ledger.save(&record)?;
                self.changed();
            }
            return Ok(false);
        }
        let me = self.me().await?;
        let between = received.between.clone();
        if me.account != between.receiver {
            return Err(another_account());
        }
        let desk = &self.parcels.desk;
        let id = between.invitation.as_str();
        let asked = self.asked(id, &me).await?;
        let taken = taken(asked.as_ref(), &me);
        match received.seat.next(stands(asked.as_ref()), taken) {
            SeatStep::Rest => {
                self.rests(record)?;
                return Ok(false);
            }
            SeatStep::TakeIn => {
                let out = asked.as_ref().and_then(|asked| asked.out.as_ref());
                let out = out.ok_or_else(|| AwayError::Parcel("it isn't there".into()))?;
                self.takes_in(&record, &received, out).await?;
                desk.accept(id).await?;
            }
            SeatStep::Open => {
                let seat = received.seat.after(SeatEvent::Opened);
                let seat = seat.map_err(|_| AwayError::Record("it can't open now".into()))?;
                if received.seat == Seat::Returning {
                    record.told = Some(format!(
                        "{}'s account was deleted, so this chat stays with you",
                        between.name
                    ));
                }
                let runs = ChatRuns::Received(ReceivedChat { seat, ..received });
                let cause = "the invitation says that it is this computer's";
                self.keep(&mut record, runs, "chat_received", cause)?;
                self.moves.handed.clear(&record.chat, None);
            }
            SeatStep::Erase => {
                self.erase(record, "the invitation was over before it was accepted")
                    .await?;
                return Ok(false);
            }
            SeatStep::SendBack => self.sends(&record.chat, &between, ParcelWay::Back).await?,
            SeatStep::Shut => {
                let is_taken_back =
                    asked.is_some_and(|asked| asked.state == InvitationState::TakenBack);
                let told = is_taken_back.then(|| format!("{} took it back", between.name));
                let who = record.who.clone();
                self.leaves(&record, &received, SeatEvent::IsShut, told, &who)
                    .await?;
            }
        }
        Ok(true)
    }

    async fn takes_in(
        &self,
        record: &ChatRecord,
        received: &ReceivedChat,
        out: &nessa_cloud_contract::Parcel,
    ) -> Result<(), AwayError> {
        let (chat, who) = (&record.chat, &record.who);
        let here = &self.moves.here;
        let folder = self.moves.handed.folder(&Handed::back(chat));
        let fetched = self
            .parcels
            .fetch(&received.between, ParcelWay::Out, out, &folder);
        let sent = fetched.await?;
        let agents = here.agents().await?;
        if agents.is_some_and(|agents| !agents.contains(&sent.agent)) {
            return Err(AwayError::Stays(format!(
                "This chat uses {}. Set it up on this computer, then accept",
                sent.agent
            )));
        }
        self.moves.histories.unpack_as(chat, &folder).await?;
        let card = ChatCard {
            agent: sent.agent,
            model: sent.model,
            approval_mode: ApprovalMode::Ask,
        };
        here.settle(chat, &card, received.project.as_deref(), who)
            .await?;
        if let Some(title) = sent.title {
            here.entitle(chat, &title).await?;
        }
        Ok(())
    }

    async fn erase(&self, record: ChatRecord, cause: &str) -> Result<(), AwayError> {
        let chat = record.chat.as_str();
        let here = &self.moves.here;
        if here.is_known(chat).await? && here.stands(chat).await? == ChatStands::Kept {
            here.delete(chat, &record.who).await?;
        }
        self.moves.histories.erase(chat).await?;
        self.moves.handed.clear(chat, None);
        let event = AwayEvent {
            at_ms: now_ms(),
            thread: chat.to_owned(),
            machine: HERE.into(),
            action: "chat_received_erased".into(),
            before: format!("{:?}", record.runs),
            after: ENDED.into(),
            cause: cause.to_owned(),
            failure: None,
            initiator: record.who.clone(),
        };
        self.moves.ledger.end(record, event)?;
        self.changed();
        Ok(())
    }

    fn records(&self) -> Vec<ChatRecord> {
        let is_news = self.is_news.swap(false, Ordering::SeqCst);
        let is_due = |record: &ChatRecord| {
            is_news || now_ms() >= record.waits_until_ms || self.moves.called_off.has(&record.chat)
        };
        match self.list() {
            Ok((records, _)) => records.into_iter().filter(is_due).collect(),
            Err(error) => {
                let error = error.word();
                tracing::warn!(error, "what was handed over can't be read");
                Vec::new()
            }
        }
    }

    async fn looks_at(&self, record: &ChatRecord) {
        if let Err(error) = self.go_on(&record.chat).await {
            let (error, chat) = (error.word(), record.chat.as_str());
            tracing::warn!(error, chat, "a handover goes on later");
        }
    }

    pub async fn look(&self) {
        for record in self.records() {
            self.looks_at(&record).await;
        }
    }

    pub async fn keep_looking(self: Arc<Self>) {
        let every = self.look_every;
        let this = &*self;
        let look_at = |record: ChatRecord| async move {
            this.looks_at(&record).await;
            record.chat
        };
        keep_looking(|| this.records(), look_at, &this.wakes, every).await;
    }
}
