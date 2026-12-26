use super::{
    records::StoredWork,
    saved_files::{record, SavedFiles},
};
use crate::{
    application::ChatRecords,
    domain::{AwayError, ChatRecord, ChatRuns},
};
use nessa_away_core::{ChatCopy, ChatPlace, CopyStands};
use nessa_conversation::application::{ConversationPlaces, EnvironmentFuture, PlacementError};
use nessa_conversation_core::ConversationId;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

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
    Ours {
        place: StoredWork,
        trips: u32,
        machine: String,
    },
    Visits(StoredCopy),
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Stored {
    chat: String,
    runs: StoredRuns,
    who: String,
    trouble: Option<String>,
    failures: u32,
    waits_until_ms: u64,
    told: Option<String>,
}

impl From<&ChatRecord> for Stored {
    fn from(kept: &ChatRecord) -> Self {
        Self {
            chat: kept.chat.clone(),
            runs: match &kept.runs {
                ChatRuns::Ours { place, machine } => StoredRuns::Ours {
                    place: place.work().into(),
                    trips: place.trips(),
                    machine: machine.clone(),
                },
                ChatRuns::Visits(None) => StoredRuns::Visits(StoredCopy::Arriving),
                ChatRuns::Visits(Some(copy)) => StoredRuns::Visits(match copy.stands() {
                    CopyStands::Held => StoredCopy::Held { trip: copy.trip() },
                    CopyStands::Open => StoredCopy::Open { trip: copy.trip() },
                }),
            },
            who: kept.who.clone(),
            trouble: kept.trouble.clone(),
            failures: kept.failures,
            waits_until_ms: kept.waits_until_ms,
            told: kept.told.clone(),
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
        Ok(Self {
            chat: stored.chat,
            runs: match stored.runs {
                StoredRuns::Ours {
                    place,
                    trips,
                    machine,
                } => ChatRuns::Ours {
                    place: ChatPlace::restored(place.into(), trips)
                        .ok_or_else(|| record("the chat is away with no trip"))?,
                    machine,
                },
                StoredRuns::Visits(StoredCopy::Arriving) => ChatRuns::Visits(None),
                StoredRuns::Visits(StoredCopy::Held { trip }) => {
                    ChatRuns::Visits(copy(CopyStands::Held, trip)?)
                }
                StoredRuns::Visits(StoredCopy::Open { trip }) => {
                    ChatRuns::Visits(copy(CopyStands::Open, trip)?)
                }
            },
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

impl ConversationPlaces for FileChatRecords {
    fn read<'a>(
        &'a self,
        conversation: &'a ConversationId,
    ) -> EnvironmentFuture<'a, Result<(), PlacementError>> {
        Box::pin(async move {
            match ChatRecords::read(self, &conversation.to_string()) {
                Ok(None) => Ok(()),
                Ok(Some(kept)) if kept.may_run_here() => Ok(()),
                Ok(Some(_)) => Err(PlacementError::Moved),
                Err(error) => {
                    tracing::warn!(%error, %conversation, "where a chat runs can't be read");
                    Err(PlacementError::Unreadable)
                }
            }
        })
    }

    fn erase<'a>(
        &'a self,
        conversation: &'a ConversationId,
    ) -> EnvironmentFuture<'a, Result<(), PlacementError>> {
        Box::pin(async move {
            self.remove(&conversation.to_string())
                .map_err(|_| PlacementError::Unavailable)
        })
    }
}
