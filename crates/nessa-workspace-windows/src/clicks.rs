use crate::limits::{MAX_NAME_CHARS, MAX_REASON_CHARS, SPOTS};
use crate::words::is_word;
use crate::ScreenSpot;

names!(ClickKind {
    Asked = "asked",
    Unsure = "unsure",
    Changes = "changes",
});

names!(ClickBy {
    Nessa = "nessa",
    Time = "time",
    Person = "person",
});

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ClickRefused {
    Spot,
    Name,
    Reason,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Click {
    at: ScreenSpot,
    name: String,
    reason: String,
    kind: ClickKind,
}

impl Click {
    pub fn new(
        at: ScreenSpot,
        name: String,
        reason: String,
        kind: ClickKind,
    ) -> Result<Self, ClickRefused> {
        if at.x > SPOTS || at.y > SPOTS {
            return Err(ClickRefused::Spot);
        }
        if !is_word(&name, MAX_NAME_CHARS) {
            return Err(ClickRefused::Name);
        }
        if !is_word(&reason, MAX_REASON_CHARS) {
            return Err(ClickRefused::Reason);
        }
        Ok(Self {
            at,
            name,
            reason,
            kind,
        })
    }

    pub fn at(&self) -> ScreenSpot {
        self.at
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn reason(&self) -> &str {
        &self.reason
    }

    pub fn kind(&self) -> ClickKind {
        self.kind
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ClickFound {
    pub name: String,
    pub kind: ClickKind,
    pub by: Option<ClickBy>,
}
