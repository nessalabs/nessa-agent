use super::screen_drawing::{list, names, one_line, word};
use nessa_workspace_windows::{limits, LineLetters, RowRefused, TripRow, Trips, TripsRefused};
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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum SignRefused {
    Row { number: usize, refused: RowRefused },
    Letters { number: usize },
    Board(TripsRefused),
}

impl SignRefused {
    pub(super) fn meaning(self) -> String {
        match self {
            Self::Row { number, refused } => {
                let wrong = match refused {
                    RowRefused::Line => format!(
                        "needs a line of 1 to {} letters, as on its sign",
                        limits::MAX_LINE_CHARS
                    ),
                    RowRefused::Color => "needs a color such as #ee352e".into(),
                    RowRefused::Text => {
                        format!("needs a text of 1 to {} letters", limits::MAX_ROW_CHARS)
                    }
                    RowRefused::Time => too_long("time"),
                    RowRefused::Note => too_long("note"),
                };
                format!("Row {number} {wrong}.")
            }
            Self::Letters { number } => {
                format!("Row {number} has letters that are not white or black.")
            }
            Self::Board(TripsRefused::Title) => format!(
                "A board needs a title of 1 to {} letters.",
                limits::MAX_TITLE_CHARS
            ),
            Self::Board(TripsRefused::Source) => format!(
                "A board needs a source of 1 to {} letters.",
                limits::MAX_SOURCE_CHARS
            ),
            Self::Board(TripsRefused::Rows) => {
                format!("A board has 1 to {} rows.", limits::MAX_ROWS)
            }
        }
    }
}

fn too_long(what: &str) -> String {
    let most = limits::MAX_TIME_CHARS;
    format!("has a {what} that is empty or longer than {most} letters")
}

pub(super) fn trips(given: TripsGiven) -> Result<Trips, SignRefused> {
    let row = |(at, given): (usize, RowGiven)| {
        let number = at + 1;
        let letters = given
            .letters
            .map(|name| LineLetters::named(&name).ok_or(SignRefused::Letters { number }));
        TripRow::new(
            one_line(&given.line),
            given.color,
            letters.transpose()?,
            one_line(&given.text),
            given.time.as_deref().map(one_line),
            given.note.as_deref().map(one_line),
        )
        .map_err(|refused| SignRefused::Row { number, refused })
    };
    let rows = given.rows.into_iter().enumerate().map(row);
    Trips::new(
        one_line(&given.title),
        rows.collect::<Result<_, _>>()?,
        one_line(&given.source),
    )
    .map_err(SignRefused::Board)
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
