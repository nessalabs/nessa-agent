#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ScreenAction {
    Read,
    Type {
        text: String,
        reading: u64,
        replace: Option<String>,
    },
}

impl ScreenAction {
    pub fn name(&self) -> &'static str {
        match self {
            Self::Read => "read",
            Self::Type { .. } => "type",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ScreenTold {
    Asked {
        id: u64,
        execution: String,
        action: ScreenAction,
    },
    Ended {
        execution: String,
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

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ScreenAnswer {
    Read(ScreenField),
    Typed(ScreenField),
    Refused { code: &'static str },
    Unsure,
}
