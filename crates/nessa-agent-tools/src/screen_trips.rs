use super::screen_drawing::{list, names, one_line, word};
use nessa_workspace_windows::{trips as limits, LineLetters, TripRow, Trips};
use serde::Deserialize;
use serde_json::{json, Value};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RowGiven {
    line: String,
    color: String,
    #[serde(default, deserialize_with = "super::owner_ask::supplied")]
    letters: Option<String>,
    text: String,
    #[serde(default, deserialize_with = "super::owner_ask::supplied")]
    time: Option<String>,
    #[serde(default, deserialize_with = "super::owner_ask::supplied")]
    note: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct TripsGiven {
    title: String,
    rows: Vec<RowGiven>,
    source: String,
}

pub(super) fn trips(given: TripsGiven) -> Result<Trips, String> {
    let row = |(at, given): (usize, RowGiven)| {
        let letters = given.letters.map(|name| {
            LineLetters::named(&name)
                .ok_or_else(|| format!("Row {} has letters that are not white or black.", at + 1))
        });
        Ok(TripRow {
            line: one_line(&given.line),
            color: given.color,
            letters: letters.transpose()?,
            text: one_line(&given.text),
            time: given.time.as_deref().map(one_line),
            note: given.note.as_deref().map(one_line),
        })
    };
    let trips = Trips {
        title: one_line(&given.title),
        rows: given
            .rows
            .into_iter()
            .enumerate()
            .map(row)
            .collect::<Result<_, String>>()?,
        source: one_line(&given.source),
    };
    match trips.wrong() {
        Some(wrong) => Err(wrong),
        None => Ok(trips),
    }
}

pub(super) fn trips_schema() -> Value {
    let row = json!({
        "type": "object",
        "properties": {
            "line": word("The line's name as on its sign, such as 2, Q or M15.", limits::MAX_LINE_CHARS),
            "color": {"type": "string", "pattern": "^#[0-9a-fA-F]{6}$", "description": "The line's own color, as its city publishes it, such as route_color in its open timetable data."},
            "letters": {"type": "string", "enum": names(LineLetters::ALL, LineLetters::as_str), "description": "The color of its name on the sign, such as route_text_color. Without it, it is white where that can be read."},
            "text": word("Where it goes, where it leaves from, or how it runs, such as Delays.", limits::MAX_ROW_CHARS),
            "time": word("When it leaves, such as 9:14.", limits::MAX_TIME_CHARS),
            "note": word("When it gets there, or its platform.", limits::MAX_TIME_CHARS),
        },
        "required": ["line", "color", "text"],
        "additionalProperties": false,
    });
    json!({
        "type": "object",
        "description": "A station sign on the card, for trains, buses and ferries. Look the times and the colors up now, never from memory. If you can't find them, send a plain line without it. text says which one to take. The best one comes first. There is no copy, marks, drawing or reply with it. The card leaves after a minute, so give the same answer in chat too.",
        "properties": {
            "title": word("What the sign is about, such as To Atlantic Av. Name the day unless it is today.", limits::MAX_TITLE_CHARS),
            "rows": list(&row, limits::MAX_ROWS, "The lines, from the top."),
            "source": word("Where the times are from, such as mta.info. Add the word timetable unless they are live.", limits::MAX_SOURCE_CHARS),
        },
        "required": ["title", "rows", "source"],
        "additionalProperties": false,
    })
}

#[cfg(test)]
#[path = "../tests/conversation/screen_trips.rs"]
mod tests;
