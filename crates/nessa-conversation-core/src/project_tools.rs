//! How the tools beside a chat show, and when an agent may suggest them.

/// A page Nessa can put beside a chat.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[cfg_attr(kani, derive(kani::Arbitrary))]
pub enum ProjectTool {
    /// The servers of the chat, with their logs.
    Services,
    /// The keys the chat may use.
    Keys,
    /// The tables of the project's databases.
    Database,
    /// The requests of the project, to try.
    Api,
}

impl ProjectTool {
    /// Every tool, in the order they are shown.
    pub const ALL: [Self; 4] = [Self::Services, Self::Keys, Self::Database, Self::Api];

    /// The tool's name in a request, a record and a stored row.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Services => "services",
            Self::Keys => "keys",
            Self::Database => "database",
            Self::Api => "api",
        }
    }

    /// The tool `value` names.
    #[must_use]
    pub fn parse(value: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|tool| tool.as_str() == value)
    }
}

/// When a tool shows.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
#[cfg_attr(kani, derive(kani::Arbitrary))]
pub enum ToolWay {
    /// When Nessa finds something for it.
    #[default]
    Helps,
    /// Also when there is nothing to show yet.
    Always,
    /// Never.
    Off,
}

impl ToolWay {
    /// Every way, in the order they are offered.
    pub const ALL: [Self; 3] = [Self::Helps, Self::Always, Self::Off];

    /// The way's name in a request, a record and a stored row.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Helps => "helps",
            Self::Always => "always",
            Self::Off => "off",
        }
    }

    /// The way `value` names.
    #[must_use]
    pub fn parse(value: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|way| way.as_str() == value)
    }
}

/// What a person chose at one level, for each tool. Nothing chosen follows the
/// level above.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
#[cfg_attr(kani, derive(kani::Arbitrary))]
pub struct ToolWays {
    services: Option<ToolWay>,
    keys: Option<ToolWay>,
    database: Option<ToolWay>,
    api: Option<ToolWay>,
}

impl ToolWays {
    /// What was chosen for `tool`.
    #[must_use]
    pub const fn get(&self, tool: ProjectTool) -> Option<ToolWay> {
        match tool {
            ProjectTool::Services => self.services,
            ProjectTool::Keys => self.keys,
            ProjectTool::Database => self.database,
            ProjectTool::Api => self.api,
        }
    }

    /// The same choices, with `way` for `tool`.
    #[must_use]
    pub const fn with(mut self, tool: ProjectTool, way: Option<ToolWay>) -> Self {
        match tool {
            ProjectTool::Services => self.services = way,
            ProjectTool::Keys => self.keys = way,
            ProjectTool::Database => self.database = way,
            ProjectTool::Api => self.api = way,
        }
        self
    }
}

/// Where a project's one suggestion stands.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[cfg_attr(kani, derive(kani::Arbitrary))]
pub enum SuggestionStands {
    /// Its card is being put in the chat.
    Showing,
    /// Its card is in the chat and waits for an answer.
    Open,
    /// The person added some of its tools.
    Added,
    /// The person wanted none.
    NotNow,
}

impl SuggestionStands {
    /// Every standing.
    pub const ALL: [Self; 4] = [Self::Showing, Self::Open, Self::Added, Self::NotNow];

    /// The standing's name in a stored row.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Showing => "showing",
            Self::Open => "open",
            Self::Added => "added",
            Self::NotNow => "not_now",
        }
    }

    /// The standing `value` names.
    #[must_use]
    pub fn parse(value: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|stands| stands.as_str() == value)
    }

    /// Whether the person can still answer its card.
    #[must_use]
    pub const fn waits(self) -> bool {
        matches!(self, Self::Showing | Self::Open)
    }
}

/// Whether a project can be asked now. One that says `Showing` while nobody
/// is showing it was left by a gateway that stopped.
#[must_use]
pub const fn may_ask(stands: Option<SuggestionStands>) -> bool {
    matches!(stands, None | Some(SuggestionStands::Showing))
}

/// Whether an agent may suggest a tool that shows this way.
#[must_use]
pub const fn may_be_suggested(way: ToolWay) -> bool {
    matches!(way, ToolWay::Helps)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_choice_changes_one_tool() {
        for tool in ProjectTool::ALL {
            assert_eq!(ProjectTool::parse(tool.as_str()), Some(tool));
            for way in ToolWay::ALL {
                assert_eq!(ToolWay::parse(way.as_str()), Some(way));
                let chosen = ToolWays::default().with(tool, Some(way));
                for other in ProjectTool::ALL {
                    assert_eq!(chosen.get(other), (other == tool).then_some(way));
                }
                assert_eq!(chosen.with(tool, None), ToolWays::default());
            }
        }
    }

    #[test]
    fn a_project_is_asked_until_a_card_was_shown() {
        assert!(may_ask(None));
        let asked = SuggestionStands::ALL.map(|stands| may_ask(Some(stands)));
        assert_eq!(asked, [true, false, false, false]);
        let waits = SuggestionStands::ALL.map(SuggestionStands::waits);
        assert_eq!(waits, [true, true, false, false]);
        for stands in SuggestionStands::ALL {
            assert_eq!(SuggestionStands::parse(stands.as_str()), Some(stands));
        }
        let suggested = ToolWay::ALL.map(may_be_suggested);
        assert_eq!(suggested, [true, false, false]);
    }
}
