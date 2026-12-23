use super::place::Place;
use std::time::Duration;

/// What one read found, for the caller to take in this order.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Read<Change> {
    /// What the caller holds no longer counts. This read begins it anew.
    pub start: bool,
    pub changes: Vec<Row<Change>>,
    pub then: Then<Change>,
}

/// One change.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Row<Change> {
    pub change: Change,
    /// Where the caller is once it took this. `None` when it can't go on from
    /// here. After a cut it is then told this row again.
    pub place: Option<Place>,
}

/// What comes after the changes of a read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Then<Change> {
    /// There is more. The next read goes on from this place at once.
    ReadOn(Place),
    /// That was all, until something changes.
    Rest {
        /// Where the caller is now. `None` for a thing without places: its
        /// every read is a start.
        place: Option<Place>,
        /// Everything true now that no stored change records, told together
        /// when any of it differs. Each is a whole answer, such as every
        /// running chat, and is there also when empty. One too long for a
        /// frame is several, of which the first says that it begins anew.
        facts: Vec<Change>,
        /// Read again after this long, for facts nobody announces.
        look_again: Option<Duration>,
    },
}

impl<Change> Read<Change> {
    /// A newest state, which replaces the one before it.
    pub fn picture(change: Change) -> Self {
        Self::whole(vec![change])
    }

    /// A thing without places, told whole each time it changes.
    pub fn whole(changes: Vec<Change>) -> Self {
        Self {
            start: true,
            changes: changes
                .into_iter()
                .map(|change| Row {
                    change,
                    place: None,
                })
                .collect(),
            then: Then::Rest {
                place: None,
                facts: Vec::new(),
                look_again: None,
            },
        }
    }
}

/// One `follows.changed`, for the writer to put on the wire.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Told {
    pub follow_id: String,
    pub place: Option<Place>,
    pub whole: bool,
    pub more: bool,
    /// JSON text.
    pub change: Option<String>,
}
