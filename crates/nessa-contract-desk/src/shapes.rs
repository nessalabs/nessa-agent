#![allow(clippy::enum_variant_names)]
use nessa_product_values::shapes::{ArtifactId, FollowId, FollowPlace, ReferenceKind};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum ReferenceErrorCode {
    #[serde(rename = "not_found")]
    NotFound,
}
impl ReferenceErrorCode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::NotFound => "not_found",
        }
    }
}
impl nessa_product_values::ErrorCode for ReferenceErrorCode {
    fn code(&self) -> &'static str {
        self.as_str()
    }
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
impl GatewayRuntimeStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Ready => "ready",
            Self::Starting => "starting",
            Self::Unavailable => "unavailable",
            Self::Error => "error",
        }
    }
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
impl WebhookPendingOutcome {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::None => "none",
            Self::Unposted => "unposted",
            Self::Response => "response",
        }
    }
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
impl WebhookNativeMutations {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Available => "available",
            Self::TemporarilyUnavailable => "temporarily-unavailable",
            Self::Stopped => "stopped",
        }
    }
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
impl WebhookRefusal {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::PreparationBusy => "preparation-busy",
            Self::PreparationUnavailable => "preparation-unavailable",
            Self::PreparationTimedOut => "preparation-timed-out",
            Self::DestinationRefused => "destination-refused",
            Self::AdmissionUnavailable => "admission-unavailable",
            Self::SourceUnavailable => "source-unavailable",
        }
    }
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
impl WorkspaceArrangement {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Columns => "columns",
            Self::Sidebar => "sidebar",
        }
    }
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
impl WorkspaceShowing {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Panes => "panes",
            Self::Agents => "agents",
            Self::Widget => "widget",
        }
    }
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
impl WorkspacePaneKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Session => "session",
            Self::Draft => "draft",
            Self::Widget => "widget",
            Self::Terminal => "terminal",
            Self::Plugin => "plugin",
        }
    }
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
impl WorkspaceActionKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Sidebar => "sidebar",
            Self::SessionList => "session_list",
            Self::Panel => "panel",
            Self::PanelTab => "panel_tab",
            Self::Show => "show",
            Self::OpenSession => "open_session",
            Self::FocusPane => "focus_pane",
            Self::ClosePane => "close_pane",
        }
    }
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
impl WorkspaceArrangeKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Sidebar => "sidebar",
            Self::SessionList => "session_list",
            Self::Panel => "panel",
            Self::PanelTab => "panel_tab",
            Self::Show => "show",
            Self::OpenSession => "open_session",
            Self::FocusPane => "focus_pane",
        }
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum WorkspaceView {
    #[serde(rename = "panes")]
    Panes,
    #[serde(rename = "agents")]
    Agents,
}
impl WorkspaceView {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Panes => "panes",
            Self::Agents => "agents",
        }
    }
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
impl WorkspaceOpenPlace {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Beside => "beside",
            Self::Right => "right",
            Self::Below => "below",
            Self::Here => "here",
        }
    }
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
impl WorkspaceAnswerOutcome {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Applied => "applied",
            Self::Unchanged => "unchanged",
            Self::Refused => "refused",
        }
    }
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
impl WorkspaceCommandRefusal {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::SessionNotListed => "session_not_listed",
            Self::NotOnScreen => "not_on_screen",
            Self::TabNotFound => "tab_not_found",
            Self::NoSessionList => "no_session_list",
            Self::NoSessionFocused => "no_session_focused",
            Self::NoRoom => "no_room",
            Self::Covered => "covered",
        }
    }
}
impl nessa_product_values::ErrorCode for WorkspaceCommandRefusal {
    fn code(&self) -> &'static str {
        self.as_str()
    }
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
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum ScreenActionKind {
    #[serde(rename = "read")]
    Read,
    #[serde(rename = "type")]
    Type,
    #[serde(rename = "show")]
    Show,
    #[serde(rename = "click")]
    Click,
    #[serde(rename = "look")]
    Look,
}
impl ScreenActionKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Read => "read",
            Self::Type => "type",
            Self::Show => "show",
            Self::Click => "click",
            Self::Look => "look",
        }
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum ScreenClickKind {
    #[serde(rename = "asked")]
    Asked,
    #[serde(rename = "unsure")]
    Unsure,
    #[serde(rename = "changes")]
    Changes,
}
impl ScreenClickKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Asked => "asked",
            Self::Unsure => "unsure",
            Self::Changes => "changes",
        }
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum ScreenClickBy {
    #[serde(rename = "nessa")]
    Nessa,
    #[serde(rename = "time")]
    Time,
    #[serde(rename = "person")]
    Person,
}
impl ScreenClickBy {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Nessa => "nessa",
            Self::Time => "time",
            Self::Person => "person",
        }
    }
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ScreenClicked {
    pub name: String,
    pub kind: ScreenClickKind,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub by: Option<ScreenClickBy>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ScreenAction {
    pub kind: ScreenActionKind,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reading: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub replace: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub at: Option<ScreenSpot>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub copy: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub marks: Option<Vec<ScreenMark>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub drawing: Option<ScreenDrawing>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub trips: Option<ScreenTrips>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reply: Option<ScreenReply>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub click_kind: Option<ScreenClickKind>,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum LineLetters {
    #[serde(rename = "white")]
    White,
    #[serde(rename = "black")]
    Black,
}
impl LineLetters {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::White => "white",
            Self::Black => "black",
        }
    }
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TripRow {
    pub line: String,
    pub color: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub letters: Option<LineLetters>,
    pub text: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub time: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ScreenTrips {
    pub title: String,
    pub rows: Vec<TripRow>,
    pub source: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ScreenReply {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tried: Option<bool>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ScreenSpot {
    pub x: u64,
    pub y: u64,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum ScreenMarkKind {
    #[serde(rename = "circle")]
    Circle,
    #[serde(rename = "box")]
    Box,
    #[serde(rename = "underline")]
    Underline,
    #[serde(rename = "arrow")]
    Arrow,
    #[serde(rename = "bracket")]
    Bracket,
}
impl ScreenMarkKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Circle => "circle",
            Self::Box => "box",
            Self::Underline => "underline",
            Self::Arrow => "arrow",
            Self::Bracket => "bracket",
        }
    }
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ScreenMark {
    pub kind: ScreenMarkKind,
    pub from: ScreenSpot,
    pub to: ScreenSpot,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum DrawnKind {
    #[serde(rename = "line")]
    Line,
    #[serde(rename = "arrow")]
    Arrow,
    #[serde(rename = "box")]
    Box,
    #[serde(rename = "circle")]
    Circle,
    #[serde(rename = "shape")]
    Shape,
    #[serde(rename = "word")]
    Word,
}
impl DrawnKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Line => "line",
            Self::Arrow => "arrow",
            Self::Box => "box",
            Self::Circle => "circle",
            Self::Shape => "shape",
            Self::Word => "word",
        }
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum DrawnColor {
    #[serde(rename = "ink")]
    Ink,
    #[serde(rename = "gray")]
    Gray,
    #[serde(rename = "white")]
    White,
    #[serde(rename = "blue")]
    Blue,
    #[serde(rename = "green")]
    Green,
    #[serde(rename = "yellow")]
    Yellow,
    #[serde(rename = "red")]
    Red,
    #[serde(rename = "brown")]
    Brown,
}
impl DrawnColor {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Ink => "ink",
            Self::Gray => "gray",
            Self::White => "white",
            Self::Blue => "blue",
            Self::Green => "green",
            Self::Yellow => "yellow",
            Self::Red => "red",
            Self::Brown => "brown",
        }
    }
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DrawnSpot {
    pub x: u64,
    pub y: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DrawnMove {
    pub names: Vec<String>,
    pub x: i64,
    pub y: i64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DrawnHeight {
    pub name: String,
    pub height: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DrawnPart {
    pub name: String,
    pub kind: DrawnKind,
    pub color: DrawnColor,
    pub points: Vec<DrawnSpot>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub word: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub filled: Option<bool>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DrawingStep {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hidden: Option<Vec<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub moved: Option<Vec<DrawnMove>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub heights: Option<Vec<DrawnHeight>>,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum GuessWay {
    #[serde(rename = "height")]
    Height,
    #[serde(rename = "across")]
    Across,
}
impl GuessWay {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Height => "height",
            Self::Across => "across",
        }
    }
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DrawnGuess {
    pub way: GuessWay,
    pub answer: u64,
    pub within: u64,
    pub right: String,
    pub low: String,
    pub high: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ScreenDrawing {
    pub parts: Vec<DrawnPart>,
    pub steps: Vec<DrawingStep>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub guess: Option<DrawnGuess>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ScreenAsk {
    pub command_id: u64,
    pub turn_id: String,
    pub action: ScreenAction,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ScreenEnded {
    pub turn_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ask_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub is_taken: Option<bool>,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum ScreenLines {
    #[serde(rename = "one")]
    One,
    #[serde(rename = "several")]
    Several,
    #[serde(rename = "terminal")]
    Terminal,
}
impl ScreenLines {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::One => "one",
            Self::Several => "several",
            Self::Terminal => "terminal",
        }
    }
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ScreenPicture {
    pub digest: String,
    pub media_type: String,
    pub size: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ScreenField {
    pub app: String,
    pub reading: u64,
    pub before: String,
    pub selected: String,
    pub after: String,
    pub is_cut: bool,
    pub lines: ScreenLines,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum ScreenOutcome {
    #[serde(rename = "read")]
    Read,
    #[serde(rename = "typed")]
    Typed,
    #[serde(rename = "shown")]
    Shown,
    #[serde(rename = "clicked")]
    Clicked,
    #[serde(rename = "looked")]
    Looked,
    #[serde(rename = "refused")]
    Refused,
    #[serde(rename = "unsure")]
    Unsure,
}
impl ScreenOutcome {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Read => "read",
            Self::Typed => "typed",
            Self::Shown => "shown",
            Self::Clicked => "clicked",
            Self::Looked => "looked",
            Self::Refused => "refused",
            Self::Unsure => "unsure",
        }
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum ScreenRefusal {
    #[serde(rename = "not_allowed")]
    NotAllowed,
    #[serde(rename = "no_field")]
    NoField,
    #[serde(rename = "other_field")]
    OtherField,
    #[serde(rename = "changed")]
    Changed,
    #[serde(rename = "read_first")]
    ReadFirst,
    #[serde(rename = "keys_held")]
    KeysHeld,
    #[serde(rename = "private")]
    Private,
    #[serde(rename = "line_break")]
    LineBreak,
    #[serde(rename = "control_characters")]
    ControlCharacters,
    #[serde(rename = "empty")]
    Empty,
    #[serde(rename = "already_there")]
    AlreadyThere,
    #[serde(rename = "not_found")]
    NotFound,
    #[serde(rename = "found_twice")]
    FoundTwice,
    #[serde(rename = "not_selected")]
    NotSelected,
    #[serde(rename = "app_stuck")]
    AppStuck,
    #[serde(rename = "app_silent")]
    AppSilent,
    #[serde(rename = "too_long")]
    TooLong,
    #[serde(rename = "clipboard_not_allowed")]
    ClipboardNotAllowed,
    #[serde(rename = "clipboard_not_kept")]
    ClipboardNotKept,
    #[serde(rename = "busy")]
    Busy,
    #[serde(rename = "over")]
    Over,
    #[serde(rename = "nothing_there")]
    NothingThere,
    #[serde(rename = "other_name")]
    OtherName,
    #[serde(rename = "other_app")]
    OtherApp,
    #[serde(rename = "moved")]
    Moved,
    #[serde(rename = "no_more_clicks")]
    NoMoreClicks,
    #[serde(rename = "stopped")]
    Stopped,
    #[serde(rename = "not_answered")]
    NotAnswered,
    #[serde(rename = "not_shown")]
    NotShown,
    #[serde(rename = "look_first")]
    LookFirst,
    #[serde(rename = "not_pictured")]
    NotPictured,
}
impl ScreenRefusal {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::NotAllowed => "not_allowed",
            Self::NoField => "no_field",
            Self::OtherField => "other_field",
            Self::Changed => "changed",
            Self::ReadFirst => "read_first",
            Self::KeysHeld => "keys_held",
            Self::Private => "private",
            Self::LineBreak => "line_break",
            Self::ControlCharacters => "control_characters",
            Self::Empty => "empty",
            Self::AlreadyThere => "already_there",
            Self::NotFound => "not_found",
            Self::FoundTwice => "found_twice",
            Self::NotSelected => "not_selected",
            Self::AppStuck => "app_stuck",
            Self::AppSilent => "app_silent",
            Self::TooLong => "too_long",
            Self::ClipboardNotAllowed => "clipboard_not_allowed",
            Self::ClipboardNotKept => "clipboard_not_kept",
            Self::Busy => "busy",
            Self::Over => "over",
            Self::NothingThere => "nothing_there",
            Self::OtherName => "other_name",
            Self::OtherApp => "other_app",
            Self::Moved => "moved",
            Self::NoMoreClicks => "no_more_clicks",
            Self::Stopped => "stopped",
            Self::NotAnswered => "not_answered",
            Self::NotShown => "not_shown",
            Self::LookFirst => "look_first",
            Self::NotPictured => "not_pictured",
        }
    }
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct WindowAnswerScreenParams {
    pub request_id: String,
    pub command_id: u64,
    pub outcome: ScreenOutcome,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub field: Option<ScreenField>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub code: Option<ScreenRefusal>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub click: Option<ScreenClicked>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub picture: Option<ScreenPicture>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct WindowAnswerScreenResult {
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
pub struct WindowFollowAgentTabsParams {
    pub follow_id: FollowId,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AgentTabsFollowed {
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
impl WindowErrorCode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::SessionNotFound => "session_not_found",
            Self::WindowUnavailable => "window_unavailable",
            Self::WindowBusy => "window_busy",
            Self::WindowNotAnswering => "window_not_answering",
            Self::AuditUnavailable => "audit_unavailable",
        }
    }
}
impl nessa_product_values::ErrorCode for WindowErrorCode {
    fn code(&self) -> &'static str {
        self.as_str()
    }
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
impl PreviewErrorCode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::PreviewUnavailable => "preview_unavailable",
            Self::PreviewServiceUnavailable => "preview_service_unavailable",
            Self::PreviewLimit => "preview_limit",
        }
    }
}
impl nessa_product_values::ErrorCode for PreviewErrorCode {
    fn code(&self) -> &'static str {
        self.as_str()
    }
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
impl TerminalErrorCode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::InvalidRequest => "invalid_request",
            Self::Unavailable => "unavailable",
            Self::ProjectNotFound => "project_not_found",
            Self::SessionNotFound => "session_not_found",
            Self::TerminalFolderMissing => "terminal_folder_missing",
            Self::TerminalLimitReached => "terminal_limit_reached",
            Self::TerminalStartFailed => "terminal_start_failed",
            Self::TerminalNotFound => "terminal_not_found",
            Self::TerminalClosing => "terminal_closing",
            Self::TerminalResumeUnavailable => "terminal_resume_unavailable",
            Self::TerminalResumeRuleLimitReached => "terminal_resume_rule_limit_reached",
            Self::TerminalResumeRuleInvalid => "terminal_resume_rule_invalid",
        }
    }
}
impl nessa_product_values::ErrorCode for TerminalErrorCode {
    fn code(&self) -> &'static str {
        self.as_str()
    }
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
impl TerminalResumeRulePart {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Program => "program",
            Self::Folder => "folder",
            Self::Args => "args",
        }
    }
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
impl TabKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Page => "page",
            Self::Session => "session",
            Self::Artifact => "artifact",
            Self::View => "view",
            Self::Browser => "browser",
            Self::Terminal => "terminal",
            Self::Artifacts => "artifacts",
            Self::Sessions => "sessions",
            Self::NewSession => "newSession",
        }
    }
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
impl TabErrorCode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::InvalidRequest => "invalid_request",
            Self::PluginTabsOff => "plugin_tabs_off",
            Self::PluginTabNotItsOwn => "plugin_tab_not_its_own",
            Self::NotAllowed => "not_allowed",
            Self::Busy => "busy",
        }
    }
}
impl nessa_product_values::ErrorCode for TabErrorCode {
    fn code(&self) -> &'static str {
        self.as_str()
    }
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
impl LocalPageErrorCode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::ProjectNotFound => "project_not_found",
            Self::LocalPageUnreachable => "local_page_unreachable",
            Self::LocalPageTimeout => "local_page_timeout",
            Self::LocalPagePortRefused => "local_page_port_refused",
            Self::LocalPageAnswerGone => "local_page_answer_gone",
        }
    }
}
impl nessa_product_values::ErrorCode for LocalPageErrorCode {
    fn code(&self) -> &'static str {
        self.as_str()
    }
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
impl LocalPageMethod {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::GET => "GET",
            Self::HEAD => "HEAD",
            Self::POST => "POST",
            Self::PUT => "PUT",
            Self::PATCH => "PATCH",
            Self::DELETE => "DELETE",
            Self::OPTIONS => "OPTIONS",
        }
    }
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
    pub left_out: Vec<String>,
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
impl BrowserPageErrorCode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::ProjectNotFound => "project_not_found",
        }
    }
}
impl nessa_product_values::ErrorCode for BrowserPageErrorCode {
    fn code(&self) -> &'static str {
        self.as_str()
    }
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
impl BookmarkErrorCode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::BookmarkNotFound => "bookmark_not_found",
            Self::BookmarkFolderNotFound => "bookmark_folder_not_found",
            Self::BookmarkPlaceGone => "bookmark_place_gone",
            Self::BookmarkInsideItself => "bookmark_inside_itself",
            Self::BookmarkTooDeep => "bookmark_too_deep",
            Self::BookmarkIdTaken => "bookmark_id_taken",
            Self::BookmarksFull => "bookmarks_full",
            Self::BookmarkFoldersFull => "bookmark_folders_full",
        }
    }
}
impl nessa_product_values::ErrorCode for BookmarkErrorCode {
    fn code(&self) -> &'static str {
        self.as_str()
    }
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
impl BookmarkStepKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Add => "add",
            Self::Rename => "rename",
            Self::Move => "move",
            Self::Delete => "delete",
        }
    }
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Reminder {
    pub session_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub until_ms: Option<u64>,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum ReminderErrorCode {
    #[serde(rename = "reminder_session_not_found")]
    ReminderSessionNotFound,
    #[serde(rename = "reminders_full")]
    RemindersFull,
}
impl ReminderErrorCode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::ReminderSessionNotFound => "reminder_session_not_found",
            Self::RemindersFull => "reminders_full",
        }
    }
}
impl nessa_product_values::ErrorCode for ReminderErrorCode {
    fn code(&self) -> &'static str {
        self.as_str()
    }
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RemindersListParams {}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RemindersListResult {
    pub revision: u64,
    pub items: Vec<Reminder>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RemindersFollowParams {
    pub follow_id: FollowId,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RemindersFollowed {
    pub revision: u64,
    pub items: Vec<Reminder>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RemindersSetParams {
    pub request_id: String,
    pub session_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub until_ms: Option<u64>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RemindersSetResult {
    pub revision: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RemindersDeleteParams {
    pub request_id: String,
    pub session_id: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RemindersDeleteResult {
    pub revision: u64,
}
