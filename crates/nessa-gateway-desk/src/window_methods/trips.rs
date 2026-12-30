use nessa_contract_desk::shapes as wire;
use nessa_workspace_windows::{LineLetters, TripRow, Trips};

fn row(row: TripRow) -> wire::TripRow {
    wire::TripRow {
        line: row.line,
        color: row.color,
        letters: row.letters.map(|letters| match letters {
            LineLetters::White => wire::LineLetters::White,
            LineLetters::Black => wire::LineLetters::Black,
        }),
        text: row.text,
        time: row.time,
        note: row.note,
    }
}

pub(super) fn trips(trips: Trips) -> wire::ScreenTrips {
    wire::ScreenTrips {
        title: trips.title,
        rows: trips.rows.into_iter().map(row).collect(),
        source: trips.source,
    }
}
