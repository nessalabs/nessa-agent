use crate::agent_view::{line, supplied, MAX_VIEW_PLACE_CHARS};
use crate::place_time::place_time;
use serde::{Deserialize, Serialize};

pub const MAX_FLIGHT_WORD_CHARS: usize = 12;
pub const AIRPORT_PATTERN: &str = "^[A-Z]{3}$";
const LONGEST_FLIGHT_SECONDS: i64 = 24 * 60 * 60;

#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum FlightStatus {
    OnTime,
    Delayed,
    Landed,
    Cancelled,
}

impl FlightStatus {
    pub const ALL: [&'static str; 4] = ["on_time", "delayed", "landed", "cancelled"];
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Airport {
    pub code: String,
    pub city: String,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Flight {
    #[serde(
        default,
        deserialize_with = "supplied",
        skip_serializing_if = "Option::is_none"
    )]
    pub who: Option<String>,
    pub number: String,
    pub from: Airport,
    pub to: Airport,
    pub departs: String,
    pub lands: String,
    #[serde(
        default,
        deserialize_with = "supplied",
        skip_serializing_if = "Option::is_none"
    )]
    pub gate: Option<String>,
    pub status: FlightStatus,
}

fn airport(given: Airport) -> Option<Airport> {
    (given.code.len() == 3 && given.code.bytes().all(|byte| byte.is_ascii_uppercase()))
        .then_some(())?;
    Some(Airport {
        city: line(&given.city, MAX_VIEW_PLACE_CHARS)?,
        ..given
    })
}

pub(crate) fn flight(given: Flight) -> Option<Flight> {
    let lasts = place_time(&given.lands)?.signed_duration_since(place_time(&given.departs)?);
    (1..=LONGEST_FLIGHT_SECONDS)
        .contains(&lasts.num_seconds())
        .then_some(())?;
    let optional = |text: Option<String>, most| match text {
        Some(text) => line(&text, most).map(Some),
        None => Some(None),
    };
    Some(Flight {
        who: optional(given.who, MAX_VIEW_PLACE_CHARS)?,
        gate: optional(given.gate, MAX_FLIGHT_WORD_CHARS)?,
        number: line(&given.number, MAX_FLIGHT_WORD_CHARS)?,
        from: airport(given.from)?,
        to: airport(given.to)?,
        ..given
    })
}
