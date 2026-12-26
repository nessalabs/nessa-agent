use super::{wire, Asker, ChatRecords, ChatsHere, Handed, Histories};
use crate::{
    application::{
        aways::{now_ms, NESSA},
        keeper::waits,
        locks::Locks,
        Ask, AwayAudit, AwayEvent, Aways, FarMachine, MoveFailure, Place,
    },
    domain::{AwayError, ChatRecord, ChatRuns},
};
use nessa_away_core::{ChatEvent, ChatPlace, ChatStep, OnTheBox, Stands, Work};
use nessa_contract_machines::shapes;
use nessa_contract_sessions::shapes::SessionsDeleteParams;
use nessa_timer::clock;
use serde::{de::DeserializeOwned, Serialize};
use serde_json::{json, Value};
use std::{
    sync::{Arc, Mutex, PoisonError},
    time::Duration,
};
use tokio::sync::Notify;

const STEPS: usize = 32;
const LOST: &str = "The machine this chat ran on is gone, and with it what was said and made there. The chat goes on as it was when it left.";

#[derive(Clone, Copy, Debug)]
pub struct MoveSettings {
    pub look_every: Duration,
    pub first_wait: Duration,
}

pub struct ChatMoves {
    aways: Arc<Aways>,
    here: Arc<dyn ChatsHere>,
    histories: Arc<dyn Histories>,
    handed: Handed,
    records: Arc<dyn ChatRecords>,
    audit: Arc<dyn AwayAudit>,
    settings: MoveSettings,
    locks: Locks,
    called_off: CalledOff,
    wakes: Notify,
}

#[derive(Default)]
struct CalledOff {
    chats: Mutex<Vec<String>>,
    changed: Notify,
}

struct Asked<'a> {
    of: &'a CalledOff,
    chat: &'a str,
}

impl CalledOff {
    fn list(&self) -> std::sync::MutexGuard<'_, Vec<String>> {
        self.chats.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn ask<'a>(&'a self, chat: &'a str) -> Asked<'a> {
        self.list().push(chat.to_owned());
        self.changed.notify_waiters();
        Asked { of: self, chat }
    }

    async fn asked(&self, chat: &str) {
        loop {
            let changed = self.changed.notified();
            if self.list().iter().any(|asked| asked == chat) {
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

const OPENED: &str = "the box runs the chat now";
const DELETED: &str = "the chat was deleted, and its copy on the box is gone";

struct Journey {
    record: ChatRecord,
    place: ChatPlace,
    machine: String,
    who: String,
}

impl Journey {
    fn of(record: ChatRecord, who: &str) -> Result<Self, AwayError> {
        let ChatRuns::Ours { place, machine } = &record.runs else {
            return Err(AwayError::Stays(
                "this chat began on another computer, so it is moved from there".into(),
            ));
        };
        Ok(Self {
            place: *place,
            machine: machine.clone(),
            who: who.to_owned(),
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
    answer(far.call(method, params).await.map_err(wire::refused)?)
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
        AwayError::Lost(_) | AwayError::Machine(_) | AwayError::History(_) | AwayError::Record(_)
    )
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
            records,
            audit,
            settings,
            locks: Locks::default(),
            called_off: CalledOff::default(),
            wakes: Notify::new(),
        }
    }

    pub fn read(&self, chat: &str) -> Result<Option<ChatRecord>, AwayError> {
        self.records.read(chat)
    }

    pub fn list(&self) -> Result<(Vec<ChatRecord>, Vec<String>), AwayError> {
        self.records.list()
    }

    pub async fn may_move(&self, chat: &str, who: &Asker<'_>) -> Result<bool, AwayError> {
        self.here.may_move(chat, who).await
    }

    fn journey(&self, chat: &str, who: &str) -> Result<Journey, AwayError> {
        let record = self.records.read(chat)?.ok_or(AwayError::NotPlaced)?;
        Journey::of(record, who)
    }

    async fn copy_there(
        &self,
        far: &dyn FarMachine,
        chat: &str,
    ) -> Result<shapes::ChatCopy, AwayError> {
        call(far, "chatCopies.get", json!({ "sessionId": chat })).await
    }

    async fn is_ready(&self, chat: &str, machine: &str, who: &str) -> Result<(), AwayError> {
        let agent = self.here.card(chat).await?.agent;
        let far = self.aways.machines.reach(machine, who).await?;
        let there = self
            .copy_there(far.as_ref(), chat)
            .await
            .map_err(|error| match error {
                AwayError::Refused(_) => {
                    AwayError::Machine("its Nessa can't take a chat yet. Update Nessa there".into())
                }
                error => error,
            })?;
        if there.agents.contains(&agent) {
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
        let known = self.records.read(chat)?;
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
        let mut journey = Journey::of(record, who)?;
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
        self.aways.place_chat(ask).await?;
        journey.machine = machine.to_owned();
        journey.record.who = who.to_owned();
        journey.record.told = None;
        let leaves = self.after(&journey, ChatEvent::Leaves)?;
        self.here
            .leave(chat, &|| {
                self.saved(&journey, &leaves, "chat_leaves", "asked", None)
            })
            .await?;
        self.wakes.notify_one();
        Ok(leaves)
    }

    pub async fn come_home(&self, chat: &str, who: &str) -> Result<ChatRecord, AwayError> {
        let _asked = self.called_off.ask(chat);
        let _held = self.locks.of(chat).lock_owned().await;
        let mut journey = self.journey(chat, who)?;
        journey.record.told = None;
        match journey.place.work() {
            Work::Home | Work::Returning => {}
            Work::Going => self.stays(&mut journey, "called off", None).await?,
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
        self.aways.files_home(&journey.record.chat).await?;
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
        after: &ChatRecord,
        action: &'static str,
        cause: &str,
        failure: Option<&'static str>,
    ) -> Result<(), AwayError> {
        self.records.save(after)?;
        self.audit.record(&AwayEvent {
            thread: after.chat.clone(),
            machine: before.machine.clone(),
            action,
            before: format!("{:?}", before.place),
            after: format!("{:?}", after.runs),
            cause: cause.to_owned(),
            failure,
            initiator: before.who.clone(),
        })
    }

    fn happens(
        &self,
        journey: &mut Journey,
        event: ChatEvent,
        action: &'static str,
        cause: &str,
    ) -> Result<(), AwayError> {
        let record = self.after(journey, event)?;
        self.saved(journey, &record, action, cause, None)?;
        *journey = Journey::of(record, &journey.who)?;
        if matches!(journey.place.work(), Work::Home | Work::There) {
            self.handed.clear(&journey.record.chat, None);
        }
        Ok(())
    }

    fn troubled(&self, journey: &mut Journey, step: ChatStep, error: &AwayError) {
        let mut record = journey.record.clone();
        let trouble = Some(error.to_string());
        let is_new = record.trouble != trouble;
        record.trouble = trouble;
        record.failures = record.failures.saturating_add(1);
        record.waits_until_ms =
            waits(record.failures, self.settings.first_wait).map_or(0, |wait| now_ms() + wait);
        let kept = if is_new {
            let cause = format!("{step:?}: {error}");
            self.saved(
                journey,
                &record,
                "chat_step_failed",
                &cause,
                Some(error.word()),
            )
        } else {
            self.records.save(&record)
        };
        if let Err(kept) = kept {
            tracing::warn!(%kept, %error, chat = record.chat, "a failed step of a chat's move was not recorded");
        }
        journey.record = record;
    }

    async fn there(
        &self,
        journey: &Journey,
    ) -> Result<(OnTheBox, Option<Arc<dyn FarMachine>>), AwayError> {
        if self
            .aways
            .machines
            .stands(&journey.machine)
            .await?
            .unwrap_or(Stands::Gone)
            == Stands::Gone
        {
            return Ok((OnTheBox::BoxIsGone, None));
        }
        let far = match self
            .aways
            .machines
            .reach(&journey.machine, &journey.who)
            .await
        {
            Err(AwayError::MachineGone) => return Ok((OnTheBox::BoxIsGone, None)),
            far => far?,
        };
        let copy = self.copy_there(far.as_ref(), &journey.record.chat).await?;
        let copy = match wire::heard(&copy)? {
            None => OnTheBox::NoCopy,
            Some(copy) => OnTheBox::Copy(copy),
        };
        Ok((copy, Some(far)))
    }

    pub async fn forget(&self, chat: &str) -> Result<(), AwayError> {
        let _asked = self.called_off.ask(chat);
        let _held = self.locks.of(chat).lock_owned().await;
        let Some(record) = self.records.read(chat)? else {
            return Ok(());
        };
        let who = record.who.clone();
        let journey = Journey::of(record, &who)?;
        if let (OnTheBox::Copy(_), Some(far)) = self.there(&journey).await? {
            let params = SessionsDeleteParams {
                session_id: chat.to_owned(),
                request_id: request(),
                delete_artifacts: None,
            };
            match call::<Value>(far.as_ref(), "sessions.delete", params).await {
                Ok(_) | Err(AwayError::NoSession) => {}
                Err(error) => return Err(error),
            }
        }
        self.handed.clear(chat, None);
        self.audit.record(&AwayEvent {
            thread: chat.to_owned(),
            machine: journey.machine.clone(),
            action: "chat_forgotten",
            before: format!("{:?}", journey.place),
            after: "deleted".into(),
            cause: DELETED.into(),
            failure: None,
            initiator: who,
        })?;
        self.records.remove(chat)
    }

    pub async fn go_on(&self, chat: &str, who: &str) -> Result<ChatRecord, AwayError> {
        let _held = self.locks.of(chat).lock_owned().await;
        let mut journey = self.journey(chat, who)?;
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
        self.saved(journey, &record, "chat_runs_there", OPENED, None)?;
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
                let order = shapes::ChatCopiesOpenParams {
                    request_id: request(),
                    session_id: chat,
                    trip: trip.into(),
                };
                let opened = call::<Value>(far()?, "chatCopies.open", order).await;
                opened.map(drop)
            }
            ChatStep::HoldThere => {
                let order = shapes::ChatCopiesCloseParams {
                    request_id: request(),
                    session_id: chat,
                    trip: trip.into(),
                };
                match call::<Value>(far()?, "chatCopies.close", order).await {
                    Err(AwayError::AtWork) => {
                        journey.record.told = Some(AwayError::AtWork.to_string());
                        let cause = "it is at work there";
                        self.happens(journey, ChatEvent::StaysThere, "chat_stays_there", cause)
                    }
                    closed => closed.map(drop),
                }
            }
            ChatStep::SaveHere => self.bring(journey, far()?).await,
            ChatStep::GiveUp => {
                let was = journey.place.work();
                self.aways.files_home(&chat).await?;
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

    async fn send(&self, journey: &Journey, far: &dyn FarMachine) -> Result<(), AwayError> {
        let chat = &journey.record.chat;
        let there = self.aways.files_there(chat, &journey.who).await?;
        let card = shapes::ChatCard::from(self.here.card(chat).await?);
        let made: Value = far
            .call(
                "projects.create",
                json!({
                    "requestId": there.key,
                    "name": there.branch,
                    "folder": there.folder,
                    "agent": card.agent,
                    "model": card.model,
                    "approvalMode": card.approval_mode,
                }),
            )
            .await?;
        let project = made["project"]["projectId"]
            .as_str()
            .ok_or_else(|| AwayError::Unreadable("its project has no id".into()))?;
        let trip = journey.place.trips();
        let name = Handed::name(chat, trip);
        let folder = self.handed.folder(&name);
        self.handed.clear(chat, Some(&name));
        self.histories.pack(chat, &folder).await?;
        let to = far.folder(&Handed::there(&name)).await?;
        let key = Handed::key(&name);
        let carried = self.aways.files.carry_out(&key, &folder, to.as_ref());
        carried.await.map_err(not_carried)?;
        call::<Value>(
            far,
            "chatCopies.add",
            shapes::ChatCopiesAddParams {
                request_id: request(),
                session_id: chat.clone(),
                trip: trip.into(),
                project_id: project.to_owned(),
                card,
            },
        )
        .await
        .map(drop)
    }

    async fn bring(&self, journey: &mut Journey, far: &dyn FarMachine) -> Result<(), AwayError> {
        let chat = journey.record.chat.clone();
        let trip = journey.place.trips();
        let packed: shapes::ChatCopiesPackResult = call(
            far,
            "chatCopies.pack",
            shapes::ChatCopiesPackParams {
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
        self.here
            .settle(&chat, &packed.card.into(), None, &journey.record.who)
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
        let cause = "its files and its history are here";
        self.happens(journey, ChatEvent::CameHome, "chat_came_home", cause)
    }

    pub async fn keep_looking(self: Arc<Self>) {
        loop {
            self.look().await;
            tokio::select! {
                () = self.wakes.notified() => {}
                () = clock::sleep(self.settings.look_every) => {}
            }
        }
    }

    pub async fn look(&self) {
        let (records, unreadable) = match self.records.list() {
            Ok(list) => list,
            Err(error) => {
                tracing::warn!(%error, "the chats on other machines can't be read");
                return;
            }
        };
        for file in unreadable {
            tracing::error!(file, "where a chat runs can't be read, so it runs nowhere");
        }
        for record in records {
            if now_ms() < record.waits_until_ms {
                continue;
            }
            match self.goes_on(&record).await {
                Ok(true) => {}
                Ok(false) => continue,
                Err(error) => {
                    tracing::warn!(%error, chat = record.chat, "a chat's box can't be asked after");
                    continue;
                }
            }
            if let Err(error) = self.go_on(&record.chat, NESSA).await {
                tracing::warn!(%error, chat = record.chat, "a chat's move goes on later");
            }
        }
    }
}
