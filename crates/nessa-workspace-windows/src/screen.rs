use crate::clicks::{Click, ClickFound};
use crate::drawing::{Drawing, Mark};
use crate::trips::Trips;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ScreenAction {
    Read,
    Type {
        text: String,
        reading: u64,
        replace: Option<String>,
    },
    Show {
        text: String,
        at: Option<ScreenSpot>,
        copy: Option<String>,
        marks: Vec<Mark>,
        drawing: Option<Box<Drawing>>,
        trips: Option<Box<Trips>>,
        reply: Option<CardReply>,
    },
    Click(Click),
    Look,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CardReply {
    pub is_tried: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ScreenEnd {
    Finished,
    Asked(String),
    Taken,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ScreenSpot {
    pub x: u32,
    pub y: u32,
}

impl ScreenAction {
    pub fn letters(&self) -> usize {
        match self {
            Self::Read | Self::Look => 0,
            Self::Type { text, .. } => text.chars().count(),
            Self::Click(click) => click.reason().chars().count(),
            Self::Show {
                text,
                copy,
                marks,
                drawing,
                trips,
                ..
            } => {
                text.chars().count()
                    + copy.as_deref().map_or(0, |copy| copy.chars().count())
                    + marks.iter().map(Mark::letters).sum::<usize>()
                    + drawing.as_ref().map_or(0, |drawing| drawing.letters())
                    + trips.as_ref().map_or(0, |trips| trips.letters())
            }
        }
    }

    pub fn name(&self) -> &'static str {
        match self {
            Self::Read => "read",
            Self::Type { .. } => "type",
            Self::Show { .. } => "show",
            Self::Click(_) => "click",
            Self::Look => "look",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ScreenTold {
    Asked {
        id: u64,
        execution: String,
        action: Box<ScreenAction>,
    },
    Ended {
        execution: String,
        end: ScreenEnd,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ScreenField {
    pub app: String,
    pub reading: u64,
    pub before: String,
    pub selected: String,
    pub after: String,
    pub is_cut: bool,
    pub lines: &'static str,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ScreenArea {
    pub from: ScreenSpot,
    pub to: ScreenSpot,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ScreenPicture {
    pub digest: String,
    pub media_type: String,
    pub size: u64,
    pub safe: Option<ScreenArea>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ScreenAnswer {
    Read(ScreenField),
    Typed(ScreenField),
    Shown,
    Clicked(ClickFound),
    Looked(ScreenPicture),
    Pictured {
        media_type: String,
        bytes: Vec<u8>,
        safe: Option<ScreenArea>,
    },
    Refused {
        code: &'static str,
        found: Option<ClickFound>,
    },
    Unsure {
        found: Option<ClickFound>,
    },
}

impl ScreenAnswer {
    pub fn found(&self) -> Option<&ClickFound> {
        match self {
            Self::Clicked(found) => Some(found),
            Self::Refused { found, .. } | Self::Unsure { found } => found.as_ref(),
            Self::Read(_)
            | Self::Typed(_)
            | Self::Shown
            | Self::Looked(_)
            | Self::Pictured { .. } => None,
        }
    }
}
