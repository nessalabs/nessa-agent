use crate::domain::{AwayError, ChatCard, HistoryMark, HistoryPiece};
use base64::{engine::general_purpose::STANDARD, Engine};
use nessa_away_core::{ChatCopy, CopyStands};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CopyStanding {
    None,
    Held,
    Open,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CopyState {
    pub stands: CopyStanding,
    pub trip: Option<u32>,
    pub agents: Vec<String>,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct WireMark {
    pub units: u64,
    pub digest: String,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct WirePiece {
    pub after: WireMark,
    pub units: Vec<String>,
    pub last: bool,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct WireCard {
    pub title: Option<String>,
    pub agent: String,
    pub model: String,
    pub approval_mode: String,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CopyTake {
    pub request_id: String,
    pub session_id: String,
    pub trip: u32,
    pub project_id: String,
    pub card: WireCard,
    pub piece: WirePiece,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CopyTaken {
    pub holds: WireMark,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CopyOrder {
    pub request_id: String,
    pub session_id: String,
    pub trip: u32,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CopyRead {
    pub session_id: String,
    pub trip: u32,
    pub after: WireMark,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CopyPiece {
    pub piece: WirePiece,
    pub card: WireCard,
}

fn unreadable(error: impl ToString) -> AwayError {
    AwayError::Unreadable(error.to_string())
}

impl CopyState {
    pub fn new(copy: Option<ChatCopy>, agents: Vec<String>) -> Self {
        Self {
            stands: match copy.map(|copy| copy.stands()) {
                None => CopyStanding::None,
                Some(CopyStands::Held) => CopyStanding::Held,
                Some(CopyStands::Open) => CopyStanding::Open,
            },
            trip: copy.map(|copy| copy.trip()),
            agents,
        }
    }

    pub fn copy(&self) -> Result<Option<ChatCopy>, AwayError> {
        let (stands, trip) = match (self.stands, self.trip) {
            (CopyStanding::None, None) => return Ok(None),
            (CopyStanding::Held, Some(trip)) => (CopyStands::Held, trip),
            (CopyStanding::Open, Some(trip)) => (CopyStands::Open, trip),
            _ => return Err(unreadable("a copy that contradicts itself")),
        };
        ChatCopy::restored(stands, trip)
            .map(Some)
            .ok_or_else(|| unreadable("a copy that came with no trip"))
    }
}

impl From<HistoryMark> for WireMark {
    fn from(mark: HistoryMark) -> Self {
        Self {
            units: mark.units,
            digest: STANDARD.encode(mark.digest),
        }
    }
}

impl TryFrom<WireMark> for HistoryMark {
    type Error = AwayError;

    fn try_from(mark: WireMark) -> Result<Self, AwayError> {
        let digest = STANDARD.decode(mark.digest).map_err(unreadable)?;
        Ok(Self {
            units: mark.units,
            digest: digest
                .try_into()
                .map_err(|_| unreadable("a digest of another length"))?,
        })
    }
}

impl From<HistoryPiece> for WirePiece {
    fn from(piece: HistoryPiece) -> Self {
        Self {
            after: piece.after.into(),
            units: piece
                .units
                .iter()
                .map(|unit| STANDARD.encode(unit))
                .collect(),
            last: piece.last,
        }
    }
}

impl TryFrom<WirePiece> for HistoryPiece {
    type Error = AwayError;

    fn try_from(piece: WirePiece) -> Result<Self, AwayError> {
        Ok(Self {
            after: piece.after.try_into()?,
            units: piece
                .units
                .into_iter()
                .map(|unit| STANDARD.decode(unit).map_err(unreadable))
                .collect::<Result<_, _>>()?,
            last: piece.last,
        })
    }
}

impl From<ChatCard> for WireCard {
    fn from(card: ChatCard) -> Self {
        Self {
            title: card.title,
            agent: card.agent,
            model: card.model,
            approval_mode: card.approval_mode,
        }
    }
}

impl From<WireCard> for ChatCard {
    fn from(card: WireCard) -> Self {
        Self {
            title: card.title,
            agent: card.agent,
            model: card.model,
            approval_mode: card.approval_mode,
        }
    }
}
