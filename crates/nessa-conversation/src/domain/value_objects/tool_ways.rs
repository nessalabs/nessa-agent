use super::settings_scope::SettingsScope;
use nessa_agent_domain::agent_execution::prompts::ViewId;
use nessa_conversation_core::project_tools::{may_ask, may_be_suggested};
pub use nessa_conversation_core::project_tools::{
    ProjectTool, SuggestionStands, ToolWay, ToolWays,
};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ToolSuggestion {
    pub view: ViewId,
    pub tools: Vec<ProjectTool>,
    pub stands: SuggestionStands,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StoredTools {
    pub usual: ToolWays,
    pub channel: ToolWays,
    pub suggests: bool,
    pub suggestion: Option<ToolSuggestion>,
}
impl Default for StoredTools {
    fn default() -> Self {
        Self {
            usual: ToolWays::default(),
            channel: ToolWays::default(),
            suggests: true,
            suggestion: None,
        }
    }
}
impl StoredTools {
    pub fn way(&self, tool: ProjectTool) -> ToolWay {
        crate::settings::resolve_inherited(
            ToolWay::default(),
            [self.usual.get(tool), self.channel.get(tool)],
        )
    }
    pub fn may_ask(&self) -> bool {
        may_ask(self.suggestion.as_ref().map(|asked| asked.stands))
    }
    pub fn to_suggest(&self) -> Vec<ProjectTool> {
        if !self.suggests || !self.may_ask() {
            return Vec::new();
        }
        ProjectTool::ALL
            .into_iter()
            .filter(|tool| may_be_suggested(self.way(*tool)))
            .collect()
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ToolSettings {
    pub scope: SettingsScope,
    pub stored: StoredTools,
}
