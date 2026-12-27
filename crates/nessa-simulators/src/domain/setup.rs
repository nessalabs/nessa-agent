#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum Missing {
    Mac,
    Silicon,
    Macos,
    Xcode,
    XcodeOpened,
    System,
    Phone,
    Node,
    Helper,
}

impl Missing {
    pub fn has_simulators(self) -> bool {
        self > Self::Phone
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Part {
    System,
    Phone,
    Helper,
}

impl Part {
    pub const fn missing(self) -> Missing {
        match self {
            Self::System => Missing::System,
            Self::Phone => Missing::Phone,
            Self::Helper => Missing::Helper,
        }
    }

    pub fn is_there(self, missing: Option<Missing>) -> bool {
        missing.is_none_or(|missing| missing > self.missing())
    }

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::System => "system",
            Self::Phone => "phone",
            Self::Helper => "helper",
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Install {
    Running { part: Part, percent: Option<u8> },
    Failed { part: Part, reason: String },
    Unrecorded { part: Part },
}

impl Install {
    pub(super) fn is_told(&self, missing: Option<Missing>) -> bool {
        match self {
            Self::Running { .. } | Self::Unrecorded { .. } => true,
            Self::Failed { part, .. } => missing == Some(part.missing()),
        }
    }
}
