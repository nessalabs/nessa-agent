#![allow(clippy::enum_variant_names)]
use nessa_product_values::shapes::{ArtifactId, FollowId, FollowPlace, ReferenceKind};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum ReferenceErrorCode {
    #[serde(rename = "not_found")]
    NotFound,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct WindowShowParams {
    pub kind: ReferenceKind,
    pub session_id: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct WindowShowResult {
    pub kind: ReferenceKind,
    pub session_id: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct GatewaySetAutoContinueParams {
    pub request_id: String,
    pub enabled: bool,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct GatewaySetAutoContinueResult {
    pub request_id: String,
    pub enabled: bool,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct FollowsStopParams {
    pub follow_id: FollowId,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct FollowsChanged {
    pub follow_id: FollowId,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub place: Option<FollowPlace>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub whole: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub more: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub change: Option<serde_json::Value>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct FollowRefusal {
    pub code: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub details: Option<serde_json::Value>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct FollowsEnded {
    pub follow_id: FollowId,
    pub again: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub refusal: Option<FollowRefusal>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct GatewayGetActivityResult {
    pub busy: bool,
    pub running_sessions: u64,
    pub background_commands: u64,
    pub app_calls: u64,
    pub open_terminals: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct GatewayDrainResult {
    pub drained: bool,
    pub activity: GatewayGetActivityResult,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ServerHealthResult {
    pub ok: bool,
    pub runtime_status: GatewayRuntimeStatus,
    pub uptime_ms: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub webhook: Option<WebhookStatus>,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum GatewayRuntimeStatus {
    #[serde(rename = "ready")]
    Ready,
    #[serde(rename = "starting")]
    Starting,
    #[serde(rename = "unavailable")]
    Unavailable,
    #[serde(rename = "error")]
    Error,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct WebhookStatus {
    pub pending_outcome: WebhookPendingOutcome,
    pub native_mutations: WebhookNativeMutations,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_refusal: Option<WebhookRefusal>,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum WebhookPendingOutcome {
    #[serde(rename = "none")]
    None,
    #[serde(rename = "unposted")]
    Unposted,
    #[serde(rename = "response")]
    Response,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum WebhookNativeMutations {
    #[serde(rename = "available")]
    Available,
    #[serde(rename = "temporarily-unavailable")]
    TemporarilyUnavailable,
    #[serde(rename = "stopped")]
    Stopped,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum WebhookRefusal {
    #[serde(rename = "preparation-busy")]
    PreparationBusy,
    #[serde(rename = "preparation-unavailable")]
    PreparationUnavailable,
    #[serde(rename = "preparation-timed-out")]
    PreparationTimedOut,
    #[serde(rename = "destination-refused")]
    DestinationRefused,
    #[serde(rename = "admission-unavailable")]
    AdmissionUnavailable,
    #[serde(rename = "source-unavailable")]
    SourceUnavailable,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PreviewOpenResult {
    pub ticket: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct GatewayGetReachResult {
    #[serde(deserialize_with = "Option::deserialize")]
    pub tunnel: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub relay: Option<String>,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum WorkspaceArrangement {
    #[serde(rename = "columns")]
    Columns,
    #[serde(rename = "sidebar")]
    Sidebar,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum WorkspaceShowing {
    #[serde(rename = "panes")]
    Panes,
    #[serde(rename = "agents")]
    Agents,
    #[serde(rename = "widget")]
    Widget,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct WorkspaceWidget {
    pub plugin: String,
    pub id: String,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum WorkspacePaneKind {
    #[serde(rename = "session")]
    Session,
    #[serde(rename = "draft")]
    Draft,
    #[serde(rename = "widget")]
    Widget,
    #[serde(rename = "terminal")]
    Terminal,
    #[serde(rename = "plugin")]
    Plugin,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct WorkspacePluginView {
    pub plugin_id: String,
    pub view: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct WorkspacePaneItem {
    pub kind: WorkspacePaneKind,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub session_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub widget: Option<WorkspaceWidget>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub plugin: Option<WorkspacePluginView>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct WorkspacePane {
    pub height_percent: u64,
    pub focused: bool,
    pub item: WorkspacePaneItem,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct WorkspaceColumn {
    pub width_percent: u64,
    pub panes: Vec<WorkspacePane>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct WorkspacePanel {
    pub open: bool,
    pub tabs: Vec<WorkspaceWidget>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub front: Option<WorkspaceWidget>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct WorkspaceWindow {
    pub arrangement: WorkspaceArrangement,
    pub sidebar: bool,
    pub session_list: bool,
    pub showing: WorkspaceShowing,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub widget: Option<WorkspaceWidget>,
    pub panel: WorkspacePanel,
    pub columns: Vec<WorkspaceColumn>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct WindowPublishParams {
    pub window_id: String,
    pub revision: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub window: Option<WorkspaceWindow>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct WindowPublishResult {
    pub revision: u64,
    pub applied: bool,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum WorkspaceActionKind {
    #[serde(rename = "sidebar")]
    Sidebar,
    #[serde(rename = "session_list")]
    SessionList,
    #[serde(rename = "panel")]
    Panel,
    #[serde(rename = "panel_tab")]
    PanelTab,
    #[serde(rename = "show")]
    Show,
    #[serde(rename = "open_session")]
    OpenSession,
    #[serde(rename = "focus_pane")]
    FocusPane,
    #[serde(rename = "close_pane")]
    ClosePane,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum WorkspaceArrangeKind {
    #[serde(rename = "sidebar")]
    Sidebar,
    #[serde(rename = "session_list")]
    SessionList,
    #[serde(rename = "panel")]
    Panel,
    #[serde(rename = "panel_tab")]
    PanelTab,
    #[serde(rename = "show")]
    Show,
    #[serde(rename = "open_session")]
    OpenSession,
    #[serde(rename = "focus_pane")]
    FocusPane,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum WorkspaceView {
    #[serde(rename = "panes")]
    Panes,
    #[serde(rename = "agents")]
    Agents,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum WorkspaceOpenPlace {
    #[serde(rename = "beside")]
    Beside,
    #[serde(rename = "right")]
    Right,
    #[serde(rename = "below")]
    Below,
    #[serde(rename = "here")]
    Here,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct WorkspaceAction {
    pub kind: WorkspaceActionKind,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub open: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub view: Option<WorkspaceView>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub widget: Option<WorkspaceWidget>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub session_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub place: Option<WorkspaceOpenPlace>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct WorkspaceArrangeAction {
    pub kind: WorkspaceArrangeKind,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub open: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub view: Option<WorkspaceView>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub widget: Option<WorkspaceWidget>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub session_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub place: Option<WorkspaceOpenPlace>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct WindowAsk {
    pub window_id: String,
    pub command_id: u64,
    pub action: WorkspaceAction,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum WorkspaceAnswerOutcome {
    #[serde(rename = "applied")]
    Applied,
    #[serde(rename = "unchanged")]
    Unchanged,
    #[serde(rename = "refused")]
    Refused,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum WorkspaceCommandRefusal {
    #[serde(rename = "session_not_listed")]
    SessionNotListed,
    #[serde(rename = "not_on_screen")]
    NotOnScreen,
    #[serde(rename = "tab_not_found")]
    TabNotFound,
    #[serde(rename = "no_session_list")]
    NoSessionList,
    #[serde(rename = "no_session_focused")]
    NoSessionFocused,
    #[serde(rename = "no_room")]
    NoRoom,
    #[serde(rename = "covered")]
    Covered,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct WindowAnswerParams {
    pub window_id: String,
    pub command_id: u64,
    pub outcome: WorkspaceAnswerOutcome,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub revision: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub code: Option<WorkspaceCommandRefusal>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct WindowAnswerResult {
    pub settled: bool,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct WorkspaceOpenWindow {
    pub window_id: String,
    pub revision: u64,
    pub window: WorkspaceWindow,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct WorkspaceReadResult {
    pub windows: Vec<WorkspaceOpenWindow>,
    pub complete: bool,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct WindowArrangeParams {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub window_id: Option<String>,
    pub action: WorkspaceArrangeAction,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct WindowClosePaneParams {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub window_id: Option<String>,
    pub session_id: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct WorkspaceControlResult {
    pub window_id: String,
    pub revision: u64,
    pub changed: bool,
}
pub type TerminalId = String;
pub type TerminalViewId = String;
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TerminalsOpenParams {
    pub request_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub project_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub session_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub command: Option<String>,
    pub cols: u64,
    pub rows: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TerminalSummary {
    pub terminal_id: TerminalId,
    pub title: String,
    pub kind: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub project_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub session_id: Option<String>,
    pub of_request_id: String,
    pub folder: String,
    pub shell: String,
    pub runs_on: String,
    pub started_at_ms: u64,
    pub state: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub exit_status: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ended_at_ms: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub program_status: Option<TerminalProgramStatus>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub resume_command: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub resumed_at_ms: Option<u64>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TerminalProgramStatus {
    pub state: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kind: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub progress: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub app: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub msg: Option<String>,
    pub updated_at_ms: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TerminalsOpenResult {
    pub terminal: TerminalSummary,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TerminalsListResult {
    pub items: Vec<TerminalSummary>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BrowserAgentChanged {
    pub tab: String,
    pub active: bool,
    pub reset: bool,
    pub tabs: Vec<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TerminalListed {
    pub terminals: Vec<TerminalSummary>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TerminalViewParams {
    pub terminal_id: TerminalId,
    pub view_id: TerminalViewId,
    pub cols: u64,
    pub rows: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TerminalsDetachParams {
    pub terminal_id: TerminalId,
    pub view_id: TerminalViewId,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TerminalsWriteParams {
    pub terminal_id: TerminalId,
    pub data: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TerminalsGetHistoryParams {
    pub terminal_id: TerminalId,
    pub view_id: TerminalViewId,
    pub start: u64,
    pub count: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TerminalsGetTextParams {
    pub terminal_id: TerminalId,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub start: Option<u64>,
    pub count: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TerminalsGetTextResult {
    pub start: u64,
    pub lines: Vec<String>,
    pub total: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TerminalsCloseParams {
    pub terminal_id: TerminalId,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TerminalsRenameParams {
    pub terminal_id: TerminalId,
    pub title: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TerminalResumeRule {
    pub program: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub folder: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub args: Option<Vec<String>>,
    pub action: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TerminalsSetResumeSettingsParams {
    pub enabled: bool,
    pub rules: Vec<TerminalResumeRule>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TerminalSavedProgram {
    pub terminal_id: TerminalId,
    pub title: String,
    pub command: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub folder: Option<String>,
    pub saved_at_ms: u64,
    pub comes_back: bool,
    pub open: bool,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum WindowErrorCode {
    #[serde(rename = "session_not_found")]
    SessionNotFound,
    #[serde(rename = "window_unavailable")]
    WindowUnavailable,
    #[serde(rename = "window_busy")]
    WindowBusy,
    #[serde(rename = "window_not_answering")]
    WindowNotAnswering,
    #[serde(rename = "audit_unavailable")]
    AuditUnavailable,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum PreviewErrorCode {
    #[serde(rename = "preview_unavailable")]
    PreviewUnavailable,
    #[serde(rename = "preview_service_unavailable")]
    PreviewServiceUnavailable,
    #[serde(rename = "preview_limit")]
    PreviewLimit,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum TerminalErrorCode {
    #[serde(rename = "invalid_request")]
    InvalidRequest,
    #[serde(rename = "unavailable")]
    Unavailable,
    #[serde(rename = "project_not_found")]
    ProjectNotFound,
    #[serde(rename = "session_not_found")]
    SessionNotFound,
    #[serde(rename = "terminal_folder_missing")]
    TerminalFolderMissing,
    #[serde(rename = "terminal_limit_reached")]
    TerminalLimitReached,
    #[serde(rename = "terminal_start_failed")]
    TerminalStartFailed,
    #[serde(rename = "terminal_not_found")]
    TerminalNotFound,
    #[serde(rename = "terminal_closing")]
    TerminalClosing,
    #[serde(rename = "terminal_resume_unavailable")]
    TerminalResumeUnavailable,
    #[serde(rename = "terminal_resume_rule_limit_reached")]
    TerminalResumeRuleLimitReached,
    #[serde(rename = "terminal_resume_rule_invalid")]
    TerminalResumeRuleInvalid,
}
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TerminalResumeRuleDetails {
    pub field: TerminalResumeRulePart,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum TerminalResumeRulePart {
    #[serde(rename = "program")]
    Program,
    #[serde(rename = "folder")]
    Folder,
    #[serde(rename = "args")]
    Args,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TerminalResumeState {
    pub settings: TerminalsSetResumeSettingsParams,
    pub saved: Vec<TerminalSavedProgram>,
    pub more: bool,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TerminalsDeleteSavedParams {
    pub terminal_id: TerminalId,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TerminalOutput {
    pub terminal_id: TerminalId,
    pub view_id: TerminalViewId,
    pub message: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PreviewsOpenParams {
    pub session_id: String,
    pub port: u64,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum TabKind {
    #[serde(rename = "page")]
    Page,
    #[serde(rename = "session")]
    Session,
    #[serde(rename = "artifact")]
    Artifact,
    #[serde(rename = "view")]
    View,
    #[serde(rename = "browser")]
    Browser,
    #[serde(rename = "terminal")]
    Terminal,
    #[serde(rename = "artifacts")]
    Artifacts,
    #[serde(rename = "sessions")]
    Sessions,
    #[serde(rename = "newSession")]
    NewSession,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct WindowOpenTabParams {
    pub kind: TabKind,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub session_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub artifact_id: Option<ArtifactId>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub at: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct WindowOpenTabResult {
    pub opens: Vec<TabKind>,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum TabErrorCode {
    #[serde(rename = "invalid_request")]
    InvalidRequest,
    #[serde(rename = "plugin_tabs_off")]
    PluginTabsOff,
    #[serde(rename = "plugin_tab_not_its_own")]
    PluginTabNotItsOwn,
    #[serde(rename = "not_allowed")]
    NotAllowed,
    #[serde(rename = "busy")]
    Busy,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum LocalPageErrorCode {
    #[serde(rename = "project_not_found")]
    ProjectNotFound,
    #[serde(rename = "local_page_unreachable")]
    LocalPageUnreachable,
    #[serde(rename = "local_page_timeout")]
    LocalPageTimeout,
    #[serde(rename = "local_page_port_refused")]
    LocalPagePortRefused,
    #[serde(rename = "local_page_answer_gone")]
    LocalPageAnswerGone,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum LocalPageMethod {
    #[serde(rename = "GET")]
    GET,
    #[serde(rename = "HEAD")]
    HEAD,
    #[serde(rename = "POST")]
    POST,
    #[serde(rename = "PUT")]
    PUT,
    #[serde(rename = "PATCH")]
    PATCH,
    #[serde(rename = "DELETE")]
    DELETE,
    #[serde(rename = "OPTIONS")]
    OPTIONS,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct LocalPageHeader {
    pub name: String,
    pub value: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct LocalPagesRequestParams {
    pub request_id: String,
    pub project_id: String,
    pub port: u64,
    pub method: LocalPageMethod,
    pub path: String,
    pub headers: Vec<LocalPageHeader>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub body: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct LocalPagesRequestResult {
    pub status: u64,
    pub headers: Vec<LocalPageHeader>,
    pub size: u64,
    pub truncated: bool,
    pub body: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub answer_id: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct LocalPagesReadParams {
    pub answer_id: String,
    pub offset: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct LocalPagesReadResult {
    pub body: String,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum BrowserPageErrorCode {
    #[serde(rename = "project_not_found")]
    ProjectNotFound,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BrowserOpenTab {
    pub project_id: String,
    pub page_id: String,
    pub title: String,
    pub address: String,
    pub visited_at_ms: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BrowserVisitedPage {
    pub page_id: String,
    pub title: String,
    pub address: String,
    pub visited_at_ms: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct WindowPublishBrowserPagesParams {
    pub request_id: String,
    pub window_id: String,
    pub revision: u64,
    pub tabs: Vec<BrowserOpenTab>,
    pub visits: Vec<BrowserVisitedPage>,
    pub complete: bool,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BrowserPagesListParams {
    pub project_id: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BrowserPage {
    pub page_id: String,
    pub title: String,
    pub address: String,
    pub open: bool,
    pub visited_at_ms: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BrowserPagesListResult {
    pub items: Vec<BrowserPage>,
    pub complete: bool,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BookmarkItem {
    pub item_id: String,
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub folder_id: Option<String>,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum BookmarkErrorCode {
    #[serde(rename = "bookmark_not_found")]
    BookmarkNotFound,
    #[serde(rename = "bookmark_folder_not_found")]
    BookmarkFolderNotFound,
    #[serde(rename = "bookmark_place_gone")]
    BookmarkPlaceGone,
    #[serde(rename = "bookmark_inside_itself")]
    BookmarkInsideItself,
    #[serde(rename = "bookmark_too_deep")]
    BookmarkTooDeep,
    #[serde(rename = "bookmark_id_taken")]
    BookmarkIdTaken,
    #[serde(rename = "bookmarks_full")]
    BookmarksFull,
    #[serde(rename = "bookmark_folders_full")]
    BookmarkFoldersFull,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BookmarksListParams {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub after: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BookmarksListResult {
    pub revision: u64,
    pub items: Vec<BookmarkItem>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub next: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BookmarksFollowParams {
    pub follow_id: FollowId,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BookmarksFollowed {
    pub revision: u64,
    pub items: Vec<BookmarkItem>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BookmarkStep {
    pub kind: BookmarkStepKind,
    pub item_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub folder_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub before_id: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BookmarksChangeParams {
    pub request_id: String,
    pub steps: Vec<BookmarkStep>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub if_revision: Option<u64>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BookmarkHeld {
    pub item_id: String,
    pub kept_id: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BookmarksChangeResult {
    pub revision: u64,
    pub held: Vec<BookmarkHeld>,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum BookmarkStepKind {
    #[serde(rename = "add")]
    Add,
    #[serde(rename = "rename")]
    Rename,
    #[serde(rename = "move")]
    Move,
    #[serde(rename = "delete")]
    Delete,
}
