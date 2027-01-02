mod background_task;
mod browser_bridge;
pub use background_task::{
    BackgroundCommand, BackgroundTaskId, TaskCause, TaskDelivery, TaskInitiator, TaskInputError,
    TaskLifecycle, TaskOutcome, TaskPlace, TaskStop, TaskTransitionError,
};
mod entities;
mod profile_id;
mod receiver;
mod scheduled_message;
mod value_objects;
pub mod voice_reading;
pub use browser_bridge::{
    AgentAccess, AnswerRefusal, BrowserBridgeGrant, BrowserBridgeRecord, BrowserTool, ChatAccess,
    GrantBasis, GrantInitiator, Site,
};
pub use entities::{Conversation, ConversationRefusal, ConversationRole, Creation};
pub use profile_id::ProfileId;
pub use receiver::{
    PairedReceiver, ReceiverBinding, ReceiverInitiator, ReceiverIntent, ReceiverTransition,
    ReceiverTransitionError,
};
pub use scheduled_message::{
    observed_limit_index, plan_continuation, ContinuationCause, ContinuationPlan, InvocationLimit,
    ObservedUsageLimit, OpenContinuation,
};
pub use value_objects::{
    choose_icon, find_icon, looks_like_picture, one_name, own_server, rank_icon, runs_on_its_own,
    said_by_one_name, server_and_tool, startable, told_lent_tools, walks_into, BranchWords,
    CallFacts, CallKind, CallReach, Capabilities, Capability, Channel, ChannelDefaults,
    ChannelFolder, ChannelId, ChannelName, ChannelNotes, ChannelParts, ChannelPath, ChannelPlace,
    ChannelRefusal, ChannelRequest, ChannelResources, ChannelSwitch, ChannelTwin, ChatDatabase,
    ChatDatabases, ChatSetup, Cloud, ConversationDeletion, DatabaseSetBack, DeletionContradiction,
    IconCandidate, MissingDatabase, PlaceBox, ProjectTool, ProviderSessionErasure,
    ProviderSessionLink, ReplyStyle, ReplyStyleSettings, RoleStyles, RuleReach, Setting,
    SettingLevel, SettingsScope, SetupStands, SetupTrouble, ShareAccess, ShareAccessError,
    StartableAgent, StartableModel, StepAgent, StepAgents, StepPick, StepPicks, StoredTools,
    StyleRole, StyleText, SuggestionStands, ToolCall, ToolChoice, ToolPolicy, ToolPolicyError,
    ToolPreset, ToolRules, ToolSettings, ToolSource, ToolSuggestion, ToolWay, ToolWays, TwinOf,
    VmLifetime, VmLifetimeSettings, COPY_CHUNK_BYTES, MAX_CHANNELS_PER_OWNER,
    MAX_CHANNEL_NAME_CHARS, MAX_CHANNEL_NOTES_BYTES, MAX_CHANNEL_PATH_BYTES,
    MAX_CHANNEL_REQUEST_ID_BYTES, MAX_CHANNEL_RESOURCES, MAX_CHANNEL_RESOURCE_BYTES,
    MAX_CHANNEL_TWINS, MAX_COPY_BYTES, MAX_ICON_DEPTH, MAX_ICON_ENTRIES, MAX_ICON_FILE_BYTES,
    MAX_ICON_ROOTS, MAX_ICON_TRIES, MAX_LENT_TOOLS_TOLD, MAX_PLACE_VERSION, MAX_REPLY_STYLE_BYTES,
    MAX_TARGET_BYTES, MAX_TOOL_BYTES, MAX_TWIN_GATEWAY_BYTES, NOTHING_LENT, WAIT_FOR_SETUP,
    WEB_SEARCH,
};

#[cfg(test)]
#[path = "../../tests/conversation/domain.rs"]
mod tests;

mod directory_grants;
pub use directory_grants::*;
