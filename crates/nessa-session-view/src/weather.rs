use crate::agent_view::{line, MAX_VIEW_PLACE_CHARS};
use crate::place_time::{place_time, PlaceTime};
use chrono::Timelike;
use serde::{Deserialize, Serialize};

pub const MIN_WEATHER_HOURS: usize = 2;
pub const MAX_WEATHER_HOURS: usize = 8;
pub const MOST_DEGREES: i16 = 150;
pub const PLACE_HOUR_PATTERN: &str =
    "^20[0-9]{2}-[0-9]{2}-[0-9]{2}T[0-9]{2}:00:00[+-][0-9]{2}:[0-9]{2}$";

#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
pub enum TemperatureUnit {
    C,
    F,
}

impl TemperatureUnit {
    pub const ALL: [&'static str; 2] = ["C", "F"];
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Sky {
    Clear,
    Cloudy,
    Drizzle,
    Rain,
    HeavyRain,
    Snow,
}

impl Sky {
    pub const ALL: [&'static str; 6] = ["clear", "cloudy", "drizzle", "rain", "heavy_rain", "snow"];
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct WeatherHour {
    pub at: String,
    pub temperature: i16,
    pub sky: Sky,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Weather {
    pub place: String,
    pub unit: TemperatureUnit,
    pub hours: Vec<WeatherHour>,
}

pub(crate) fn weather(given: Weather) -> Option<Weather> {
    (MIN_WEATHER_HOURS..=MAX_WEATHER_HOURS)
        .contains(&given.hours.len())
        .then_some(())?;
    let mut last: Option<PlaceTime> = None;
    for hour in &given.hours {
        let at = place_time(&hour.at)?;
        (last.is_none_or(|last| last < at)
            && at.minute() == 0
            && at.second() == 0
            && hour.temperature.unsigned_abs() <= MOST_DEGREES.unsigned_abs())
        .then_some(())?;
        last = Some(at);
    }
    Some(Weather {
        place: line(&given.place, MAX_VIEW_PLACE_CHARS)?,
        ..given
    })
}
