use super::{
    ChatRecords, ChatsHere, CopyOrder, CopyPiece, CopyRead, CopyState, CopyTake, CopyTaken,
    Histories,
};
use crate::{
    application::{
        aways::{now_ms, NESSA},
        keeper::waits,
        locks::Locks,
        Ask, AwayAudit, AwayEvent, Aways, FarMachine, Place,
    },
    domain::{AwayError, ChatRecord, ChatRuns, HistoryMark, HistoryPiece},
};
use nessa_away_core::{ChatEvent, ChatPlace, ChatStep, OnTheBox, Stands, Work};
use nessa_timer::clock;
use serde::{de::DeserializeOwned, Serialize};
use serde_json::{json, Value};
use std::{sync::Arc, time::Duration};

const PIECE: usize = 1024 * 1024;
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
    records: Arc<dyn ChatRecords>,
    audit: Arc<dyn AwayAudit>,
    settings: MoveSettings,
    locks: Locks,
}

struct Journey {
    record: ChatRecord,
    place: ChatPlace,
    machine: String,
    who: String,
}

impl Journey {
    fn of(record: ChatRecord, who: &str) -> Result<Self, AwayError> {
        let ChatRuns::Ours { place, machine } = &record.runs else {
            return Err(AwayError::Refused(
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
    answer(far.call(method, params).await?)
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
        records: Arc<dyn ChatRecords>,
        audit: Arc<dyn AwayAudit>,
        settings: MoveSettings,
    ) -> Self {
        Self {
            aways,
            here,
            histories,
            records,
            audit,
            settings,
            locks: Locks::default(),
        }
    }

    pub fn read(&self, chat: &str) -> Result<Option<ChatRecord>, AwayError> {
        self.records.read(chat)
    }

    fn journey(&self, chat: &str, who: &str) -> Result<Journey, AwayError> {
        let record = self.records.read(chat)?.ok_or(AwayError::NotPlaced)?;
        Journey::of(record, who)
    }

    async fn copy_there(&self, far: &dyn FarMachine, chat: &str) -> Result<CopyState, AwayError> {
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
            return Err(AwayError::Refused(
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
            return Err(AwayError::Refused(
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
        Ok(leaves)
    }

    pub async fn turn_back(&self, chat: &str, who: &str) -> Result<ChatRecord, AwayError> {
        let _held = self.locks.of(chat).lock_owned().await;
        let mut journey = self.journey(chat, who)?;
        journey.record.told = None;
        self.happens(
            &mut journey,
            ChatEvent::TurnsBack,
            "chat_turns_back",
            "asked",
        )?;
        Ok(journey.record)
    }

    pub async fn call_off(&self, chat: &str, who: &str) -> Result<ChatRecord, AwayError> {
        let _held = self.locks.of(chat).lock_owned().await;
        let mut journey = self.journey(chat, who)?;
        if journey.place.work() != Work::Going {
            return Err(AwayError::Refused("this chat isn't leaving".into()));
        }
        self.stays(&mut journey, "called off", None).await?;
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
        let copy = match copy.copy()? {
            None => OnTheBox::NoCopy,
            Some(copy) => OnTheBox::Copy(copy),
        };
        Ok((copy, Some(far)))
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
                break;
            }
            let Err(error) = self.perform(&mut journey, step, far.as_deref()).await else {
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

    async fn perform(
        &self,
        journey: &mut Journey,
        step: ChatStep,
        far: Option<&dyn FarMachine>,
    ) -> Result<(), AwayError> {
        let chat = journey.record.chat.clone();
        let far = || far.ok_or(AwayError::MachineGone);
        let order = |trip| CopyOrder {
            request_id: uuid::Uuid::new_v4().to_string(),
            session_id: chat.clone(),
            trip,
        };
        let trip = journey.place.trips();
        match step {
            ChatStep::Rest => Ok(()),
            ChatStep::SendCopy => self.send(journey, far()?).await,
            ChatStep::SaveThere => {
                let cause = "its files and its history are there";
                self.happens(journey, ChatEvent::Arrived, "chat_arrived", cause)
            }
            ChatStep::OpenThere => call::<Value>(far()?, "chatCopies.open", order(trip))
                .await
                .map(drop),
            ChatStep::HoldThere => {
                let held = call::<Value>(far()?, "chatCopies.hold", order(trip)).await;
                match held {
                    Err(AwayError::Refused(code)) if code == AwayError::AtWork.word() => {
                        journey.record.told = Some(AwayError::AtWork.to_string());
                        let cause = "it is at work there";
                        self.happens(journey, ChatEvent::StaysThere, "chat_stays_there", cause)
                    }
                    held => held.map(drop),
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
        let card = self.here.card(chat).await?;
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
        let mut piece = HistoryPiece {
            after: HistoryMark::default(),
            units: Vec::new(),
            last: false,
        };
        let mut before = None;
        loop {
            let last = piece.last;
            let taken: CopyTaken = call(
                far,
                "chatCopies.take",
                CopyTake {
                    request_id: uuid::Uuid::new_v4().to_string(),
                    session_id: chat.clone(),
                    trip: journey.place.trips(),
                    project_id: project.to_owned(),
                    card: card.clone().into(),
                    piece: piece.into(),
                },
            )
            .await?;
            let holds: HistoryMark = taken.holds.try_into()?;
            if last {
                return Ok(());
            }
            if before == Some(holds) {
                return Err(AwayError::History("the copy there doesn't grow".into()));
            }
            before = Some(holds);
            piece = self.histories.read(chat, holds, PIECE).await?;
        }
    }

    async fn bring(&self, journey: &mut Journey, far: &dyn FarMachine) -> Result<(), AwayError> {
        let chat = journey.record.chat.clone();
        let mut holds = self.histories.mark(&chat).await?;
        loop {
            let read: CopyPiece = call(
                far,
                "chatCopies.read",
                CopyRead {
                    session_id: chat.clone(),
                    trip: journey.place.trips(),
                    after: holds.into(),
                },
            )
            .await?;
            let piece: HistoryPiece = read.piece.try_into()?;
            let now = self.histories.add(&chat, &piece).await?;
            if piece.last {
                self.here
                    .settle(&chat, &read.card.into(), None, &journey.who)
                    .await?;
                break;
            }
            if now == holds {
                return Err(AwayError::History("the history here doesn't grow".into()));
            }
            holds = now;
        }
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
            clock::sleep(self.settings.look_every).await;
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
            let ChatRuns::Ours { place, .. } = &record.runs else {
                continue;
            };
            let moves = matches!(place.work(), Work::Going | Work::Returning);
            if !moves || now_ms() < record.waits_until_ms {
                continue;
            }
            if let Err(error) = self.go_on(&record.chat, NESSA).await {
                tracing::warn!(%error, chat = record.chat, "a chat's move goes on later");
            }
        }
    }
}
