use super::{
    ledger::Ledger, wire, Asker, ChatCopies, ChatRecords, ChatStands, ChatsHere, Handed, Histories,
};
use crate::{
    application::{
        aways::now_ms, keeper::waits, locks::Locks, Ask, AwayAudit, Aways, CallsAs, FarMachine,
        MoveFailure, Place,
    },
    domain::{AwayError, AwayEvent, BoxProject, ChatCard, ChatRecord, ChatRuns, ENDED},
};
use futures_util::{stream::FuturesUnordered, StreamExt};
use nessa_away_core::{ChatEvent, ChatPlace, ChatStep, OnTheBox, Stands, Work};
use nessa_contract_machines::shapes;
use nessa_timer::{again::contained, clock};
use serde::{de::DeserializeOwned, Serialize};
use serde_json::{json, Value};
use std::{
    collections::HashSet,
    future::Future,
    sync::{Arc, Mutex, PoisonError},
    time::Duration,
};
use tokio::sync::{Notify, Semaphore};

const STEPS: usize = 32;
const AT_ONCE: usize = 8;
const LOST: &str = "The machine this chat ran on is gone, and with it what was said and made there. The chat goes on as it was when it left.";

#[derive(Clone, Copy, Debug)]
pub struct MoveSettings {
    pub look_every: Duration,
    pub first_wait: Duration,
}

pub struct ChatMoves {
    pub(super) aways: Arc<Aways>,
    pub(super) here: Arc<dyn ChatsHere>,
    pub(super) histories: Arc<dyn Histories>,
    pub(super) handed: Handed,
    pub(super) ledger: Ledger,
    pub(super) settings: MoveSettings,
    pub(super) locks: Locks,
    pub(super) called_off: CalledOff,
    pub(super) wakes: Notify,
}

#[derive(Default)]
pub(super) struct CalledOff {
    chats: Mutex<Vec<String>>,
    changed: Notify,
}

pub(super) struct Asked<'a> {
    of: &'a CalledOff,
    chat: &'a str,
}

impl CalledOff {
    fn list(&self) -> std::sync::MutexGuard<'_, Vec<String>> {
        self.chats.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub(super) fn ask<'a>(&'a self, chat: &'a str) -> Asked<'a> {
        self.list().push(chat.to_owned());
        self.changed.notify_waiters();
        Asked { of: self, chat }
    }

    fn for_good(&self, chat: &str) {
        self.list().push(chat.to_owned());
        self.changed.notify_waiters();
    }

    fn is_over(&self, chat: &str) {
        self.list().retain(|asked| asked != chat);
    }

    pub(super) fn has(&self, chat: &str) -> bool {
        self.list().iter().any(|asked| asked == chat)
    }

    pub(super) async fn asked(&self, chat: &str) {
        loop {
            let changed = self.changed.notified();
            if self.has(chat) {
                return;
            }
            changed.await;
        }
    }
}

impl Drop for Asked<'_> {
    fn drop(&mut self) {
        let mut chats = self.of.list();
        if let Some(at) = chats.iter().position(|chat| chat == self.chat) {
            chats.swap_remove(at);
        }
    }
}

pub(super) async fn keep_looking<Look: Future<Output = ()>>(
    records: impl Fn() -> Vec<ChatRecord>,
    look_at: impl Fn(ChatRecord) -> Look,
    wakes: &Notify,
    every: Duration,
) {
    let slots = Semaphore::new(AT_ONCE);
    let mut busy = HashSet::new();
    let mut running = FuturesUnordered::new();
    let mut looks = true;
    let mut is_woken = false;
    let mut again = HashSet::new();
    loop {
        for record in looks.then(&records).into_iter().flatten() {
            if busy.insert(record.chat.clone()) {
                let (chat, look) = (record.chat.clone(), look_at(record));
                running.push(async {
                    let _slot = slots.acquire().await;
                    if let Err(crash) = contained(look).await {
                        tracing::error!(%crash, chat, "a look at a chat crashed");
                    }
                    chat
                });
            } else if is_woken {
                again.insert(record.chat);
            }
        }
        tokio::select! {
            Some(chat) = running.next() => {
                busy.remove(&chat);
                (looks, is_woken) = (again.remove(&chat), false);
            }
            () = wakes.notified() => (looks, is_woken) = (true, true),
            () = clock::sleep(every) => (looks, is_woken) = (true, false),
        }
    }
}

const OPENED: &str = "the box runs the chat now";
const DELETED: &str = "the chat was deleted, and its copy on the box is gone";

struct Journey {
    record: ChatRecord,
    place: ChatPlace,
    machine: String,
}

impl Journey {
    fn of(record: ChatRecord) -> Result<Self, AwayError> {
        let stays = |why: &str| Err(AwayError::Stays(why.into()));
        let (place, machine) = match &record.runs {
            ChatRuns::Ours { place, machine } => (place, machine),
            ChatRuns::Visits(_) => {
                return stays("this chat began on another computer, so it is moved from there");
            }
            ChatRuns::HandedTo(_) => return stays("this chat is handed off to someone"),
            ChatRuns::Received(_) => {
                return stays("this chat came from someone else, so it stays on this computer");
            }
        };
        Ok(Self {
            place: *place,
            machine: machine.clone(),
            record,
        })
    }
}

fn answer<T: DeserializeOwned>(value: Value) -> Result<T, AwayError> {
    serde_json::from_value(value).map_err(|error| AwayError::Unreadable(error.to_string()))
}

async fn call<T: DeserializeOwned>(
    far: &dyn FarMachine,
    method: &str,
    params: impl Serialize,
) -> Result<T, AwayError> {
    let params =
        serde_json::to_value(params).map_err(|error| AwayError::Record(error.to_string()))?;
    answer(
        far.call(CallsAs::Window, method, params)
            .await
            .map_err(wire::refused)?,
    )
}

fn request() -> String {
    uuid::Uuid::new_v4().to_string()
}

fn not_carried(failure: MoveFailure) -> AwayError {
    match failure {
        MoveFailure::AskAgain(why) => AwayError::Lost(why),
        MoveFailure::Stuck(why) | MoveFailure::Occupied(why) | MoveFailure::GiveUp(why) => {
            AwayError::Files(why)
        }
    }
}

fn may_pass(error: &AwayError) -> bool {
    matches!(
        error,
        AwayError::Lost(_)
            | AwayError::Machine(_)
            | AwayError::Record(_)
            | AwayError::Unrecorded(_)
    )
}

fn never_fits(error: &AwayError) -> bool {
    matches!(
        error,
        AwayError::History(_) | AwayError::Files(_) | AwayError::Refused(_)
    )
}

fn said(card: &ChatCard) -> String {
    let ChatCard {
        agent,
        model,
        approval_mode,
    } = card;
    format!("{agent}, {model}, {approval_mode:?}")
}

impl ChatMoves {
    pub fn new(
        aways: Arc<Aways>,
        here: Arc<dyn ChatsHere>,
        histories: Arc<dyn Histories>,
        handed: Handed,
        records: Arc<dyn ChatRecords>,
        audit: Arc<dyn AwayAudit>,
        settings: MoveSettings,
    ) -> Self {
        Self {
            aways,
            here,
            histories,
            handed,
            ledger: Ledger::new(records, audit),
            settings,
            locks: Locks::default(),
            called_off: CalledOff::default(),
            wakes: Notify::new(),
        }
    }

    pub fn read(&self, chat: &str) -> Result<Option<ChatRecord>, AwayError> {
        self.ledger.read(chat)
    }

    pub fn list(&self) -> Result<(Vec<ChatRecord>, Vec<String>), AwayError> {
        self.ledger.list()
    }

    pub async fn may_move(&self, chat: &str, who: &Asker<'_>) -> Result<bool, AwayError> {
        self.here.may_move(chat, who).await
    }

    pub fn was_deleted(&self, chat: &str) {
        let moves = |kept: ChatRecord| matches!(kept.runs, ChatRuns::Ours { .. });
        if self
            .ledger
            .read(chat)
            .is_ok_and(|kept| kept.is_some_and(moves))
        {
            self.called_off.for_good(chat);
        }
        self.wakes.notify_one();
    }

    fn journey(&self, chat: &str) -> Result<Journey, AwayError> {
        Journey::of(self.ledger.read(chat)?.ok_or(AwayError::NotPlaced)?)
    }

    async fn copy_there(
        &self,
        far: &dyn FarMachine,
        chat: &str,
    ) -> Result<shapes::SessionCopy, AwayError> {
        call(far, "sessionCopies.get", json!({ "sessionId": chat })).await
    }

    async fn is_ready(&self, chat: &str, machine: &str, who: &str) -> Result<(), AwayError> {
        let agent = self.here.card(chat).await?.agent;
        let gone = || AwayError::MachineGone;
        let there = self.seen(chat, machine, who).await;
        let (there, _far) = there
            .and_then(|seen| seen.ok_or_else(gone))
            .map_err(|error| match error {
                AwayError::Refused(_) => {
                    AwayError::Machine("its Nessa can't take a chat yet. Update Nessa there".into())
                }
                error => error,
            })?;
        let agents = there.agents.ok_or_else(|| {
            AwayError::Machine("it can't tell which agents are set up there. Try again".into())
        })?;
        if agents.contains(&agent) {
            return Ok(());
        }
        Err(AwayError::NoSignIn(format!(
            "{agent} isn't set up on that machine. Set it up there, then move the chat"
        )))
    }

    pub async fn leave(
        &self,
        chat: &str,
        machine: &str,
        who: &str,
    ) -> Result<ChatRecord, AwayError> {
        let _held = self.locks.of(chat).lock_owned().await;
        let known = self.ledger.read(chat)?;
        if known.is_none() && self.aways.placed(chat)?.is_some() {
            return Err(AwayError::Stays(
                "this thread already works on a machine of its own".into(),
            ));
        }
        let record = known.unwrap_or_else(|| {
            let runs = ChatRuns::Ours {
                place: ChatPlace::at_home(),
                machine: machine.to_owned(),
            };
            ChatRecord::new(chat, runs, who)
        });
        let mut journey = Journey::of(record)?;
        if !journey.place.may_run_here() {
            return Err(AwayError::Stays(
                "this chat already runs on another machine".into(),
            ));
        }
        self.here.may_leave(chat).await?;
        self.is_ready(chat, machine, who).await?;
        let ask = Ask {
            thread: chat.to_owned(),
            place: Place::Machine(machine.to_owned()),
            folder: self.here.folder(chat).await?,
            agent: self.here.card(chat).await?.agent,
            who: who.to_owned(),
        };
        journey.record.who = who.to_owned();
        if !journey.record.has_left_before() {
            self.aways.withdraw(chat).await?;
            self.ledger.save(&journey.record)?;
        }
        let left = self.sets_out(&mut journey, ask).await;
        if left.is_err() {
            self.never_left(chat).await;
        }
        self.wakes.notify_one();
        left
    }

    async fn sets_out(&self, journey: &mut Journey, ask: Ask) -> Result<ChatRecord, AwayError> {
        let chat = ask.thread.clone();
        if let Place::Machine(machine) = &ask.place {
            journey.machine.clone_from(machine);
        }
        self.aways.place_chat(ask).await?;
        journey.record.told = None;
        let boxes = &mut journey.record.boxes;
        boxes.entry(journey.machine.clone()).or_default();
        let journey = &*journey;
        let leaves = self.after(journey, ChatEvent::Leaves)?;
        self.here
            .leave(&chat, &|| {
                self.saved(journey, &mut leaves.clone(), "chat_leaves", "asked", None)
            })
            .await?;
        Ok(leaves)
    }

    async fn never_left(&self, chat: &str) {
        let undone = async {
            let kept = self.ledger.read(chat)?;
            if !kept.is_some_and(|kept| kept.has_only_a_place()) {
                return Ok(());
            }
            self.aways.withdraw(chat).await?;
            self.ledger.remove(chat)
        };
        if let Err(error) = undone.await {
            tracing::warn!(%error, chat, "the folder of a chat that did not leave is cleared next time");
        }
    }

    pub async fn come_home(&self, chat: &str, who: &str) -> Result<ChatRecord, AwayError> {
        let _asked = self.called_off.ask(chat);
        let _held = self.locks.of(chat).lock_owned().await;
        let mut journey = self.journey(chat)?;
        journey.record.told = None;
        match journey.place.work() {
            Work::Home | Work::Returning => {}
            Work::Going => {
                journey.record.who = who.to_owned();
                self.stays(&mut journey, "called off", None).await?;
            }
            Work::There => {
                journey.record.who = who.to_owned();
                let back = ChatEvent::TurnsBack;
                self.happens(&mut journey, back, "chat_turns_back", "asked")?;
                self.wakes.notify_one();
            }
        }
        Ok(journey.record)
    }

    async fn stays(
        &self,
        journey: &mut Journey,
        cause: &str,
        told: Option<String>,
    ) -> Result<(), AwayError> {
        self.aways.files_never_left(&journey.record.chat).await?;
        journey.record.told = told;
        self.happens(journey, ChatEvent::StaysHere, "chat_stays_here", cause)
    }

    fn after(&self, journey: &Journey, event: ChatEvent) -> Result<ChatRecord, AwayError> {
        let place = journey.place.after(event).map_err(|_| {
            AwayError::Refused(format!("{event:?} can't follow {:?}", journey.place))
        })?;
        let mut record = journey.record.clone();
        record.runs = ChatRuns::Ours {
            place,
            machine: journey.machine.clone(),
        };
        record.opened = false;
        record.trouble = None;
        record.failures = 0;
        record.waits_until_ms = 0;
        Ok(record)
    }

    fn saved(
        &self,
        before: &Journey,
        after: &mut ChatRecord,
        action: &'static str,
        cause: &str,
        failure: Option<&'static str>,
    ) -> Result<(), AwayError> {
        let event = AwayEvent {
            at_ms: now_ms(),
            thread: after.chat.clone(),
            machine: before.machine.clone(),
            action: action.into(),
            before: format!("{:?}", before.place),
            after: format!("{:?}", after.runs),
            cause: cause.to_owned(),
            failure: failure.map(Into::into),
            initiator: after.who.clone(),
        };
        self.ledger.keep(after, event)
    }

    fn happens(
        &self,
        journey: &mut Journey,
        event: ChatEvent,
        action: &'static str,
        cause: &str,
    ) -> Result<(), AwayError> {
        let mut record = self.after(journey, event)?;
        let noted = match self.saved(journey, &mut record, action, cause, None) {
            Err(error) if !matches!(error, AwayError::Unrecorded(_)) => return Err(error),
            noted => noted,
        };
        *journey = Journey::of(record)?;
        if matches!(journey.place.work(), Work::Home | Work::There) {
            self.handed.clear(&journey.record.chat, None);
        }
        noted
    }

    fn troubled(&self, journey: &mut Journey, step: ChatStep, error: &AwayError) {
        let mut record = journey.record.clone();
        let cause = format!("{step:?}: {error}");
        self.puts_off(journey, &mut record, "chat_step_failed", &cause, error);
        journey.record = record;
    }

    fn puts_off(
        &self,
        journey: &Journey,
        record: &mut ChatRecord,
        action: &'static str,
        cause: &str,
        error: &AwayError,
    ) {
        let trouble = Some(error.to_string());
        let is_new = record.trouble != trouble;
        record.trouble = trouble;
        record.failures = record.failures.saturating_add(1);
        record.waits_until_ms =
            waits(record.failures, self.settings.first_wait).map_or(0, |wait| now_ms() + wait);
        let kept = if is_new {
            self.saved(journey, record, action, cause, Some(error.word()))
        } else {
            self.ledger.save(record)
        };
        if let Err(kept) = kept {
            tracing::warn!(%kept, %error, chat = record.chat, "a failed step of a chat's move was not recorded");
        }
    }

    async fn far(
        &self,
        machine: &str,
        who: &str,
    ) -> Result<Option<Arc<dyn FarMachine>>, AwayError> {
        let machines = &self.aways.machines;
        if matches!(machines.stands(machine).await?, None | Some(Stands::Gone)) {
            return Ok(None);
        }
        match machines.reach(machine, who).await {
            Err(AwayError::MachineGone) => Ok(None),
            far => far.map(Some),
        }
    }

    async fn seen(
        &self,
        chat: &str,
        machine: &str,
        who: &str,
    ) -> Result<Option<(shapes::SessionCopy, Arc<dyn FarMachine>)>, AwayError> {
        let Some(far) = self.far(machine, who).await? else {
            return Ok(None);
        };
        match self.copy_there(far.as_ref(), chat).await {
            Err(AwayError::Lost(_)) => {}
            copy => return Ok(Some((copy?, far))),
        }
        let Some(far) = self.far(machine, who).await? else {
            return Ok(None);
        };
        let copy = self.copy_there(far.as_ref(), chat).await?;
        Ok(Some((copy, far)))
    }

    async fn there(
        &self,
        journey: &Journey,
    ) -> Result<(OnTheBox, Option<Arc<dyn FarMachine>>), AwayError> {
        let record = &journey.record;
        let seen = self.seen(&record.chat, &journey.machine, &record.who);
        let Some((copy, far)) = seen.await? else {
            return Ok((OnTheBox::BoxIsGone, None));
        };
        let copy = match wire::heard(&copy)? {
            None => OnTheBox::NoCopy,
            Some(copy) => OnTheBox::Copy(copy),
        };
        Ok((copy, Some(far)))
    }

    async fn forget_there(&self, record: &ChatRecord, machine: &str) -> Result<(), AwayError> {
        let Some(far) = self.far(machine, &record.who).await? else {
            return Ok(());
        };
        let order = shapes::SessionCopiesDeleteParams {
            request_id: request(),
            session_id: record.chat.clone(),
        };
        call::<Value>(far.as_ref(), "sessionCopies.delete", order)
            .await
            .map(drop)
    }

    pub async fn forget(&self, chat: &str) -> Result<(), AwayError> {
        let _held = self.locks.of(chat).lock_owned().await;
        self.called_off.is_over(chat);
        let Some(mut record) = self.ledger.read(chat)? else {
            return Ok(());
        };
        let journey = Journey::of(record.clone())?;
        let machines: Vec<_> = record.boxes.keys().cloned().collect();
        let mut failed = None;
        for machine in machines {
            match self.forget_there(&record, &machine).await {
                Ok(()) => {
                    record.boxes.remove(&machine);
                }
                Err(error) => failed = Some((machine, error)),
            }
        }
        if let Some((machine, error)) = failed {
            let cause = format!("{machine}: {error}");
            self.puts_off(&journey, &mut record, "chat_forget_failed", &cause, &error);
            return Err(error);
        }
        self.ledger.save(&record)?;
        if self.here.stands(chat).await? != ChatStands::Erased {
            return Ok(());
        }
        self.histories.erase(chat).await?;
        self.handed.clear(chat, None);
        let event = AwayEvent {
            at_ms: now_ms(),
            thread: chat.to_owned(),
            machine: journey.machine.clone(),
            action: "chat_forgotten".into(),
            before: format!("{:?}", journey.place),
            after: ENDED.into(),
            cause: DELETED.into(),
            failure: None,
            initiator: record.who.clone(),
        };
        self.ledger.end(record, event)
    }

    pub async fn go_on(&self, chat: &str) -> Result<ChatRecord, AwayError> {
        let _held = self.locks.of(chat).lock_owned().await;
        let mut journey = self.journey(chat)?;
        let mut _in_use = None;
        for _ in 0..STEPS {
            if journey.place.may_run_here() {
                break;
            }
            let (there, far) = match self.there(&journey).await {
                Ok(seen) => seen,
                Err(error) => {
                    self.troubled(&mut journey, ChatStep::Rest, &error);
                    return Err(error);
                }
            };
            let step = journey.place.next(there);
            if step == ChatStep::Rest {
                self.opened(&mut journey)?;
                break;
            }
            let is_going = journey.place.work() == Work::Going;
            let performed = tokio::select! {
                performed = self.perform(&mut journey, step, far.as_deref()) => performed,
                () = self.called_off.asked(chat), if is_going => break,
            };
            let Err(error) = performed else {
                _in_use = far;
                continue;
            };
            if journey.place.work() == Work::Going && !may_pass(&error) {
                let told = Some(format!("The chat stays here: {error}"));
                match self.stays(&mut journey, &error.to_string(), told).await {
                    Ok(()) => return Err(error),
                    Err(stuck) => self.troubled(&mut journey, step, &stuck),
                }
            } else {
                self.troubled(&mut journey, step, &error);
            }
            return Err(error);
        }
        Ok(journey.record)
    }

    fn opened(&self, journey: &mut Journey) -> Result<(), AwayError> {
        if journey.place.work() != Work::There || journey.record.opened {
            return Ok(());
        }
        let mut record = journey.record.clone();
        record.opened = true;
        record.trouble = None;
        record.failures = 0;
        record.waits_until_ms = 0;
        self.saved(journey, &mut record, "chat_runs_there", OPENED, None)?;
        journey.record = record;
        Ok(())
    }

    async fn goes_on(&self, record: &ChatRecord) -> Result<bool, AwayError> {
        let ChatRuns::Ours { place, machine } = &record.runs else {
            return Ok(false);
        };
        Ok(match place.work() {
            Work::Home => false,
            Work::Going | Work::Returning => true,
            Work::There if !record.opened => true,
            Work::There => matches!(
                self.aways.machines.stands(machine).await?,
                None | Some(Stands::Gone)
            ),
        })
    }

    async fn perform(
        &self,
        journey: &mut Journey,
        step: ChatStep,
        far: Option<&dyn FarMachine>,
    ) -> Result<(), AwayError> {
        let chat = journey.record.chat.clone();
        let far = || far.ok_or(AwayError::MachineGone);
        let trip = journey.place.trips();
        match step {
            ChatStep::Rest => Ok(()),
            ChatStep::SendCopy => self.send(journey, far()?).await,
            ChatStep::SaveThere => {
                let cause = "its files and its history are there";
                self.happens(journey, ChatEvent::Arrived, "chat_arrived", cause)
            }
            ChatStep::OpenThere => {
                let order = shapes::SessionCopiesOpenParams {
                    request_id: request(),
                    session_id: chat,
                    trip: trip.into(),
                };
                let opened = call::<Value>(far()?, "sessionCopies.open", order).await;
                opened.map(drop)
            }
            ChatStep::HoldThere => {
                let order = shapes::SessionCopiesCloseParams {
                    request_id: request(),
                    session_id: chat,
                    trip: trip.into(),
                };
                match call::<Value>(far()?, "sessionCopies.close", order).await {
                    Err(AwayError::AtWork) => {
                        journey.record.told = Some(AwayError::AtWork.to_string());
                        let cause = "it is at work there";
                        self.happens(journey, ChatEvent::StaysThere, "chat_stays_there", cause)
                    }
                    closed => closed.map(drop),
                }
            }
            ChatStep::SaveHere => match self.bring(journey, far()?).await {
                Err(error) if never_fits(&error) => {
                    self.aways.files_stay_there(&chat).await?;
                    journey.record.told = Some(format!("The chat stays there: {error}"));
                    let event = ChatEvent::StaysThere;
                    self.happens(journey, event, "chat_stays_there", &error.to_string())
                }
                brought => brought,
            },
            ChatStep::GiveUp => {
                let was = journey.place.work();
                match self.aways.files_home(&chat).await {
                    Ok(true) => {}
                    Ok(false) | Err(AwayError::Files(_)) => {
                        self.aways.files_never_left(&chat).await?;
                    }
                    Err(error) => return Err(error),
                }
                let mut told = self.aways.take_notices(&chat)?;
                if was != Work::Going {
                    told.insert(0, LOST.into());
                }
                journey.record.told = (!told.is_empty()).then(|| told.join("\n"));
                let cause = "its copy there is gone";
                self.happens(journey, ChatEvent::GaveUp, "chat_given_up", cause)
            }
        }
    }

    async fn project_there(
        &self,
        journey: &mut Journey,
        far: &dyn FarMachine,
        card: &shapes::SessionCard,
    ) -> Result<String, AwayError> {
        let trip = journey.place.trips();
        let record = &mut journey.record;
        let there = self.aways.files_there(&record.chat, &record.who).await?;
        let known = record.boxes.entry(journey.machine.clone()).or_default();
        if let Some(known) = known.as_ref().filter(|known| known.key == there.key) {
            return Ok(known.id.clone());
        }
        let root = self.here.root(&record.chat).await?;
        let made: Value = far
            .call(
                CallsAs::Window,
                "projects.create",
                json!({
                    "requestId": format!("{}-{trip}", there.key),
                    "name": there.branch,
                    "folder": there.folder,
                    "agent": card.agent,
                    "model": card.model,
                    "approvalMode": card.approval_mode,
                    "twinOf": {
                        "gateway": root.gateway,
                        "project": root.project,
                        "session": record.chat,
                    },
                }),
            )
            .await?;
        let id = made["project"]["projectId"]
            .as_str()
            .ok_or_else(|| AwayError::Unreadable("its project has no id".into()))?;
        *known = Some(BoxProject {
            key: there.key,
            id: id.to_owned(),
        });
        self.ledger.save(record)?;
        Ok(id.to_owned())
    }

    async fn send(&self, journey: &mut Journey, far: &dyn FarMachine) -> Result<(), AwayError> {
        let card = shapes::SessionCard::from(self.here.card(&journey.record.chat).await?);
        let project_id = self.project_there(journey, far, &card).await?;
        let chat = &journey.record.chat;
        let trip = journey.place.trips();
        let name = Handed::name(chat, trip);
        let folder = self.handed.folder(&name);
        self.handed.clear(chat, Some(&name));
        self.histories.pack(chat, &folder).await?;
        let to = far.folder(&Handed::there(&name)).await?;
        let key = Handed::key(&name);
        let carried = self.aways.files.carry_out(&key, &folder, to.as_ref());
        carried.await.map_err(not_carried)?;
        let added = call::<Value>(
            far,
            "sessionCopies.add",
            shapes::SessionCopiesAddParams {
                request_id: request(),
                session_id: chat.clone(),
                trip: trip.into(),
                project_id,
                card,
            },
        )
        .await;
        if matches!(added, Err(AwayError::Refused(_))) {
            let boxes = &mut journey.record.boxes;
            boxes.insert(journey.machine.clone(), None);
        }
        added.map(drop)
    }

    async fn bring(&self, journey: &mut Journey, far: &dyn FarMachine) -> Result<(), AwayError> {
        let chat = journey.record.chat.clone();
        let trip = journey.place.trips();
        let packed: shapes::SessionCopiesPackResult = call(
            far,
            "sessionCopies.pack",
            shapes::SessionCopiesPackParams {
                request_id: request(),
                session_id: chat.clone(),
                trip: trip.into(),
            },
        )
        .await?;
        let name = Handed::name(&chat, trip);
        let folder = self.handed.folder(&name);
        self.handed.clear(&chat, Some(&name));
        std::fs::create_dir_all(&folder).map_err(|error| AwayError::Record(error.to_string()))?;
        let from = far.folder(&Handed::there(&name)).await?;
        let files = &self.aways.files;
        let key = Handed::key(&name);
        let carried = files.carry_home(&key, &key, from.as_ref(), &folder);
        carried.await.map_err(not_carried)?;
        self.histories.unpack(&chat, &folder).await?;
        let had = said(&self.here.card(&chat).await?);
        let brought = ChatCard::from(packed.card);
        self.here
            .settle(&chat, &brought, None, &journey.record.who)
            .await?;
        if !self.aways.files_home(&chat).await? {
            let told = self.aways.take_notices(&chat)?.join("\n");
            journey.record.told = Some(format!(
                "The chat stays there, since its files couldn't come back. {told}"
            ));
            let cause = "its files couldn't come back";
            return self.happens(journey, ChatEvent::StaysThere, "chat_stays_there", cause);
        }
        let told = self.aways.take_notices(&chat)?;
        journey.record.told = (!told.is_empty()).then(|| told.join("\n"));
        let cause = format!(
            "its files and its history are here, and it goes on with {}, where it had {had}",
            said(&brought)
        );
        self.happens(journey, ChatEvent::CameHome, "chat_came_home", &cause)
    }

    pub async fn keep_looking(self: Arc<Self>, copies: Arc<ChatCopies>) {
        tokio::join!(
            self.keep_moving(),
            copies.keep_looking(self.settings.look_every)
        );
    }

    async fn keep_moving(&self) {
        let look_at = |record: ChatRecord| async move { self.looks_at(&record).await };
        let every = self.settings.look_every;
        keep_looking(|| self.records(), look_at, &self.wakes, every).await;
    }

    fn records(&self) -> Vec<ChatRecord> {
        let (records, unreadable) = match self.ledger.list() {
            Ok(list) => list,
            Err(error) => {
                tracing::warn!(%error, "the chats on other machines can't be read");
                return Vec::new();
            }
        };
        for file in unreadable {
            tracing::error!(file, "where a chat runs can't be read, so it runs nowhere");
        }
        records
    }

    async fn looks_at(&self, record: &ChatRecord) {
        if let Err(error) = self.look_at(record).await {
            tracing::warn!(%error, chat = record.chat, "a chat's move goes on later");
        }
    }

    pub async fn look(&self) {
        futures_util::stream::iter(self.records())
            .for_each_concurrent(
                AT_ONCE,
                |record| async move { self.looks_at(&record).await },
            )
            .await;
    }

    async fn tells(&self, chat: &str) -> Result<(), AwayError> {
        let _held = self.locks.of(chat).lock_owned().await;
        self.ledger.told(chat).map(drop)
    }

    async fn look_at(&self, record: &ChatRecord) -> Result<(), AwayError> {
        let waits = now_ms() < record.waits_until_ms;
        let is_first = self.called_off.has(&record.chat);
        if !matches!(record.runs, ChatRuns::Ours { .. }) || (waits && !is_first) {
            return Ok(());
        }
        if !record.untold.is_empty() {
            if let Err(error) = self.tells(&record.chat).await {
                tracing::warn!(%error, chat = record.chat, "a step of a chat's move is noted later");
            }
        }
        if self.here.stands(&record.chat).await? != ChatStands::Kept {
            return self.forget(&record.chat).await;
        }
        if waits {
            return Ok(());
        }
        if self.goes_on(record).await? {
            self.go_on(&record.chat).await?;
        }
        Ok(())
    }
}
