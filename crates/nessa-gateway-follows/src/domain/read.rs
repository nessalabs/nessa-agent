use super::place::Place;
use std::time::Duration;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Read<Change> {
    pub start: bool,
    pub changes: Vec<Row<Change>>,
    pub then: Then<Change>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Row<Change> {
    pub change: Change,
    pub place: Option<Place>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Then<Change> {
    ReadOn(Option<Place>),
    Rest {
        place: Option<Place>,
        facts: Vec<Change>,
        look_again: Option<Duration>,
    },
}

impl<Change> Read<Change> {
    pub fn picture(change: Change) -> Self {
        Self::whole(vec![change])
    }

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

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Told {
    pub follow_id: String,
    pub place: Option<Place>,
    pub whole: bool,
    pub more: bool,
    pub change: Option<String>,
}
