#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SettingLevel {
    AgentChanges,
    AgentFills,
    OwnerTypes,
    RaisesAccess,
}

impl SettingLevel {
    pub const ALL: [Self; 4] = [
        Self::AgentChanges,
        Self::AgentFills,
        Self::OwnerTypes,
        Self::RaisesAccess,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::AgentChanges => "agent_changes",
            Self::AgentFills => "agent_fills",
            Self::OwnerTypes => "owner_types",
            Self::RaisesAccess => "raises_access",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Setting {
    ReplyStyle,
    StepAgents,
    Model,
    UsageLimitAutoContinue,
    McpServers,
    ChannelCoordinator,
    OwnBranches,
    ToolWays,
    ChannelPlacement,
    Devices,
    CloudRuntime,
    VoiceKey,
    GitHub,
    Credentials,
    McpSignIn,
    Access,
    PermissionRules,
    AppTrust,
    Shares,
    Linking,
    AgentHooks,
}

impl Setting {
    pub const ALL: [Self; 21] = [
        Self::ReplyStyle,
        Self::StepAgents,
        Self::Model,
        Self::UsageLimitAutoContinue,
        Self::McpServers,
        Self::ChannelCoordinator,
        Self::OwnBranches,
        Self::ToolWays,
        Self::ChannelPlacement,
        Self::Devices,
        Self::CloudRuntime,
        Self::VoiceKey,
        Self::GitHub,
        Self::Credentials,
        Self::McpSignIn,
        Self::Access,
        Self::PermissionRules,
        Self::AppTrust,
        Self::Shares,
        Self::Linking,
        Self::AgentHooks,
    ];

    pub fn level(self) -> SettingLevel {
        match self {
            Self::ReplyStyle | Self::StepAgents | Self::Model | Self::UsageLimitAutoContinue => {
                SettingLevel::AgentChanges
            }
            Self::McpServers
            | Self::ChannelCoordinator
            | Self::OwnBranches
            | Self::ToolWays
            | Self::ChannelPlacement
            | Self::Devices
            | Self::CloudRuntime => SettingLevel::AgentFills,
            Self::VoiceKey | Self::GitHub | Self::Credentials | Self::McpSignIn => {
                SettingLevel::OwnerTypes
            }
            Self::Access
            | Self::PermissionRules
            | Self::AppTrust
            | Self::Shares
            | Self::Linking
            | Self::AgentHooks => SettingLevel::RaisesAccess,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::ReplyStyle => "reply_style",
            Self::StepAgents => "step_agents",
            Self::ToolWays => "tool_ways",
            Self::Model => "model",
            Self::UsageLimitAutoContinue => "usage_limit_auto_continue",
            Self::McpServers => "mcp_servers",
            Self::ChannelCoordinator => "channel_coordinator",
            Self::OwnBranches => "own_branches",
            Self::ChannelPlacement => "channel_placement",
            Self::Devices => "devices",
            Self::CloudRuntime => "cloud_runtime",
            Self::VoiceKey => "voice_key",
            Self::GitHub => "github",
            Self::Credentials => "credentials",
            Self::McpSignIn => "mcp_sign_in",
            Self::Access => "access",
            Self::PermissionRules => "permission_rules",
            Self::AppTrust => "app_trust",
            Self::Shares => "shares",
            Self::Linking => "linking",
            Self::AgentHooks => "agent_hooks",
        }
    }
}
