//! The tombstone a deleted conversation keeps, what a share of it lets its
//! holder do, and the tool calls a share's policy is asked about. Its
//! identity, its model and approval choice, and what a list says about it
//! are `nessa_protocol::conversation::domain`, shared with the device. What a
//! person's desktop window shows, which their agents may read, is a
//! [`WorkspaceWindow`]. A named place conversations live in, with the folder
//! their agents work in, is a [`Channel`].
mod channel;
mod channel_place;
mod cloud;
pub use cloud::Cloud;
mod conversation_deletion;
mod project_icon;
mod reply_style;
mod setting_level;
mod settings_scope;
mod share_access;
mod tool_call;
mod vm_lifetime;
mod window_action;
mod workspace_window;
pub use channel::{
    Channel, ChannelDefaults, ChannelFolder, ChannelId, ChannelName, ChannelNotes, ChannelParts,
    ChannelPath, ChannelRefusal, ChannelRequest, ChannelResources, DefaultCoordinator,
    COPY_CHUNK_BYTES, MAX_CHANNELS_PER_OWNER, MAX_CHANNEL_NAME_CHARS, MAX_CHANNEL_NOTES_BYTES,
    MAX_CHANNEL_PATH_BYTES, MAX_CHANNEL_REQUEST_ID_BYTES, MAX_CHANNEL_RESOURCES,
    MAX_CHANNEL_RESOURCE_BYTES, MAX_CHANNEL_TWINS, MAX_COPY_BYTES, MAX_TWIN_GATEWAY_BYTES,
};
pub use channel_place::{ChannelPlace, ChannelTwin, PlaceBox, TwinOf, MAX_PLACE_VERSION};
pub use conversation_deletion::{
    ConversationDeletion, DeletionContradiction, ProviderSessionErasure, ProviderSessionLink,
};
pub use share_access::{
    Capabilities, Capability, ShareAccess, ShareAccessError, ToolChoice, ToolPolicy,
    ToolPolicyError, ToolPreset, ToolRules,
};
pub use tool_call::{ToolCall, ToolSource};
pub use window_action::{OpenPlace, WindowAction, WindowActionSeverity, WindowSide, WindowView};
pub use workspace_window::{
    AppViewRef, PaneContent, PanePlace, WidgetRef, WindowArrangement, WindowColumn, WindowPane,
    WindowPanel, WindowRefusal, WindowShowing, WorkspaceWindow, MAX_PANEL_TABS,
};

pub use project_icon::{
    choose as choose_icon, find as find_icon, looks_like_picture, rank as rank_icon, walks_into,
    IconCandidate, MAX_ICON_DEPTH, MAX_ICON_ENTRIES, MAX_ICON_FILE_BYTES, MAX_ICON_ROOTS,
    MAX_ICON_TRIES,
};
pub use reply_style::{
    ReplyStyle, ReplyStyleSettings, RoleStyles, StyleRole, StyleText, MAX_REPLY_STYLE_BYTES,
};
pub use setting_level::{Setting, SettingLevel};
pub use settings_scope::SettingsScope;
pub use vm_lifetime::{RestCause, VmLifetime, VmLifetimeSettings};
