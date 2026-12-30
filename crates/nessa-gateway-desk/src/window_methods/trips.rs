use nessa_contract_desk::shapes as wire;
use nessa_workspace_windows::{LineLetters, TripRow, Trips};

fn row(row: &TripRow) -> wire::TripRow {
    wire::TripRow {
        line: row.line().into(),
        color: row.color().into(),
        letters: row.letters().map(|letters| match letters {
            LineLetters::White => wire::LineLetters::White,
            LineLetters::Black => wire::LineLetters::Black,
        }),
        text: row.text().into(),
        time: row.time().map(Into::into),
        note: row.note().map(Into::into),
    }
}

pub(super) fn trips(trips: &Trips) -> wire::ScreenTrips {
    wire::ScreenTrips {
        title: trips.title().into(),
        rows: trips.rows().iter().map(row).collect(),
        source: trips.source().into(),
    }
}
