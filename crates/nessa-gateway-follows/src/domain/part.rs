use super::place::Place;

/// One thing a source tells. Its fields are those of `follows.changed`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Part<Change> {
    pub change: Option<Change>,
    /// Where the caller is once it took this. `None` for a picture, and for a
    /// fact no stored change records.
    pub place: Option<Place>,
    /// The first part of a fresh start, or a whole picture.
    pub whole: bool,
    /// The source had more to tell when it read this.
    pub more: bool,
}

impl<Change> Part<Change> {
    pub fn change(change: Change, place: Place) -> Self {
        Self {
            change: Some(change),
            place: Some(place),
            whole: false,
            more: false,
        }
    }

    /// A newest state, which replaces the one before it.
    pub fn picture(change: Change) -> Self {
        Self {
            change: Some(change),
            place: None,
            whole: true,
            more: false,
        }
    }

    /// Something no stored change records. Each read tells it whole.
    pub fn fact(change: Change) -> Self {
        Self {
            change: Some(change),
            place: None,
            whole: false,
            more: false,
        }
    }

    pub(crate) fn begins_a_log(&self) -> bool {
        self.whole && (self.more || self.place.is_some())
    }
}

/// One `follows.changed`, for the writer to put on the wire.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Told {
    pub follow_id: String,
    pub place: Option<Place>,
    pub whole: bool,
    pub more: bool,
    /// JSON text.
    pub change: Option<String>,
}
