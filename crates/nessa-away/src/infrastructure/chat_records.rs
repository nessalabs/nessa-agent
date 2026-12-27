use super::{
    records::StoredWork,
    saved_files::{record, SavedFiles},
};
use crate::{
    application::ChatRecords,
    domain::{
        AwayError, AwayEvent, BoxProject, ChatRecord, ChatRuns, HandedChat, HandedWish,
        ReceivedChat, SeatStands,
    },
};
use nessa_away_core::{ChatCopy, ChatPlace, CopyStands};
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, path::PathBuf};

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum StoredCopy {
    Arriving,
    Held { trip: u32 },
    Open { trip: u32 },
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum StoredRuns {
    Ours(StoredPlace),
    Visits(StoredCopy),
    HandedTo {
        invitation: String,
        wish: StoredWish,
        before: Option<StoredPlace>,
    },
    Received {
        invitation: String,
        stands: StoredSeat,
    },
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum StoredWish {
    Nothing,
    Cancel,
    TakeBack,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum StoredSeat {
    Held,
    Open,
    Shut,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct StoredPlace {
    place: StoredWork,
    trips: u32,
    machine: String,
}

impl StoredPlace {
    fn of(place: &ChatPlace, machine: &str) -> Self {
        Self {
            place: place.work().into(),
            trips: place.trips(),
            machine: machine.to_owned(),
        }
    }

    fn restored(self) -> Result<(ChatPlace, String), AwayError> {
        let place = ChatPlace::restored(self.place.into(), self.trips)
            .ok_or_else(|| record("the chat is away with no trip"))?;
        Ok((place, self.machine))
    }
}

impl From<HandedWish> for StoredWish {
    fn from(wish: HandedWish) -> Self {
        match wish {
            HandedWish::Nothing => Self::Nothing,
            HandedWish::Cancel => Self::Cancel,
            HandedWish::TakeBack => Self::TakeBack,
        }
    }
}

impl From<StoredWish> for HandedWish {
    fn from(wish: StoredWish) -> Self {
        match wish {
            StoredWish::Nothing => Self::Nothing,
            StoredWish::Cancel => Self::Cancel,
            StoredWish::TakeBack => Self::TakeBack,
        }
    }
}

impl From<SeatStands> for StoredSeat {
    fn from(stands: SeatStands) -> Self {
        match stands {
            SeatStands::Held => Self::Held,
            SeatStands::Open => Self::Open,
            SeatStands::Shut => Self::Shut,
        }
    }
}

impl From<StoredSeat> for SeatStands {
    fn from(stands: StoredSeat) -> Self {
        match stands {
            StoredSeat::Held => Self::Held,
            StoredSeat::Open => Self::Open,
            StoredSeat::Shut => Self::Shut,
        }
    }
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct StoredProject {
    key: String,
    id: String,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct StoredEvent {
    at_ms: u64,
    machine: String,
    action: String,
    before: String,
    after: String,
    cause: String,
    failure: Option<String>,
    initiator: String,
}

impl From<&AwayEvent> for StoredEvent {
    fn from(event: &AwayEvent) -> Self {
        Self {
            at_ms: event.at_ms,
            machine: event.machine.clone(),
            action: event.action.to_string(),
            before: event.before.clone(),
            after: event.after.clone(),
            cause: event.cause.clone(),
            failure: event.failure.as_deref().map(str::to_owned),
            initiator: event.initiator.clone(),
        }
    }
}

impl StoredEvent {
    fn of(self, chat: &str) -> AwayEvent {
        AwayEvent {
            at_ms: self.at_ms,
            thread: chat.to_owned(),
            machine: self.machine,
            action: self.action.into(),
            before: self.before,
            after: self.after,
            cause: self.cause,
            failure: self.failure.map(Into::into),
            initiator: self.initiator,
        }
    }
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Stored {
    chat: String,
    runs: StoredRuns,
    boxes: BTreeMap<String, Option<StoredProject>>,
    opened: bool,
    who: String,
    trouble: Option<String>,
    failures: u32,
    waits_until_ms: u64,
    told: Option<String>,
    untold: Vec<StoredEvent>,
}

impl From<&ChatRecord> for Stored {
    fn from(kept: &ChatRecord) -> Self {
        Self {
            chat: kept.chat.clone(),
            runs: match &kept.runs {
                ChatRuns::Ours { place, machine } => {
                    StoredRuns::Ours(StoredPlace::of(place, machine))
                }
                ChatRuns::Visits(None) => StoredRuns::Visits(StoredCopy::Arriving),
                ChatRuns::Visits(Some(copy)) => StoredRuns::Visits(match copy.stands() {
                    CopyStands::Held => StoredCopy::Held { trip: copy.trip() },
                    CopyStands::Open => StoredCopy::Open { trip: copy.trip() },
                }),
                ChatRuns::HandedTo(handed) => StoredRuns::HandedTo {
                    invitation: handed.invitation().to_owned(),
                    wish: handed.wish().into(),
                    before: handed
                        .before()
                        .map(|(place, machine)| StoredPlace::of(place, machine)),
                },
                ChatRuns::Received(received) => StoredRuns::Received {
                    invitation: received.invitation().to_owned(),
                    stands: received.stands().into(),
                },
            },
            boxes: kept
                .boxes
                .iter()
                .map(|(machine, project)| {
                    let project = project.clone();
                    let project = project.map(|BoxProject { key, id }| StoredProject { key, id });
                    (machine.clone(), project)
                })
                .collect(),
            opened: kept.opened,
            who: kept.who.clone(),
            trouble: kept.trouble.clone(),
            failures: kept.failures,
            waits_until_ms: kept.waits_until_ms,
            told: kept.told.clone(),
            untold: kept.untold.iter().map(Into::into).collect(),
        }
    }
}

impl TryFrom<Stored> for ChatRecord {
    type Error = AwayError;

    fn try_from(stored: Stored) -> Result<Self, AwayError> {
        let copy = |stands, trip| {
            ChatCopy::restored(stands, trip)
                .map(Some)
                .ok_or_else(|| record("a copy came with no trip"))
        };
        let untold = stored.untold.into_iter();
        let untold = untold.map(|event| event.of(&stored.chat)).collect();
        Ok(Self {
            untold,
            chat: stored.chat,
            runs: match stored.runs {
                StoredRuns::Ours(place) => {
                    let (place, machine) = place.restored()?;
                    ChatRuns::Ours { place, machine }
                }
                StoredRuns::Visits(StoredCopy::Arriving) => ChatRuns::Visits(None),
                StoredRuns::Visits(StoredCopy::Held { trip }) => {
                    ChatRuns::Visits(copy(CopyStands::Held, trip)?)
                }
                StoredRuns::Visits(StoredCopy::Open { trip }) => {
                    ChatRuns::Visits(copy(CopyStands::Open, trip)?)
                }
                StoredRuns::HandedTo {
                    invitation,
                    wish,
                    before,
                } => {
                    let before = before.map(StoredPlace::restored).transpose()?;
                    let handed = HandedChat::restored(invitation, wish.into(), before)
                        .ok_or_else(|| record("the chat was handed off while it was away"))?;
                    ChatRuns::HandedTo(handed)
                }
                StoredRuns::Received { invitation, stands } => {
                    ChatRuns::Received(ReceivedChat::new(invitation, stands.into()))
                }
            },
            boxes: stored
                .boxes
                .into_iter()
                .map(|(machine, project)| {
                    let project = project.map(|StoredProject { key, id }| BoxProject { key, id });
                    (machine, project)
                })
                .collect(),
            opened: stored.opened,
            who: stored.who,
            trouble: stored.trouble,
            failures: stored.failures,
            waits_until_ms: stored.waits_until_ms,
            told: stored.told,
        })
    }
}

pub struct FileChatRecords {
    files: SavedFiles,
}

impl FileChatRecords {
    pub fn new(root: PathBuf) -> Self {
        Self {
            files: SavedFiles::new(root),
        }
    }
}

impl ChatRecords for FileChatRecords {
    fn list(&self) -> Result<(Vec<ChatRecord>, Vec<String>), AwayError> {
        self.files.all(|chat| ChatRecords::read(self, chat))
    }

    fn read(&self, chat: &str) -> Result<Option<ChatRecord>, AwayError> {
        let Some(stored) = self.files.read::<Stored>(chat)? else {
            return Ok(None);
        };
        if stored.chat != chat {
            return Err(record("it names another chat"));
        }
        stored.try_into().map(Some)
    }

    fn save(&self, kept: &ChatRecord) -> Result<(), AwayError> {
        self.files.save(&kept.chat, &Stored::from(kept))
    }

    fn remove(&self, chat: &str) -> Result<(), AwayError> {
        self.files.remove(chat)
    }
}
