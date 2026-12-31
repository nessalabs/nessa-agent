#![allow(clippy::enum_variant_names)]
use nessa_product_values::shapes::{
    ArtifactActorKind, ArtifactAnchor, ArtifactComment, ArtifactCommentCursor, ArtifactCommentId,
    ArtifactCommentReply, ArtifactFolderId, ArtifactId, ArtifactKind, ArtifactPlace,
    ArtifactVersion, FollowId, FollowPlace, IssueSource, IssueSourceView, ListCursor,
    ReferenceKind, SessionArtifact, WorkOwner,
};
use serde::{Deserialize, Serialize};

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ArtifactsReadParams {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub session_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub artifact_id: Option<ArtifactId>,
    pub digest: String,
    pub media_type: String,
    pub size: u64,
    pub offset: u64,
    pub max_bytes: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ArtifactsGetParams {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub session_id: Option<String>,
    pub artifact_id: ArtifactId,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ArtifactsGetResult {
    pub artifact: SessionArtifact,
    pub revision: u64,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum ArtifactReach {
    #[serde(rename = "own")]
    Own,
    #[serde(rename = "group")]
    Group,
    #[serde(rename = "share")]
    Share,
}
impl ArtifactReach {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Own => "own",
            Self::Group => "group",
            Self::Share => "share",
        }
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum ArtifactLibrarySort {
    #[serde(rename = "newest")]
    Newest,
    #[serde(rename = "recent")]
    Recent,
}
impl ArtifactLibrarySort {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Newest => "newest",
            Self::Recent => "recent",
        }
    }
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ArtifactLibraryCursor {
    pub incarnation: String,
    pub seq: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub at_ms: Option<u64>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ArtifactsListParams {
    pub sort: ArtifactLibrarySort,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub after: Option<ArtifactLibraryCursor>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub limit: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub project_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub folder_id: Option<ArtifactFolderId>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reach: Option<ArtifactReach>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kind: Option<ArtifactKind>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub plugin: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub query: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ArtifactLibraryRow {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub session_id: Option<String>,
    pub artifact_id: ArtifactId,
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    pub media_type: String,
    pub kind: ArtifactKind,
    pub size: u64,
    pub version: ArtifactVersion,
    pub digest: String,
    pub recorded_at_ms: u64,
    pub publisher: ArtifactActorKind,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub plugin: Option<String>,
    pub reach: ArtifactReach,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub project_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub place: Option<ArtifactPlace>,
    pub revision: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub session_title: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub opened_at_ms: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub recent_at_ms: Option<u64>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ArtifactsListResult {
    pub items: Vec<ArtifactLibraryRow>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub next: Option<ArtifactLibraryCursor>,
    pub whole: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kinds: Option<Vec<ArtifactKind>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub plugins: Option<Vec<String>>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ArtifactsMarkOpenedParams {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub session_id: Option<String>,
    pub artifact_id: ArtifactId,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ArtifactsMarkOpenedResult {
    pub marked: bool,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ArtifactsListVersionsParams {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub session_id: Option<String>,
    pub artifact_id: ArtifactId,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub after: Option<ArtifactVersion>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ArtifactsListVersionsResult {
    pub artifact_id: ArtifactId,
    pub items: Vec<SessionArtifact>,
    pub more: bool,
    pub named: bool,
    pub revision: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ArtifactUpload {
    pub digest: String,
    pub size: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ArtifactsAddVersionParams {
    pub session_id: String,
    pub request_id: String,
    pub artifact_id: ArtifactId,
    pub if_version: ArtifactVersion,
    pub upload: ArtifactUpload,
    pub replace: bool,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ArtifactsAddVersionResult {
    pub request_id: String,
    pub artifact_id: ArtifactId,
    pub version: ArtifactVersion,
    pub revision: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ArtifactsCreateParams {
    pub project_id: String,
    pub request_id: String,
    pub name: String,
    pub media_type: String,
    pub content: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ArtifactsCreateResult {
    pub request_id: String,
    pub session_id: String,
    pub artifact_id: ArtifactId,
    pub version: ArtifactVersion,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ArtifactsListCommentsParams {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub session_id: Option<String>,
    pub artifact_id: ArtifactId,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub after: Option<ArtifactCommentCursor>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ArtifactsListRepliesParams {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub session_id: Option<String>,
    pub artifact_id: ArtifactId,
    pub comment_id: ArtifactCommentId,
    pub after: ArtifactCommentCursor,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ArtifactsListRepliesResult {
    pub artifact_id: ArtifactId,
    pub comment_id: ArtifactCommentId,
    pub items: Vec<ArtifactCommentReply>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub next: Option<ArtifactCommentCursor>,
    pub revision: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ArtifactsAddCommentParams {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub session_id: Option<String>,
    pub request_id: String,
    pub artifact_id: ArtifactId,
    pub version: ArtifactVersion,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub anchor: Option<ArtifactAnchor>,
    pub text: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ArtifactsAddReplyParams {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub session_id: Option<String>,
    pub request_id: String,
    pub artifact_id: ArtifactId,
    pub comment_id: ArtifactCommentId,
    pub text: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ArtifactsResolveCommentParams {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub session_id: Option<String>,
    pub request_id: String,
    pub artifact_id: ArtifactId,
    pub comment_id: ArtifactCommentId,
    pub resolved: bool,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ArtifactCommentResult {
    pub request_id: String,
    pub comment: ArtifactComment,
    pub revision: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ArtifactsReadResult {
    pub offset: u64,
    pub data: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct McpAppReference {
    pub turn_id: String,
    pub tool_id: String,
    pub instance_id: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct McpAppsReleaseParams {
    pub session_id: String,
    pub request_id: String,
    pub mount_id: McpAppReference,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct McpAppsSendMessageParams {
    pub session_id: String,
    pub request_id: String,
    pub mount_id: McpAppReference,
    pub server: String,
    pub text: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct McpAppsSendMessageResult {
    pub turn_id: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct McpAppsSetModelContextParams {
    pub session_id: String,
    pub request_id: String,
    pub mount_id: McpAppReference,
    pub server: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub structured_content_json: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct McpAppsCallToolParams {
    pub session_id: String,
    pub request_id: String,
    pub mount_id: McpAppReference,
    pub server: String,
    pub tool: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub arguments_json: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct McpAppsCallToolResult {
    pub result_json: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct McpAppsGetResourceParams {
    pub session_id: String,
    pub request_id: String,
    pub mount_id: McpAppReference,
    pub server: String,
    pub uri: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct McpUiCsp {
    pub connect_domains: Vec<String>,
    pub resource_domains: Vec<String>,
    pub frame_domains: Vec<String>,
    pub base_uri_domains: Vec<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct McpUiPermissions {
    pub camera: bool,
    pub microphone: bool,
    pub geolocation: bool,
    pub clipboard_write: bool,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct McpAppsGetResourceResult {
    pub uri: String,
    pub media_type: String,
    pub size: u64,
    pub sha256: String,
    pub ticket: String,
    pub expires_in_ms: u64,
    pub csp: McpUiCsp,
    pub permissions: McpUiPermissions,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub domain: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub prefers_border: Option<bool>,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum McpServerKind {
    #[serde(rename = "stdio")]
    Stdio,
    #[serde(rename = "remote")]
    Remote,
}
impl McpServerKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Stdio => "stdio",
            Self::Remote => "remote",
        }
    }
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct McpServerListEntry {
    pub kind: McpServerKind,
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub command: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub args: Option<Vec<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub env_names: Option<Vec<String>>,
    pub enabled: bool,
    pub managed: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mcp_server_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub authorization: Option<McpServerAuthorization>,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum McpAuthorizationPhase {
    #[serde(rename = "unauthenticated")]
    Unauthenticated,
    #[serde(rename = "consent_needed")]
    ConsentNeeded,
    #[serde(rename = "pending_consent")]
    PendingConsent,
    #[serde(rename = "ready")]
    Ready,
    #[serde(rename = "scope_required")]
    ScopeRequired,
    #[serde(rename = "authorization_incomplete")]
    AuthorizationIncomplete,
    #[serde(rename = "revoking")]
    Revoking,
    #[serde(rename = "revocation_incomplete")]
    RevocationIncomplete,
}
impl McpAuthorizationPhase {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Unauthenticated => "unauthenticated",
            Self::ConsentNeeded => "consent_needed",
            Self::PendingConsent => "pending_consent",
            Self::Ready => "ready",
            Self::ScopeRequired => "scope_required",
            Self::AuthorizationIncomplete => "authorization_incomplete",
            Self::Revoking => "revoking",
            Self::RevocationIncomplete => "revocation_incomplete",
        }
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum McpRemoteObservation {
    #[serde(rename = "acknowledged")]
    Acknowledged,
    #[serde(rename = "unsupported")]
    Unsupported,
    #[serde(rename = "unconfirmed")]
    Unconfirmed,
}
impl McpRemoteObservation {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Acknowledged => "acknowledged",
            Self::Unsupported => "unsupported",
            Self::Unconfirmed => "unconfirmed",
        }
    }
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct McpServerAuthorization {
    pub phase: McpAuthorizationPhase,
    pub generation: u64,
    pub token_expired: bool,
    pub refresh_failing: bool,
    pub scope_required: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub remote_observation: Option<McpRemoteObservation>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub domains_digest: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct McpServersAuthorizeParams {
    pub if_revision: String,
    pub mcp_server_id: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct McpServersAuthorizeResult {
    pub status: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub attempt_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub consent_url: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub deadline_ms: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub generation: Option<u64>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PluginsListTrustedResult {
    pub items: Vec<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PluginsRevokeTrustParams {
    pub request_id: String,
    pub server: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PluginsRevokeTrustResult {
    pub request_id: String,
    pub applied: bool,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PluginPackageAsset {
    pub path: String,
    pub bytes: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PluginPackage {
    pub manifest: String,
    pub assets: Vec<PluginPackageAsset>,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum PluginViewPlace {
    #[serde(rename = "sidebar")]
    Sidebar,
    #[serde(rename = "pane")]
    Pane,
    #[serde(rename = "newTab")]
    NewTab,
    #[serde(rename = "focus")]
    Focus,
}
impl PluginViewPlace {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Sidebar => "sidebar",
            Self::Pane => "pane",
            Self::NewTab => "newTab",
            Self::Focus => "focus",
        }
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum PluginViewOpens {
    #[serde(rename = "here")]
    Here,
    #[serde(rename = "beside")]
    Beside,
}
impl PluginViewOpens {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Here => "here",
            Self::Beside => "beside",
        }
    }
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PluginView {
    pub id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    pub places: Vec<PluginViewPlace>,
    pub opens: PluginViewOpens,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PluginCommand {
    pub id: String,
    pub title: String,
    pub on: Vec<ReferenceKind>,
    pub view: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PluginTool {
    pub name: String,
    pub description: String,
    pub everywhere: bool,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PluginReview {
    pub plugin_id: String,
    pub package_version: String,
    pub entrypoint: String,
    pub asset_count: u64,
    pub digest: String,
    pub requested_capabilities: Vec<PluginRight>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub server: Option<PluginServer>,
    pub desktop: Vec<PluginDesktopRequest>,
    pub trust: PluginTrust,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source: Option<PluginSource>,
    pub views: Vec<PluginView>,
    pub tools: Vec<PluginTool>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PluginServer {
    pub entry: String,
    pub runtime: PluginServerRuntime,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum PluginTrust {
    #[serde(rename = "nessa")]
    Nessa,
    #[serde(rename = "team")]
    Team,
    #[serde(rename = "local")]
    Local,
    #[serde(rename = "blocked")]
    Blocked,
}
impl PluginTrust {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Nessa => "nessa",
            Self::Team => "team",
            Self::Local => "local",
            Self::Blocked => "blocked",
        }
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum PluginDesktopRequest {
    #[serde(rename = "localCode")]
    LocalCode,
    #[serde(rename = "notifications")]
    Notifications,
    #[serde(rename = "tray")]
    Tray,
}
impl PluginDesktopRequest {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::LocalCode => "localCode",
            Self::Notifications => "notifications",
            Self::Tray => "tray",
        }
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum PluginServerRuntime {
    #[serde(rename = "node")]
    Node,
    #[serde(rename = "bun")]
    Bun,
}
impl PluginServerRuntime {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Node => "node",
            Self::Bun => "bun",
        }
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum PluginRight {
    #[serde(rename = "sessions.read")]
    SessionsRead,
    #[serde(rename = "sessions.change")]
    SessionsChange,
    #[serde(rename = "sessions.read.everywhere")]
    SessionsReadEverywhere,
    #[serde(rename = "sessions.change.everywhere")]
    SessionsChangeEverywhere,
    #[serde(rename = "issues.read")]
    IssuesRead,
    #[serde(rename = "issues.change")]
    IssuesChange,
    #[serde(rename = "issues.read.everywhere")]
    IssuesReadEverywhere,
    #[serde(rename = "issues.change.everywhere")]
    IssuesChangeEverywhere,
    #[serde(rename = "artifacts.read")]
    ArtifactsRead,
    #[serde(rename = "artifacts.change")]
    ArtifactsChange,
    #[serde(rename = "artifacts.read.everywhere")]
    ArtifactsReadEverywhere,
    #[serde(rename = "artifacts.change.everywhere")]
    ArtifactsChangeEverywhere,
    #[serde(rename = "records.read")]
    RecordsRead,
    #[serde(rename = "records.change")]
    RecordsChange,
    #[serde(rename = "window.change")]
    WindowChange,
    #[serde(rename = "window.read.everywhere")]
    WindowReadEverywhere,
    #[serde(rename = "window.change.everywhere")]
    WindowChangeEverywhere,
    #[serde(rename = "machines.read.everywhere")]
    MachinesReadEverywhere,
    #[serde(rename = "machines.change.everywhere")]
    MachinesChangeEverywhere,
    #[serde(rename = "terminals.read.everywhere")]
    TerminalsReadEverywhere,
    #[serde(rename = "terminals.change.everywhere")]
    TerminalsChangeEverywhere,
    #[serde(rename = "sharing.read")]
    SharingRead,
    #[serde(rename = "sharing.change")]
    SharingChange,
    #[serde(rename = "sharing.read.everywhere")]
    SharingReadEverywhere,
    #[serde(rename = "sharing.change.everywhere")]
    SharingChangeEverywhere,
    #[serde(rename = "voice.read.everywhere")]
    VoiceReadEverywhere,
    #[serde(rename = "voice.change.everywhere")]
    VoiceChangeEverywhere,
    #[serde(rename = "usage.read.everywhere")]
    UsageReadEverywhere,
    #[serde(rename = "usage.change.everywhere")]
    UsageChangeEverywhere,
    #[serde(rename = "agents.read")]
    AgentsRead,
    #[serde(rename = "agents.change.everywhere")]
    AgentsChangeEverywhere,
    #[serde(rename = "projects.read")]
    ProjectsRead,
    #[serde(rename = "projects.change")]
    ProjectsChange,
    #[serde(rename = "projects.read.everywhere")]
    ProjectsReadEverywhere,
    #[serde(rename = "projects.change.everywhere")]
    ProjectsChangeEverywhere,
    #[serde(rename = "compute.read.everywhere")]
    ComputeReadEverywhere,
    #[serde(rename = "compute.change.everywhere")]
    ComputeChangeEverywhere,
    #[serde(rename = "simulators.read.everywhere")]
    SimulatorsReadEverywhere,
    #[serde(rename = "simulators.change.everywhere")]
    SimulatorsChangeEverywhere,
    #[serde(rename = "workflows.read.everywhere")]
    WorkflowsReadEverywhere,
    #[serde(rename = "workflows.change.everywhere")]
    WorkflowsChangeEverywhere,
    #[serde(rename = "messages.read.everywhere")]
    MessagesReadEverywhere,
    #[serde(rename = "everything")]
    Everything,
}
impl PluginRight {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::SessionsRead => "sessions.read",
            Self::SessionsChange => "sessions.change",
            Self::SessionsReadEverywhere => "sessions.read.everywhere",
            Self::SessionsChangeEverywhere => "sessions.change.everywhere",
            Self::IssuesRead => "issues.read",
            Self::IssuesChange => "issues.change",
            Self::IssuesReadEverywhere => "issues.read.everywhere",
            Self::IssuesChangeEverywhere => "issues.change.everywhere",
            Self::ArtifactsRead => "artifacts.read",
            Self::ArtifactsChange => "artifacts.change",
            Self::ArtifactsReadEverywhere => "artifacts.read.everywhere",
            Self::ArtifactsChangeEverywhere => "artifacts.change.everywhere",
            Self::RecordsRead => "records.read",
            Self::RecordsChange => "records.change",
            Self::WindowChange => "window.change",
            Self::WindowReadEverywhere => "window.read.everywhere",
            Self::WindowChangeEverywhere => "window.change.everywhere",
            Self::MachinesReadEverywhere => "machines.read.everywhere",
            Self::MachinesChangeEverywhere => "machines.change.everywhere",
            Self::TerminalsReadEverywhere => "terminals.read.everywhere",
            Self::TerminalsChangeEverywhere => "terminals.change.everywhere",
            Self::SharingRead => "sharing.read",
            Self::SharingChange => "sharing.change",
            Self::SharingReadEverywhere => "sharing.read.everywhere",
            Self::SharingChangeEverywhere => "sharing.change.everywhere",
            Self::VoiceReadEverywhere => "voice.read.everywhere",
            Self::VoiceChangeEverywhere => "voice.change.everywhere",
            Self::UsageReadEverywhere => "usage.read.everywhere",
            Self::UsageChangeEverywhere => "usage.change.everywhere",
            Self::AgentsRead => "agents.read",
            Self::AgentsChangeEverywhere => "agents.change.everywhere",
            Self::ProjectsRead => "projects.read",
            Self::ProjectsChange => "projects.change",
            Self::ProjectsReadEverywhere => "projects.read.everywhere",
            Self::ProjectsChangeEverywhere => "projects.change.everywhere",
            Self::ComputeReadEverywhere => "compute.read.everywhere",
            Self::ComputeChangeEverywhere => "compute.change.everywhere",
            Self::SimulatorsReadEverywhere => "simulators.read.everywhere",
            Self::SimulatorsChangeEverywhere => "simulators.change.everywhere",
            Self::WorkflowsReadEverywhere => "workflows.read.everywhere",
            Self::WorkflowsChangeEverywhere => "workflows.change.everywhere",
            Self::MessagesReadEverywhere => "messages.read.everywhere",
            Self::Everything => "everything",
        }
    }
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PluginRecordCursor {
    pub revision: u64,
    pub deletions: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PluginRecord {
    pub key: String,
    pub json: String,
    pub revision: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub session_id: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RecordsFollowParams {
    pub follow_id: FollowId,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub prefix: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub after: Option<FollowPlace>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RecordsListParams {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub prefix: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub after: Option<PluginRecordCursor>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RecordsListResult {
    pub items: Vec<PluginRecord>,
    pub place: PluginRecordCursor,
    pub more: bool,
    pub restarted: bool,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RecordsGetParams {
    pub key: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RecordsGetResult {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub record: Option<PluginRecord>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RecordsSetParams {
    pub key: String,
    pub json: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub if_revision: Option<u64>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RecordsSetResult {
    pub revision: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RecordsDeleteParams {
    pub key: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub if_revision: Option<u64>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RecordsDeleteResult {
    pub deleted: bool,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum PluginRecordErrorCode {
    #[serde(rename = "revision_moved")]
    RevisionMoved,
    #[serde(rename = "record_limit_reached")]
    RecordLimitReached,
}
impl PluginRecordErrorCode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::RevisionMoved => "revision_moved",
            Self::RecordLimitReached => "record_limit_reached",
        }
    }
}
impl nessa_product_values::ErrorCode for PluginRecordErrorCode {
    fn code(&self) -> &'static str {
        self.as_str()
    }
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PluginsCreateStarterParams {
    pub plugin_id: String,
    pub package_version: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub server: Option<PluginServerRuntime>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub page: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub page_transfer: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PluginPackageResult {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub package: Option<PluginPackage>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub transfer: Option<PluginTransfer>,
    pub review: PluginReview,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PluginsReviewParams {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub package: Option<PluginPackage>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub transfer: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PluginsInstallParams {
    pub request_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub package: Option<PluginPackage>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub transfer: Option<String>,
    pub reviewed_digest: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub turned_off: Option<Vec<PluginRight>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mounted_sidebar: Option<bool>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PluginSetupView {
    pub step: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub project_id: Option<String>,
    pub trust: PluginTrust,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct InstalledPlugin {
    pub plugin_id: String,
    pub package_version: String,
    pub digest: PluginDigest,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source: Option<PluginSource>,
    pub views: Vec<PluginView>,
    pub commands: Vec<PluginCommand>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sessions: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub running: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub keeps_sessions: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mounted_sidebar: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub setup: Option<PluginSetupView>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PluginsSetPinnedParams {
    pub request_id: String,
    pub plugin_id: String,
    pub sidebar: bool,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PluginsGetPermissionsParams {
    pub plugin_id: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PluginsGetPermissionsResult {
    pub requested: Vec<PluginRight>,
    pub turned_off: Vec<PluginRight>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PluginsSetPermissionParams {
    pub request_id: String,
    pub plugin_id: String,
    pub permission: PluginRight,
    pub on: bool,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PluginsSetPermissionResult {
    pub request_id: String,
    pub turned_off: Vec<PluginRight>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PluginsSetPinnedResult {
    pub request_id: String,
    pub plugin: InstalledPlugin,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PluginsInstallResult {
    pub request_id: String,
    pub plugin: InstalledPlugin,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PluginsUpdateParams {
    pub request_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub package: Option<PluginPackage>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub transfer: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reviewed_digest: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub turned_off: Option<Vec<PluginRight>>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PluginsUpdateResult {
    pub request_id: String,
    pub review: PluginReview,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub plugin: Option<InstalledPlugin>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub turned_off: Option<Vec<PluginRight>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub added: Option<Vec<PluginRight>>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PluginsListResult {
    pub items: Vec<InstalledPlugin>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PluginsGetPackageParams {
    pub plugin_id: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PluginCatalogueEntry {
    pub plugin_id: String,
    pub name: String,
    pub package_version: String,
    pub digest: PluginDigest,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    pub trust: PluginCatalogueTrust,
    pub requested_capabilities: Vec<PluginRight>,
    pub desktop: Vec<PluginDesktopRequest>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub replaces: Option<PluginDigest>,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum PluginCatalogueTrust {
    #[serde(rename = "nessa")]
    Nessa,
    #[serde(rename = "team")]
    Team,
}
impl PluginCatalogueTrust {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Nessa => "nessa",
            Self::Team => "team",
        }
    }
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PluginsListCatalogResult {
    pub items: Vec<PluginCatalogueEntry>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PluginsGetCatalogPackageParams {
    pub plugin_id: String,
    pub digest: PluginDigest,
}
pub type PluginDigest = String;
pub type PluginSource = String;
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PluginsSetVersionApprovedParams {
    pub request_id: String,
    pub plugin_id: String,
    pub digest: PluginDigest,
    pub approved: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub package: Option<PluginPackage>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub transfer: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PluginsSetVersionApprovedResult {
    pub request_id: String,
    pub changed: bool,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PluginsSetSourceBlockedParams {
    pub request_id: String,
    pub source: PluginSource,
    pub blocked: bool,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PluginsSetSourceBlockedResult {
    pub request_id: String,
    pub ended: Vec<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PluginsUninstallParams {
    pub request_id: String,
    pub plugin_id: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PluginsUninstallResult {
    pub request_id: String,
    pub plugin_id: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PluginsIssueCredentialParams {
    pub request_id: String,
    pub plugin_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub digest: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PluginsIssueCredentialResult {
    pub request_id: String,
    pub plugin_id: String,
    pub credential_id: String,
    pub credential: String,
    pub expires_at_seconds: u64,
    pub capabilities: Vec<PluginRight>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PluginsRevokeCredentialsParams {
    pub request_id: String,
    pub plugin_id: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PluginsRevokeCredentialsResult {
    pub request_id: String,
    pub plugin_id: String,
    pub revoked: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PluginsStopSessionsParams {
    pub request_id: String,
    pub plugin_id: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PluginsStopSessionsResult {
    pub request_id: String,
    pub plugin_id: String,
    pub stopped: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PluginTransfer {
    pub transfer_id: String,
    pub size: u64,
    pub digest: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PluginsBeginTransferParams {
    pub size: u64,
    pub digest: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PluginsBeginTransferResult {
    pub transfer_id: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PluginsWriteTransferParams {
    pub transfer_id: String,
    pub offset: u64,
    pub data: String,
    pub last: bool,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PluginsWriteTransferResult {
    pub received: u64,
    pub complete: bool,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PluginsReadTransferParams {
    pub transfer_id: String,
    pub offset: u64,
    pub max_bytes: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PluginsReadTransferResult {
    pub offset: u64,
    pub data: String,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum PluginErrorCode {
    #[serde(rename = "not_supported")]
    NotSupported,
    #[serde(rename = "plugin_package_invalid")]
    PluginPackageInvalid,
    #[serde(rename = "plugin_package_too_large")]
    PluginPackageTooLarge,
    #[serde(rename = "plugin_review_stale")]
    PluginReviewStale,
    #[serde(rename = "plugin_exists")]
    PluginExists,
    #[serde(rename = "plugin_limit_reached")]
    PluginLimitReached,
    #[serde(rename = "plugin_not_installed")]
    PluginNotInstalled,
    #[serde(rename = "unavailable")]
    Unavailable,
    #[serde(rename = "audit_unavailable")]
    AuditUnavailable,
    #[serde(rename = "plugin_requests_nothing")]
    PluginRequestsNothing,
    #[serde(rename = "plugin_credential_conflict")]
    PluginCredentialConflict,
    #[serde(rename = "plugin_transfer_not_found")]
    PluginTransferNotFound,
    #[serde(rename = "plugin_transfer_mismatch")]
    PluginTransferMismatch,
    #[serde(rename = "plugin_transfer_limit_reached")]
    PluginTransferLimitReached,
    #[serde(rename = "plugin_blocked")]
    PluginBlocked,
    #[serde(rename = "plugin_rule_limit_reached")]
    PluginRuleLimitReached,
    #[serde(rename = "plugin_source_missing")]
    PluginSourceMissing,
    #[serde(rename = "request_reused")]
    RequestReused,
    #[serde(rename = "plugin_permission_not_requested")]
    PluginPermissionNotRequested,
}
impl PluginErrorCode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::NotSupported => "not_supported",
            Self::PluginPackageInvalid => "plugin_package_invalid",
            Self::PluginPackageTooLarge => "plugin_package_too_large",
            Self::PluginReviewStale => "plugin_review_stale",
            Self::PluginExists => "plugin_exists",
            Self::PluginLimitReached => "plugin_limit_reached",
            Self::PluginNotInstalled => "plugin_not_installed",
            Self::Unavailable => "unavailable",
            Self::AuditUnavailable => "audit_unavailable",
            Self::PluginRequestsNothing => "plugin_requests_nothing",
            Self::PluginCredentialConflict => "plugin_credential_conflict",
            Self::PluginTransferNotFound => "plugin_transfer_not_found",
            Self::PluginTransferMismatch => "plugin_transfer_mismatch",
            Self::PluginTransferLimitReached => "plugin_transfer_limit_reached",
            Self::PluginBlocked => "plugin_blocked",
            Self::PluginRuleLimitReached => "plugin_rule_limit_reached",
            Self::PluginSourceMissing => "plugin_source_missing",
            Self::RequestReused => "request_reused",
            Self::PluginPermissionNotRequested => "plugin_permission_not_requested",
        }
    }
}
impl nessa_product_values::ErrorCode for PluginErrorCode {
    fn code(&self) -> &'static str {
        self.as_str()
    }
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct McpServersRevokeParams {
    pub if_revision: String,
    pub mcp_server_id: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct McpServersRevokeResult {
    pub settled: bool,
    pub local_drained: bool,
    pub secret_deleted: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub remote_observation: Option<McpRemoteObservation>,
    pub evidence_acknowledged: bool,
}
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct McpServersAuthorizationHeldDetails {
    pub applied: bool,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct McpServersListResult {
    pub complete: bool,
    pub revision: String,
    pub items: Vec<McpServerListEntry>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct McpServerEnvEntry {
    pub name: String,
    #[serde(deserialize_with = "Option::deserialize")]
    pub value: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct McpServerInput {
    pub kind: McpServerKind,
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub command: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub args: Option<Vec<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub env: Option<Vec<McpServerEnvEntry>>,
    pub enabled: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct McpServersSaveParams {
    pub if_revision: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub previous_name: Option<String>,
    pub server: McpServerInput,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct McpServersDeleteParams {
    pub if_revision: String,
    pub name: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct McpServersWriteResult {
    pub revision: String,
    pub live: bool,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum McpServerProblemCode {
    #[serde(rename = "too_many")]
    TooMany,
    #[serde(rename = "duplicate_name")]
    DuplicateName,
    #[serde(rename = "name")]
    Name,
    #[serde(rename = "command")]
    Command,
    #[serde(rename = "arguments")]
    Arguments,
    #[serde(rename = "environment_name")]
    EnvironmentName,
    #[serde(rename = "reserved_environment_name")]
    ReservedEnvironmentName,
    #[serde(rename = "environment_value")]
    EnvironmentValue,
    #[serde(rename = "environment_value_missing")]
    EnvironmentValueMissing,
    #[serde(rename = "environment_name_repeated")]
    EnvironmentNameRepeated,
    #[serde(rename = "url")]
    Url,
    #[serde(rename = "duplicate_server_id")]
    DuplicateServerId,
}
impl McpServerProblemCode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::TooMany => "too_many",
            Self::DuplicateName => "duplicate_name",
            Self::Name => "name",
            Self::Command => "command",
            Self::Arguments => "arguments",
            Self::EnvironmentName => "environment_name",
            Self::ReservedEnvironmentName => "reserved_environment_name",
            Self::EnvironmentValue => "environment_value",
            Self::EnvironmentValueMissing => "environment_value_missing",
            Self::EnvironmentNameRepeated => "environment_name_repeated",
            Self::Url => "url",
            Self::DuplicateServerId => "duplicate_server_id",
        }
    }
}
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct McpServersInvalidDetails {
    pub problem: McpServerProblemCode,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub server: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
}
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct McpServersRevisionConflictDetails {
    pub revision: String,
}
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct McpServersAuditUnavailableDetails {
    pub applied: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub code: Option<McpServersErrorCode>,
}
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct McpServersConfigTooLargeDetails {
    pub revision: String,
}
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct McpServersStorageUnavailableDetails {
    pub applied: bool,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct McpServersCheckParams {
    pub name: String,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum McpServersInspectCut {
    #[serde(rename = "tools")]
    Tools,
    #[serde(rename = "ui")]
    Ui,
    #[serde(rename = "bytes")]
    Bytes,
    #[serde(rename = "stopping")]
    Stopping,
}
impl McpServersInspectCut {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Tools => "tools",
            Self::Ui => "ui",
            Self::Bytes => "bytes",
            Self::Stopping => "stopping",
        }
    }
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct McpInspectedUi {
    pub uri: String,
    pub csp: McpUiCsp,
    pub permissions: McpUiPermissions,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct McpInspectedTool {
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub read_only_hint: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub destructive_hint: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ui: Option<McpInspectedUi>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct McpServersCheckResult {
    pub complete: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cut: Option<McpServersInspectCut>,
    pub tools: Vec<McpInspectedTool>,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum McpServersErrorCode {
    #[serde(rename = "not_supported")]
    NotSupported,
    #[serde(rename = "mcp_server_invalid")]
    McpServerInvalid,
    #[serde(rename = "mcp_server_reserved_name")]
    McpServerReservedName,
    #[serde(rename = "mcp_server_not_found")]
    McpServerNotFound,
    #[serde(rename = "mcp_config_moved")]
    McpConfigMoved,
    #[serde(rename = "busy")]
    Busy,
    #[serde(rename = "mcp_config_invalid")]
    McpConfigInvalid,
    #[serde(rename = "mcp_config_too_large")]
    McpConfigTooLarge,
    #[serde(rename = "mcp_config_unavailable")]
    McpConfigUnavailable,
    #[serde(rename = "audit_unavailable")]
    AuditUnavailable,
    #[serde(rename = "mcp_server_stopping")]
    McpServerStopping,
    #[serde(rename = "mcp_server_start_failed")]
    McpServerStartFailed,
    #[serde(rename = "mcp_server_timed_out")]
    McpServerTimedOut,
    #[serde(rename = "mcp_server_gone")]
    McpServerGone,
    #[serde(rename = "mcp_server_malformed")]
    McpServerMalformed,
    #[serde(rename = "mcp_server_remote_error")]
    McpServerRemoteError,
    #[serde(rename = "mcp_server_unreachable")]
    McpServerUnreachable,
    #[serde(rename = "mcp_server_unauthorized")]
    McpServerUnauthorized,
    #[serde(rename = "mcp_server_insufficient_scope")]
    McpServerInsufficientScope,
    #[serde(rename = "mcp_server_connection_collision")]
    McpServerConnectionCollision,
    #[serde(rename = "mcp_server_authorization_held")]
    McpServerAuthorizationHeld,
    #[serde(rename = "unavailable")]
    Unavailable,
    #[serde(rename = "mcp_server_registration_unsupported")]
    McpServerRegistrationUnsupported,
    #[serde(rename = "mcp_server_discovery_failed")]
    McpServerDiscoveryFailed,
    #[serde(rename = "mcp_server_authorization_incomplete")]
    McpServerAuthorizationIncomplete,
}
impl McpServersErrorCode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::NotSupported => "not_supported",
            Self::McpServerInvalid => "mcp_server_invalid",
            Self::McpServerReservedName => "mcp_server_reserved_name",
            Self::McpServerNotFound => "mcp_server_not_found",
            Self::McpConfigMoved => "mcp_config_moved",
            Self::Busy => "busy",
            Self::McpConfigInvalid => "mcp_config_invalid",
            Self::McpConfigTooLarge => "mcp_config_too_large",
            Self::McpConfigUnavailable => "mcp_config_unavailable",
            Self::AuditUnavailable => "audit_unavailable",
            Self::McpServerStopping => "mcp_server_stopping",
            Self::McpServerStartFailed => "mcp_server_start_failed",
            Self::McpServerTimedOut => "mcp_server_timed_out",
            Self::McpServerGone => "mcp_server_gone",
            Self::McpServerMalformed => "mcp_server_malformed",
            Self::McpServerRemoteError => "mcp_server_remote_error",
            Self::McpServerUnreachable => "mcp_server_unreachable",
            Self::McpServerUnauthorized => "mcp_server_unauthorized",
            Self::McpServerInsufficientScope => "mcp_server_insufficient_scope",
            Self::McpServerConnectionCollision => "mcp_server_connection_collision",
            Self::McpServerAuthorizationHeld => "mcp_server_authorization_held",
            Self::Unavailable => "unavailable",
            Self::McpServerRegistrationUnsupported => "mcp_server_registration_unsupported",
            Self::McpServerDiscoveryFailed => "mcp_server_discovery_failed",
            Self::McpServerAuthorizationIncomplete => "mcp_server_authorization_incomplete",
        }
    }
}
impl nessa_product_values::ErrorCode for McpServersErrorCode {
    fn code(&self) -> &'static str {
        self.as_str()
    }
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ProviderProjectBinding {
    pub project_id: String,
    pub provider_id: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct IssueProvidersCloseIssueParams {
    pub project_id: String,
    pub if_source_revision: u64,
    pub issue_id: String,
    pub close_token: String,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum ProviderCloseOutcome {
    #[serde(rename = "applied")]
    Applied,
    #[serde(rename = "conflict")]
    Conflict,
    #[serde(rename = "unknown")]
    Unknown,
    #[serde(rename = "unapplied")]
    Unapplied,
}
impl ProviderCloseOutcome {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Applied => "applied",
            Self::Conflict => "conflict",
            Self::Unknown => "unknown",
            Self::Unapplied => "unapplied",
        }
    }
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct IssueProvidersCloseIssueResult {
    pub outcome: ProviderCloseOutcome,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct IssueProvidersCheckParams {
    #[serde(
        default,
        deserialize_with = "nessa_product_values::present",
        skip_serializing_if = "Option::is_none"
    )]
    pub binding: Option<ProviderProjectBinding>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct IssueProvidersCheckResult {
    pub readable: bool,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct GithubAccount {
    pub id: u64,
    pub login: String,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum GithubConnectState {
    #[serde(rename = "signed_out")]
    SignedOut,
    #[serde(rename = "connecting")]
    Connecting,
    #[serde(rename = "connected")]
    Connected,
}
impl GithubConnectState {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::SignedOut => "signed_out",
            Self::Connecting => "connecting",
            Self::Connected => "connected",
        }
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum GithubConnectEnd {
    #[serde(rename = "expired")]
    Expired,
    #[serde(rename = "denied")]
    Denied,
    #[serde(rename = "cancelled")]
    Cancelled,
    #[serde(rename = "rejected")]
    Rejected,
    #[serde(rename = "unreachable")]
    Unreachable,
    #[serde(rename = "store_unavailable")]
    StoreUnavailable,
    #[serde(rename = "audit_unavailable")]
    AuditUnavailable,
}
impl GithubConnectEnd {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Expired => "expired",
            Self::Denied => "denied",
            Self::Cancelled => "cancelled",
            Self::Rejected => "rejected",
            Self::Unreachable => "unreachable",
            Self::StoreUnavailable => "store_unavailable",
            Self::AuditUnavailable => "audit_unavailable",
        }
    }
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct GithubCode {
    pub user_code: String,
    pub verification_uri: String,
    pub expires_in_seconds: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct GithubLiveEvents {
    pub enabled: bool,
    pub repositories: u64,
    pub gaps: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct GithubSetLiveEventsParams {
    pub enabled: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub accept_gaps: Option<bool>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct GithubConnection {
    pub state: GithubConnectState,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub live_events: Option<GithubLiveEvents>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub account: Option<GithubAccount>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub code: Option<GithubCode>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last: Option<GithubConnectEnd>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unrecorded: Option<bool>,
    pub install_url: String,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum GithubErrorCode {
    #[serde(rename = "not_supported")]
    NotSupported,
    #[serde(rename = "github_unreachable")]
    GithubUnreachable,
    #[serde(rename = "github_rejected")]
    GithubRejected,
    #[serde(rename = "unavailable")]
    Unavailable,
    #[serde(rename = "audit_unavailable")]
    AuditUnavailable,
    #[serde(rename = "github_live_unavailable")]
    GithubLiveUnavailable,
    #[serde(rename = "github_live_limit_reached")]
    GithubLiveLimitReached,
    #[serde(rename = "vault_locked")]
    VaultLocked,
    #[serde(rename = "github_not_connected")]
    GithubNotConnected,
    #[serde(rename = "github_not_found")]
    GithubNotFound,
    #[serde(rename = "github_head_moved")]
    GithubHeadMoved,
    #[serde(rename = "github_not_mergeable")]
    GithubNotMergeable,
}
impl GithubErrorCode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::NotSupported => "not_supported",
            Self::GithubUnreachable => "github_unreachable",
            Self::GithubRejected => "github_rejected",
            Self::Unavailable => "unavailable",
            Self::AuditUnavailable => "audit_unavailable",
            Self::GithubLiveUnavailable => "github_live_unavailable",
            Self::GithubLiveLimitReached => "github_live_limit_reached",
            Self::VaultLocked => "vault_locked",
            Self::GithubNotConnected => "github_not_connected",
            Self::GithubNotFound => "github_not_found",
            Self::GithubHeadMoved => "github_head_moved",
            Self::GithubNotMergeable => "github_not_mergeable",
        }
    }
}
impl nessa_product_values::ErrorCode for GithubErrorCode {
    fn code(&self) -> &'static str {
        self.as_str()
    }
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct GithubRepository {
    pub id: u64,
    pub full_name: String,
    pub private: bool,
    pub archived: bool,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct GithubListRepositoriesResult {
    pub items: Vec<GithubRepository>,
    pub complete: bool,
    pub install_url: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct GithubGetFeedParams {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub repositories: Option<Vec<String>>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct GithubFeedCheckRun {
    pub name: String,
    pub status: String,
    pub detail: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub duration_seconds: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct GithubFeedIssue {
    pub number: u64,
    pub repository: String,
    pub title: String,
    pub state: String,
    pub labels: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub assignee: Option<String>,
    pub author: String,
    pub comments: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub linked_pr: Option<String>,
    pub created_at_ms: u64,
    pub updated_at_ms: u64,
    pub url: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct GithubFeedPull {
    pub number: u64,
    pub repository: String,
    pub title: String,
    pub state: String,
    pub review: String,
    pub reviewers: Vec<String>,
    pub checks: String,
    pub check_runs: Vec<GithubFeedCheckRun>,
    pub author: String,
    pub branch: String,
    pub base: String,
    pub additions: u64,
    pub deletions: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub linked_issue: Option<u64>,
    pub has_conflicts: bool,
    pub comments: u64,
    pub labels: Vec<String>,
    pub created_at_ms: u64,
    pub updated_at_ms: u64,
    pub url: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct GithubGetFeedResult {
    pub viewer_login: String,
    pub repositories: Vec<String>,
    pub issues: Vec<GithubFeedIssue>,
    pub pull_requests: Vec<GithubFeedPull>,
    pub more_issues_in: Vec<String>,
    pub more_pull_requests_in: Vec<String>,
    pub truncated: bool,
    pub fetched_at_ms: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct GithubListIssuesParams {
    pub repository: String,
    pub state: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub after: Option<u64>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct GithubListIssuesResult {
    pub items: Vec<GithubFeedIssue>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub next: Option<u64>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct GithubGetDescriptionParams {
    pub repository: String,
    pub number: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct GithubGetDescriptionResult {
    pub body: String,
    pub truncated: bool,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct GithubFindPullParams {
    pub repository: String,
    pub branch: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct GithubFoundPull {
    pub pull: GithubFeedPull,
    pub checks_complete: bool,
    pub mergeable: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct GithubFindPullResult {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub found: Option<GithubFoundPull>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct GithubGetPullParams {
    pub repository: String,
    pub number: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct GithubPullReview {
    pub id: String,
    pub author: String,
    pub verdict: String,
    pub body: String,
    pub body_truncated: bool,
    pub notes: u64,
    pub submitted_at_ms: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct GithubGetPullResult {
    pub pull: GithubFeedPull,
    pub checks_complete: bool,
    pub head: String,
    pub body: String,
    pub body_truncated: bool,
    pub reviews: Vec<GithubPullReview>,
    pub reviews_truncated: bool,
    pub notes_complete: bool,
    pub mergeable: String,
    pub methods: Vec<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct GithubListPullFilesParams {
    pub repository: String,
    pub number: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub after: Option<u64>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct GithubPullFile {
    pub path: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub previous_path: Option<String>,
    pub status: String,
    pub additions: u64,
    pub deletions: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub patch: Option<String>,
    pub patch_truncated: bool,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct GithubListPullFilesResult {
    pub items: Vec<GithubPullFile>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub head: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub next: Option<u64>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct GithubMergePullParams {
    pub request_id: String,
    pub repository: String,
    pub number: u64,
    pub head: String,
    pub method: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct GithubMergePullResult {
    pub merged: bool,
    pub commit: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct GithubCreateIssueParams {
    pub request_id: String,
    pub repository: String,
    pub title: String,
    pub body: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct GithubCreateIssueResult {
    pub issue: GithubFeedIssue,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct GithubListCommentsParams {
    pub repository: String,
    pub number: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct GithubFeedComment {
    pub id: u64,
    pub author: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub author_avatar_url: Option<String>,
    pub body: String,
    pub created_at_ms: u64,
    pub updated_at_ms: u64,
    pub url: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub likes_count: Option<u64>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct GithubListCommentsResult {
    pub items: Vec<GithubFeedComment>,
    pub truncated: bool,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct GithubAddCommentParams {
    pub repository: String,
    pub number: u64,
    pub body: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct GithubAddCommentResult {
    pub comment: GithubFeedComment,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct GithubAddReactionParams {
    pub repository: String,
    pub comment_id: u64,
    pub content: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct GithubAddReactionResult {
    pub id: u64,
    pub content: String,
    pub created: bool,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct GithubRemoveReactionParams {
    pub repository: String,
    pub comment_id: u64,
    pub reaction_id: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct GithubRemoveReactionResult {
    pub removed: bool,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum IssueStatus {
    #[serde(rename = "backlog")]
    Backlog,
    #[serde(rename = "todo")]
    Todo,
    #[serde(rename = "working")]
    Working,
    #[serde(rename = "review")]
    Review,
    #[serde(rename = "done")]
    Done,
    #[serde(rename = "canceled")]
    Canceled,
}
impl IssueStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Backlog => "backlog",
            Self::Todo => "todo",
            Self::Working => "working",
            Self::Review => "review",
            Self::Done => "done",
            Self::Canceled => "canceled",
        }
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum IssuePriority {
    #[serde(rename = "none")]
    None,
    #[serde(rename = "urgent")]
    Urgent,
    #[serde(rename = "high")]
    High,
    #[serde(rename = "medium")]
    Medium,
    #[serde(rename = "low")]
    Low,
}
impl IssuePriority {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::None => "none",
            Self::Urgent => "urgent",
            Self::High => "high",
            Self::Medium => "medium",
            Self::Low => "low",
        }
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum IssueIntent {
    #[serde(rename = "note")]
    Note,
    #[serde(rename = "plan")]
    Plan,
    #[serde(rename = "update")]
    Update,
    #[serde(rename = "question")]
    Question,
    #[serde(rename = "review")]
    Review,
    #[serde(rename = "done")]
    Done,
}
impl IssueIntent {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Note => "note",
            Self::Plan => "plan",
            Self::Update => "update",
            Self::Question => "question",
            Self::Review => "review",
            Self::Done => "done",
        }
    }
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct IssueActor {
    pub kind: String,
    pub id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub person: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct IssueExternal {
    pub source: String,
    pub reference: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct IssueAssignment {
    pub session_id: String,
    pub started_at_ms: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Issue {
    pub issue_id: String,
    pub number: u64,
    pub project_id: String,
    pub title: String,
    pub description: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description_cut: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description_source_bytes: Option<u64>,
    pub status: IssueStatus,
    pub priority: IssuePriority,
    pub labels: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parent_id: Option<String>,
    pub external: Vec<IssueExternal>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mirror_of: Option<IssueExternal>,
    pub created_by: IssueActor,
    pub created_at_ms: u64,
    pub updated_at_ms: u64,
    pub revision: u64,
    pub change_seq: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lead: Option<IssueAssignment>,
    pub helpers: Vec<IssueAssignment>,
    pub child_count: u64,
    pub done_children: u64,
    pub entry_count: u64,
    pub last_entry_at_ms: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct IssueEvent {
    pub change: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub to: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from_bytes: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub to_bytes: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from_cut: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub to_cut: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from_labels: Option<Vec<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub to_labels: Option<Vec<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub session_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reference: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub child_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub child_number: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub opened: Option<IssueOpenedValues>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct IssueDecision {
    pub session_id: String,
    pub decision_id: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct IssueEntry {
    pub entry_id: String,
    pub at_ms: u64,
    pub author: IssueActor,
    pub kind: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub body: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub body_bytes: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub body_cut: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub intent: Option<IssueIntent>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub decision: Option<IssueDecision>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub event: Option<IssueEvent>,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum IssueErrorCode {
    #[serde(rename = "invalid_request")]
    InvalidRequest,
    #[serde(rename = "issue_not_found")]
    IssueNotFound,
    #[serde(rename = "revision_moved")]
    RevisionMoved,
    #[serde(rename = "issue_closed")]
    IssueClosed,
    #[serde(rename = "issue_status_move")]
    IssueStatusMove,
    #[serde(rename = "already_linked")]
    AlreadyLinked,
    #[serde(rename = "not_linked")]
    NotLinked,
    #[serde(rename = "issue_unchanged")]
    IssueUnchanged,
    #[serde(rename = "issue_own_parent")]
    IssueOwnParent,
    #[serde(rename = "issue_link_limit_reached")]
    IssueLinkLimitReached,
    #[serde(rename = "session_not_found")]
    SessionNotFound,
    #[serde(rename = "project_issues_external")]
    ProjectIssuesExternal,
    #[serde(rename = "project_issues_not_external")]
    ProjectIssuesNotExternal,
    #[serde(rename = "issue_source_not_connected")]
    IssueSourceNotConnected,
    #[serde(rename = "issue_source_not_found")]
    IssueSourceNotFound,
    #[serde(rename = "issue_source_unauthorized")]
    IssueSourceUnauthorized,
    #[serde(rename = "issue_source_unreachable")]
    IssueSourceUnreachable,
    #[serde(rename = "not_allowed")]
    NotAllowed,
    #[serde(rename = "unavailable")]
    Unavailable,
    #[serde(rename = "issue_parent_cycle")]
    IssueParentCycle,
    #[serde(rename = "issue_parent_too_deep")]
    IssueParentTooDeep,
    #[serde(rename = "issue_parent_other_project")]
    IssueParentOtherProject,
    #[serde(rename = "issue_helper_limit_reached")]
    IssueHelperLimitReached,
    #[serde(rename = "issue_mirror_field")]
    IssueMirrorField,
    #[serde(rename = "issue_source_pending")]
    IssueSourcePending,
    #[serde(rename = "issue_source_rate_limited")]
    IssueSourceRateLimited,
    #[serde(rename = "session_not_started")]
    SessionNotStarted,
    #[serde(rename = "issue_slot_closed")]
    IssueSlotClosed,
    #[serde(rename = "issue_slot_limit_reached")]
    IssueSlotLimitReached,
    #[serde(rename = "request_reused")]
    RequestReused,
}
impl IssueErrorCode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::InvalidRequest => "invalid_request",
            Self::IssueNotFound => "issue_not_found",
            Self::RevisionMoved => "revision_moved",
            Self::IssueClosed => "issue_closed",
            Self::IssueStatusMove => "issue_status_move",
            Self::AlreadyLinked => "already_linked",
            Self::NotLinked => "not_linked",
            Self::IssueUnchanged => "issue_unchanged",
            Self::IssueOwnParent => "issue_own_parent",
            Self::IssueLinkLimitReached => "issue_link_limit_reached",
            Self::SessionNotFound => "session_not_found",
            Self::ProjectIssuesExternal => "project_issues_external",
            Self::ProjectIssuesNotExternal => "project_issues_not_external",
            Self::IssueSourceNotConnected => "issue_source_not_connected",
            Self::IssueSourceNotFound => "issue_source_not_found",
            Self::IssueSourceUnauthorized => "issue_source_unauthorized",
            Self::IssueSourceUnreachable => "issue_source_unreachable",
            Self::NotAllowed => "not_allowed",
            Self::Unavailable => "unavailable",
            Self::IssueParentCycle => "issue_parent_cycle",
            Self::IssueParentTooDeep => "issue_parent_too_deep",
            Self::IssueParentOtherProject => "issue_parent_other_project",
            Self::IssueHelperLimitReached => "issue_helper_limit_reached",
            Self::IssueMirrorField => "issue_mirror_field",
            Self::IssueSourcePending => "issue_source_pending",
            Self::IssueSourceRateLimited => "issue_source_rate_limited",
            Self::SessionNotStarted => "session_not_started",
            Self::IssueSlotClosed => "issue_slot_closed",
            Self::IssueSlotLimitReached => "issue_slot_limit_reached",
            Self::RequestReused => "request_reused",
        }
    }
}
impl nessa_product_values::ErrorCode for IssueErrorCode {
    fn code(&self) -> &'static str {
        self.as_str()
    }
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct IssuesCreateParams {
    pub request_id: String,
    #[serde(
        default,
        deserialize_with = "nessa_product_values::present",
        skip_serializing_if = "Option::is_none"
    )]
    pub owner: Option<WorkOwner>,
    pub project_id: String,
    pub title: String,
    #[serde(
        default,
        deserialize_with = "nessa_product_values::present",
        skip_serializing_if = "Option::is_none"
    )]
    pub description: Option<String>,
    #[serde(
        default,
        deserialize_with = "nessa_product_values::present",
        skip_serializing_if = "Option::is_none"
    )]
    pub priority: Option<IssuePriority>,
    #[serde(
        default,
        deserialize_with = "nessa_product_values::present",
        skip_serializing_if = "Option::is_none"
    )]
    pub labels: Option<Vec<String>>,
    #[serde(
        default,
        deserialize_with = "nessa_product_values::present",
        skip_serializing_if = "Option::is_none"
    )]
    pub parent_issue_id: Option<String>,
    #[serde(
        default,
        deserialize_with = "nessa_product_values::present",
        skip_serializing_if = "Option::is_none"
    )]
    pub external: Option<Vec<IssueExternal>>,
    #[serde(
        default,
        deserialize_with = "nessa_product_values::present",
        skip_serializing_if = "Option::is_none"
    )]
    pub lead_session_id: Option<String>,
    #[serde(
        default,
        deserialize_with = "nessa_product_values::present",
        skip_serializing_if = "Option::is_none"
    )]
    pub start_lead: Option<IssueStartLead>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct IssuesCreateResult {
    pub issue: Issue,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct IssuesListParams {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub provider_reviews_for: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub provider_discussion_for: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub if_source_revision: Option<u64>,
    #[serde(
        default,
        deserialize_with = "nessa_product_values::present",
        skip_serializing_if = "Option::is_none"
    )]
    pub owner: Option<WorkOwner>,
    #[serde(
        default,
        deserialize_with = "nessa_product_values::present",
        skip_serializing_if = "Option::is_none"
    )]
    pub project_id: Option<String>,
    #[serde(
        default,
        deserialize_with = "nessa_product_values::present",
        skip_serializing_if = "Option::is_none"
    )]
    pub status: Option<IssueStatus>,
    #[serde(
        default,
        deserialize_with = "nessa_product_values::present",
        skip_serializing_if = "Option::is_none"
    )]
    pub include_closed: Option<bool>,
    #[serde(
        default,
        deserialize_with = "nessa_product_values::present",
        skip_serializing_if = "Option::is_none"
    )]
    pub after: Option<IssueCursor>,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum ProviderReviewLifecycle {
    #[serde(rename = "draft")]
    Draft,
    #[serde(rename = "open")]
    Open,
    #[serde(rename = "closed")]
    Closed,
    #[serde(rename = "merged")]
    Merged,
    #[serde(rename = "unavailable")]
    Unavailable,
}
impl ProviderReviewLifecycle {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Draft => "draft",
            Self::Open => "open",
            Self::Closed => "closed",
            Self::Merged => "merged",
            Self::Unavailable => "unavailable",
        }
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum ProviderReviewSide {
    #[serde(rename = "before")]
    Before,
    #[serde(rename = "after")]
    After,
}
impl ProviderReviewSide {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Before => "before",
            Self::After => "after",
        }
    }
}
pub type ProviderReviewLine = u64;
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ProviderIssueDiscussion {
    pub body: String,
    pub comments: Vec<ProviderIssueComment>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ProviderIssueComment {
    pub author: String,
    pub body: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ProviderReviewDiscussion {
    pub side: ProviderReviewSide,
    pub line: ProviderReviewLine,
    pub resolved: bool,
    pub comments: Vec<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ProviderReviewFile {
    pub origin_number: u64,
    pub uploaded: bool,
    pub path: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub patch: Option<String>,
    pub discussions: Vec<ProviderReviewDiscussion>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ProviderReviewRevision {
    pub files: Vec<ProviderReviewFile>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ProviderReviewSummary {
    pub title: String,
    pub lifecycle: ProviderReviewLifecycle,
    pub revision_count: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub snapshot_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub revisions: Option<Vec<ProviderReviewRevision>>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ProviderBoardCard {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub close_token: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reviews: Option<Vec<ProviderReviewSummary>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub discussion: Option<ProviderIssueDiscussion>,
    pub issue_id: String,
    pub title: String,
    pub status: IssueStatus,
    pub native: String,
    pub labels: Vec<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ProviderBoard {
    pub source_revision: u64,
    pub more: bool,
    pub issues: Vec<ProviderBoardCard>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct IssuesListResult {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub provider_board: Option<ProviderBoard>,
    pub items: Vec<IssueCard>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub next: Option<IssueCursor>,
    pub head: IssueCursor,
    pub more: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub restarted: Option<bool>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct IssuesGetParams {
    #[serde(
        default,
        deserialize_with = "nessa_product_values::present",
        skip_serializing_if = "Option::is_none"
    )]
    pub owner: Option<WorkOwner>,
    pub issue_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub before: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct IssuesGetResult {
    pub issue: Issue,
    pub entries: Vec<IssueEntry>,
    pub more_entries: bool,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct IssuesUpdateParams {
    #[serde(
        default,
        deserialize_with = "nessa_product_values::present",
        skip_serializing_if = "Option::is_none"
    )]
    pub owner: Option<WorkOwner>,
    pub issue_id: String,
    pub if_revision: u64,
    #[serde(
        default,
        deserialize_with = "nessa_product_values::present",
        skip_serializing_if = "Option::is_none"
    )]
    pub title: Option<String>,
    #[serde(
        default,
        deserialize_with = "nessa_product_values::present",
        skip_serializing_if = "Option::is_none"
    )]
    pub description: Option<String>,
    #[serde(
        default,
        deserialize_with = "nessa_product_values::present",
        skip_serializing_if = "Option::is_none"
    )]
    pub priority: Option<IssuePriority>,
    #[serde(
        default,
        deserialize_with = "nessa_product_values::present",
        skip_serializing_if = "Option::is_none"
    )]
    pub labels: Option<Vec<String>>,
    #[serde(
        default,
        deserialize_with = "nessa_product_values::present",
        skip_serializing_if = "Option::is_none"
    )]
    pub parent_issue_id: Option<Option<String>>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct IssuesUpdateResult {
    pub issue: Issue,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct IssuesSetStatusParams {
    #[serde(
        default,
        deserialize_with = "nessa_product_values::present",
        skip_serializing_if = "Option::is_none"
    )]
    pub owner: Option<WorkOwner>,
    pub issue_id: String,
    pub if_revision: u64,
    pub action: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct IssuesSetStatusResult {
    pub issue: Issue,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct IssuesSetLeadParams {
    #[serde(
        default,
        deserialize_with = "nessa_product_values::present",
        skip_serializing_if = "Option::is_none"
    )]
    pub owner: Option<WorkOwner>,
    pub issue_id: String,
    pub if_revision: u64,
    #[serde(
        default,
        deserialize_with = "nessa_product_values::present",
        skip_serializing_if = "Option::is_none"
    )]
    pub session_id: Option<Option<String>>,
    #[serde(
        default,
        deserialize_with = "nessa_product_values::present",
        skip_serializing_if = "Option::is_none"
    )]
    pub start_lead: Option<IssueStartLead>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct IssuesSetLeadResult {
    pub issue: Issue,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct IssuesSetHelperParams {
    #[serde(
        default,
        deserialize_with = "nessa_product_values::present",
        skip_serializing_if = "Option::is_none"
    )]
    pub owner: Option<WorkOwner>,
    pub issue_id: String,
    pub if_revision: u64,
    pub session_id: String,
    pub helping: bool,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct IssuesSetHelperResult {
    pub issue: Issue,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum IssueSlotName {
    #[serde(rename = "issue.details")]
    IssueDetails,
}
impl IssueSlotName {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::IssueDetails => "issue.details",
        }
    }
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct IssuesOpenSlotParams {
    #[serde(
        default,
        deserialize_with = "nessa_product_values::present",
        skip_serializing_if = "Option::is_none"
    )]
    pub owner: Option<WorkOwner>,
    pub issue_id: String,
    pub slot: IssueSlotName,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct IssuesOpenSlotResult {
    pub issue_revision: u64,
    pub source_revision: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub page_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub page: Option<IssueSlotPage>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub transfer: Option<PluginTransfer>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct IssueSlotPage {
    pub uri: String,
    pub html: String,
    pub input_json: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub prefers_border: Option<bool>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct IssuesCallSlotParams {
    #[serde(
        default,
        deserialize_with = "nessa_product_values::present",
        skip_serializing_if = "Option::is_none"
    )]
    pub owner: Option<WorkOwner>,
    pub page: String,
    pub call: IssueSlotCall,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct IssuesCloseSlotParams {
    #[serde(
        default,
        deserialize_with = "nessa_product_values::present",
        skip_serializing_if = "Option::is_none"
    )]
    pub owner: Option<WorkOwner>,
    pub page: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct IssueSlotCall {
    pub tool: String,
    #[serde(
        default,
        deserialize_with = "nessa_product_values::present",
        skip_serializing_if = "Option::is_none"
    )]
    pub body: Option<String>,
    #[serde(
        default,
        deserialize_with = "nessa_product_values::present",
        skip_serializing_if = "Option::is_none"
    )]
    pub target: Option<IssueSlotReactionTarget>,
    #[serde(
        default,
        deserialize_with = "nessa_product_values::present",
        skip_serializing_if = "Option::is_none"
    )]
    pub reaction: Option<String>,
    #[serde(
        default,
        deserialize_with = "nessa_product_values::present",
        skip_serializing_if = "Option::is_none"
    )]
    pub on: Option<bool>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct IssueSlotReactionTarget {
    pub kind: String,
    #[serde(
        default,
        deserialize_with = "nessa_product_values::present",
        skip_serializing_if = "Option::is_none"
    )]
    pub comment: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct IssuesCallSlotResult {
    pub outcome: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub comment: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct IssuesAddCommentParams {
    pub request_id: String,
    #[serde(
        default,
        deserialize_with = "nessa_product_values::present",
        skip_serializing_if = "Option::is_none"
    )]
    pub owner: Option<WorkOwner>,
    pub issue_id: String,
    pub body: String,
    #[serde(
        default,
        deserialize_with = "nessa_product_values::present",
        skip_serializing_if = "Option::is_none"
    )]
    pub intent: Option<IssueIntent>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct IssuesAddCommentResult {
    pub entry_id: String,
    pub issue_id: String,
    pub at_ms: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct IssuesSetExternalLinkParams {
    #[serde(
        default,
        deserialize_with = "nessa_product_values::present",
        skip_serializing_if = "Option::is_none"
    )]
    pub owner: Option<WorkOwner>,
    pub issue_id: String,
    pub if_revision: u64,
    pub external: IssueExternal,
    pub linked: bool,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct IssuesSetExternalLinkResult {
    pub issue: Issue,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct IssueSyncStatus {
    pub state: String,
    pub source_revision: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_synced_at_ms: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_outcome: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_attempt_at_ms: Option<u64>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct IssuesGetSourceParams {
    #[serde(
        default,
        deserialize_with = "nessa_product_values::present",
        skip_serializing_if = "Option::is_none"
    )]
    pub owner: Option<WorkOwner>,
    pub project_id: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct IssuesSetSourceParams {
    #[serde(
        default,
        deserialize_with = "nessa_product_values::present",
        skip_serializing_if = "Option::is_none"
    )]
    pub owner: Option<WorkOwner>,
    pub project_id: String,
    pub source: IssueSource,
    #[serde(
        default,
        deserialize_with = "nessa_product_values::present",
        skip_serializing_if = "Option::is_none"
    )]
    pub if_source_revision: Option<u64>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct IssueSourceResult {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub available_provider: Option<String>,
    pub project_id: String,
    pub source: IssueSourceView,
    pub sync: IssueSyncStatus,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct IssuesSyncSourceParams {
    #[serde(
        default,
        deserialize_with = "nessa_product_values::present",
        skip_serializing_if = "Option::is_none"
    )]
    pub if_source_revision: Option<u64>,
    #[serde(
        default,
        deserialize_with = "nessa_product_values::present",
        skip_serializing_if = "Option::is_none"
    )]
    pub owner: Option<WorkOwner>,
    pub project_id: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct IssuesSyncSourceResult {
    pub status: IssueSyncStatus,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct IssueCursor {
    pub incarnation: String,
    pub change_seq: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct IssueCard {
    pub issue_id: String,
    pub number: u64,
    pub project_id: String,
    pub title: String,
    pub description_bytes: u64,
    pub status: IssueStatus,
    pub priority: IssuePriority,
    pub labels: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parent_id: Option<String>,
    pub external: Vec<IssueExternal>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mirror_of: Option<IssueExternal>,
    pub created_by: IssueActor,
    pub created_at_ms: u64,
    pub updated_at_ms: u64,
    pub revision: u64,
    pub change_seq: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lead: Option<IssueAssignment>,
    pub helpers: Vec<IssueAssignment>,
    pub child_count: u64,
    pub done_children: u64,
    pub helper_count: u64,
    pub entry_count: u64,
    pub last_entry_at_ms: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct IssueOpenedValues {
    pub title: String,
    pub description: String,
    pub description_bytes: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description_cut: Option<bool>,
    pub status: IssueStatus,
    pub priority: IssuePriority,
    pub labels: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parent_id: Option<String>,
    pub external: Vec<IssueExternal>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lead_session_id: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct IssueEntryAck {
    pub entry_id: String,
    pub issue_id: String,
    pub at_ms: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct IssuesGetTextParams {
    #[serde(
        default,
        deserialize_with = "nessa_product_values::present",
        skip_serializing_if = "Option::is_none"
    )]
    pub owner: Option<WorkOwner>,
    pub issue_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub entry_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub field: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct IssuesGetTextResult {
    pub text: String,
    pub bytes: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct IssuesFollowParams {
    pub follow_id: FollowId,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub after: Option<FollowPlace>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub owner: Option<WorkOwner>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub project_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub closed_since: Option<u64>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct IssuesFollowed {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub issue: Option<IssueCard>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source: Option<IssueSourceState>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source_unreadable: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub counts: Option<IssueCounts>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub github: Option<IssueGithubReads>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct IssueSourceState {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub available_provider: Option<String>,
    pub project_id: String,
    pub source: IssueSourceView,
    pub sync: IssueSyncStatus,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub board_revision: Option<u64>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct IssueGithubReads {
    pub reads: Vec<IssueGithubMark>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct IssueGithubMark {
    pub issue_id: String,
    pub mark: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct IssueChildrenCursor {
    pub number: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct IssuesListChildrenParams {
    pub parent_issue_id: String,
    #[serde(
        default,
        deserialize_with = "nessa_product_values::present",
        skip_serializing_if = "Option::is_none"
    )]
    pub owner: Option<WorkOwner>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub after: Option<IssueChildrenCursor>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct IssuesListChildrenResult {
    pub items: Vec<IssueCard>,
    pub complete: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub next: Option<IssueChildrenCursor>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct IssueProjectCount {
    pub project_id: String,
    pub open: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct IssueCounts {
    pub projects: Vec<IssueProjectCount>,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum IssueGithubRefresh {
    #[serde(rename = "cached")]
    Cached,
    #[serde(rename = "now")]
    Now,
}
impl IssueGithubRefresh {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Cached => "cached",
            Self::Now => "now",
        }
    }
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct IssuesGetGithubParams {
    #[serde(
        default,
        deserialize_with = "nessa_product_values::present",
        skip_serializing_if = "Option::is_none"
    )]
    pub owner: Option<WorkOwner>,
    pub issue_id: String,
    pub refresh: IssueGithubRefresh,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct IssueGithubCheck {
    pub name: String,
    pub state: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub seconds: Option<u64>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct IssueGithubPull {
    pub reference: String,
    pub title: String,
    pub state: String,
    pub roll: String,
    pub commits: u64,
    pub base: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub merged_by: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub conflicts: Option<bool>,
    pub reviewers: Vec<String>,
    pub review: String,
    pub checks: Vec<IssueGithubCheck>,
    pub checks_truncated: bool,
    pub checking: bool,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct IssueGithubIssue {
    pub reference: String,
    pub title: String,
    pub closed: bool,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct IssuesGetGithubResult {
    pub issue_id: String,
    pub read_at_ms: u64,
    pub fresh: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub retry_at_ms: Option<u64>,
    pub pull_requests: Vec<IssueGithubPull>,
    pub issues: Vec<IssueGithubIssue>,
    pub truncated: bool,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct IssueStartLead {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub agent: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum ArtifactErrorCode {
    #[serde(rename = "artifact_not_found")]
    ArtifactNotFound,
    #[serde(rename = "session_not_found")]
    SessionNotFound,
    #[serde(rename = "capabilities_refused")]
    CapabilitiesRefused,
    #[serde(rename = "comment_target_gone")]
    CommentTargetGone,
    #[serde(rename = "quota")]
    Quota,
    #[serde(rename = "rate_limited")]
    RateLimited,
    #[serde(rename = "request_reused")]
    RequestReused,
    #[serde(rename = "revision_moved")]
    RevisionMoved,
    #[serde(rename = "replace_required")]
    ReplaceRequired,
    #[serde(rename = "not_a_document")]
    NotADocument,
    #[serde(rename = "version_limit_reached")]
    VersionLimitReached,
    #[serde(rename = "attachment_not_found")]
    AttachmentNotFound,
}
impl ArtifactErrorCode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::ArtifactNotFound => "artifact_not_found",
            Self::SessionNotFound => "session_not_found",
            Self::CapabilitiesRefused => "capabilities_refused",
            Self::CommentTargetGone => "comment_target_gone",
            Self::Quota => "quota",
            Self::RateLimited => "rate_limited",
            Self::RequestReused => "request_reused",
            Self::RevisionMoved => "revision_moved",
            Self::ReplaceRequired => "replace_required",
            Self::NotADocument => "not_a_document",
            Self::VersionLimitReached => "version_limit_reached",
            Self::AttachmentNotFound => "attachment_not_found",
        }
    }
}
impl nessa_product_values::ErrorCode for ArtifactErrorCode {
    fn code(&self) -> &'static str {
        self.as_str()
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum LibraryErrorCode {
    #[serde(rename = "invalid_request")]
    InvalidRequest,
    #[serde(rename = "artifact_not_found")]
    ArtifactNotFound,
    #[serde(rename = "folder_not_found")]
    FolderNotFound,
    #[serde(rename = "project_not_found")]
    ProjectNotFound,
    #[serde(rename = "session_not_found")]
    SessionNotFound,
    #[serde(rename = "revision_moved")]
    RevisionMoved,
    #[serde(rename = "folder_cycle")]
    FolderCycle,
    #[serde(rename = "different_owner")]
    DifferentOwner,
    #[serde(rename = "type_changed")]
    TypeChanged,
    #[serde(rename = "library_limit_reached")]
    LibraryLimitReached,
    #[serde(rename = "artifact_storage_full")]
    ArtifactStorageFull,
    #[serde(rename = "link_limit_reached")]
    LinkLimitReached,
    #[serde(rename = "kept_page_limit_reached")]
    KeptPageLimitReached,
    #[serde(rename = "request_reused")]
    RequestReused,
    #[serde(rename = "unavailable")]
    Unavailable,
}
impl LibraryErrorCode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::InvalidRequest => "invalid_request",
            Self::ArtifactNotFound => "artifact_not_found",
            Self::FolderNotFound => "folder_not_found",
            Self::ProjectNotFound => "project_not_found",
            Self::SessionNotFound => "session_not_found",
            Self::RevisionMoved => "revision_moved",
            Self::FolderCycle => "folder_cycle",
            Self::DifferentOwner => "different_owner",
            Self::TypeChanged => "type_changed",
            Self::LibraryLimitReached => "library_limit_reached",
            Self::ArtifactStorageFull => "artifact_storage_full",
            Self::LinkLimitReached => "link_limit_reached",
            Self::KeptPageLimitReached => "kept_page_limit_reached",
            Self::RequestReused => "request_reused",
            Self::Unavailable => "unavailable",
        }
    }
}
impl nessa_product_values::ErrorCode for LibraryErrorCode {
    fn code(&self) -> &'static str {
        self.as_str()
    }
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct KeptPagesAddParams {
    pub request_id: String,
    pub artifact_id: ArtifactId,
    pub version: ArtifactVersion,
    pub title: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct KeptPagesRemoveParams {
    pub request_id: String,
    pub artifact_id: ArtifactId,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct KeptPagesFollowParams {
    pub follow_id: FollowId,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct KeptPage {
    pub artifact_id: ArtifactId,
    pub version: ArtifactVersion,
    pub title: String,
    pub digest: String,
    pub size: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct KeptPagesFollowed {
    pub pages: Vec<KeptPage>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ArtifactPlacement {
    pub request_id: String,
    pub artifact_id: ArtifactId,
    pub name: String,
    pub place: ArtifactPlace,
    pub revision: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ArtifactsCreateBlankParams {
    pub request_id: String,
    pub name: String,
    pub place: ArtifactPlace,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ArtifactsRenameParams {
    pub request_id: String,
    pub artifact_id: ArtifactId,
    pub if_name: String,
    pub name: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ArtifactsMoveParams {
    pub request_id: String,
    pub artifact_id: ArtifactId,
    pub place: ArtifactPlace,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ArtifactsDeleteParams {
    pub request_id: String,
    pub artifact_id: ArtifactId,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct LibraryChangeResult {
    pub request_id: String,
    pub applied: bool,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ArtifactsListSessionsParams {
    pub artifact_id: ArtifactId,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub after: Option<ListCursor>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ArtifactSession {
    pub session_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    pub made: bool,
    pub linked_at_ms: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ArtifactsListSessionsResult {
    pub artifact_id: ArtifactId,
    pub items: Vec<ArtifactSession>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub next: Option<ListCursor>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ArtifactLinkParams {
    pub request_id: String,
    pub artifact_id: ArtifactId,
    pub session_id: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ArtifactsFollowParams {
    pub follow_id: FollowId,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub session_id: Option<String>,
    pub artifact_id: ArtifactId,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ArtifactsFollowed {
    pub version: ArtifactVersion,
    pub revision: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ArtifactFolder {
    pub folder_id: ArtifactFolderId,
    pub name: String,
    pub place: ArtifactPlace,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub project_id: Option<String>,
    pub reach: ArtifactReach,
    pub revision: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct FolderPlacement {
    pub folder_id: ArtifactFolderId,
    pub name: String,
    pub place: ArtifactPlace,
    pub revision: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct FoldersListParams {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub project_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub after: Option<ListCursor>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct FoldersListResult {
    pub items: Vec<ArtifactFolder>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub next: Option<ListCursor>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct FoldersCreateParams {
    pub request_id: String,
    pub name: String,
    pub place: ArtifactPlace,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct FoldersRenameParams {
    pub request_id: String,
    pub folder_id: ArtifactFolderId,
    pub if_name: String,
    pub name: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct FoldersMoveParams {
    pub request_id: String,
    pub folder_id: ArtifactFolderId,
    pub place: ArtifactPlace,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct FoldersDeleteParams {
    pub request_id: String,
    pub folder_id: ArtifactFolderId,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct FolderChangeResult {
    pub request_id: String,
    pub folder: FolderPlacement,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum ProviderProbeErrorCode {
    #[serde(rename = "audit_unavailable")]
    AuditUnavailable,
}
impl ProviderProbeErrorCode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::AuditUnavailable => "audit_unavailable",
        }
    }
}
impl nessa_product_values::ErrorCode for ProviderProbeErrorCode {
    fn code(&self) -> &'static str {
        self.as_str()
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum WorkflowStepKind {
    #[serde(rename = "start")]
    Start,
    #[serde(rename = "script")]
    Script,
    #[serde(rename = "agent")]
    Agent,
    #[serde(rename = "if")]
    If,
    #[serde(rename = "ask")]
    Ask,
    #[serde(rename = "stop")]
    Stop,
}
impl WorkflowStepKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Start => "start",
            Self::Script => "script",
            Self::Agent => "agent",
            Self::If => "if",
            Self::Ask => "ask",
            Self::Stop => "stop",
        }
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum WorkflowWay {
    #[serde(rename = "yes")]
    Yes,
    #[serde(rename = "no")]
    No,
}
impl WorkflowWay {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Yes => "yes",
            Self::No => "no",
        }
    }
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct WorkflowStep {
    pub step_id: String,
    pub name: String,
    pub kind: WorkflowStepKind,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub code: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub session_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub place: Option<WorkflowPlace>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct WorkflowPlace {
    pub x: i64,
    pub y: i64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct WorkflowLink {
    pub from: String,
    pub to: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub when: Option<WorkflowWay>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct WorkflowStarts {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub at_ms: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cron: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub time_zone: Option<String>,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum WorkflowScheduleOff {
    #[serde(rename = "not_allowed")]
    NotAllowed,
    #[serde(rename = "unfinished")]
    Unfinished,
    #[serde(rename = "failing")]
    Failing,
    #[serde(rename = "daily_limit")]
    DailyLimit,
}
impl WorkflowScheduleOff {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::NotAllowed => "not_allowed",
            Self::Unfinished => "unfinished",
            Self::Failing => "failing",
            Self::DailyLimit => "daily_limit",
        }
    }
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct WorkflowForm {
    pub name: String,
    pub steps: Vec<WorkflowStep>,
    pub links: Vec<WorkflowLink>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub starts: Option<WorkflowStarts>,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum WorkflowMissing {
    #[serde(rename = "nothing_after_start")]
    NothingAfterStart,
    #[serde(rename = "nothing_leads_here")]
    NothingLeadsHere,
    #[serde(rename = "no_script")]
    NoScript,
    #[serde(rename = "no_words")]
    NoWords,
    #[serde(rename = "yes_leads_nowhere")]
    YesLeadsNowhere,
    #[serde(rename = "no_leads_nowhere")]
    NoLeadsNowhere,
}
impl WorkflowMissing {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::NothingAfterStart => "nothing_after_start",
            Self::NothingLeadsHere => "nothing_leads_here",
            Self::NoScript => "no_script",
            Self::NoWords => "no_words",
            Self::YesLeadsNowhere => "yes_leads_nowhere",
            Self::NoLeadsNowhere => "no_leads_nowhere",
        }
    }
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct WorkflowGap {
    pub step_id: String,
    pub missing: WorkflowMissing,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct WorkflowSummary {
    pub workflow_id: String,
    pub name: String,
    pub revision: u64,
    pub changed_at_ms: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub starts: Option<WorkflowStarts>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub next_at_ms: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub off: Option<WorkflowScheduleOff>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct WorkflowsListResult {
    pub items: Vec<WorkflowSummary>,
    pub complete: bool,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct WorkflowsGetParams {
    pub workflow_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub run_id: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct WorkflowsGetResult {
    pub workflow_id: String,
    pub revision: u64,
    pub form: WorkflowForm,
    pub gaps: Vec<WorkflowGap>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub next_at_ms: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub off: Option<WorkflowScheduleOff>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct WorkflowsSaveParams {
    pub request_id: String,
    pub workflow_id: String,
    pub form: WorkflowForm,
    pub if_revision: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct WorkflowsSaveResult {
    pub revision: u64,
    pub gaps: Vec<WorkflowGap>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct WorkflowsDeleteParams {
    pub request_id: String,
    pub workflow_id: String,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum WorkflowRunStanding {
    #[serde(rename = "running")]
    Running,
    #[serde(rename = "stopping")]
    Stopping,
    #[serde(rename = "done")]
    Done,
    #[serde(rename = "failed")]
    Failed,
    #[serde(rename = "stopped")]
    Stopped,
}
impl WorkflowRunStanding {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Running => "running",
            Self::Stopping => "stopping",
            Self::Done => "done",
            Self::Failed => "failed",
            Self::Stopped => "stopped",
        }
    }
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct WorkflowRunSummary {
    pub run_id: String,
    pub standing: WorkflowRunStanding,
    pub tries: u64,
    pub started_at_ms: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub due_at_ms: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ended_at_ms: Option<u64>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct WorkflowRunsListParams {
    pub workflow_id: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct WorkflowRunsListResult {
    pub items: Vec<WorkflowRunSummary>,
    pub complete: bool,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum WorkflowStepStanding {
    #[serde(rename = "next")]
    Next,
    #[serde(rename = "now")]
    Now,
    #[serde(rename = "asking")]
    Asking,
    #[serde(rename = "done")]
    Done,
    #[serde(rename = "passed_by")]
    PassedBy,
    #[serde(rename = "failed")]
    Failed,
    #[serde(rename = "cut_off")]
    CutOff,
}
impl WorkflowStepStanding {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Next => "next",
            Self::Now => "now",
            Self::Asking => "asking",
            Self::Done => "done",
            Self::PassedBy => "passed_by",
            Self::Failed => "failed",
            Self::CutOff => "cut_off",
        }
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum WorkflowStepFailure {
    #[serde(rename = "script_threw")]
    ScriptThrew,
    #[serde(rename = "script_too_slow")]
    ScriptTooSlow,
    #[serde(rename = "script_too_big")]
    ScriptTooBig,
    #[serde(rename = "not_json")]
    NotJson,
    #[serde(rename = "not_yes_or_no")]
    NotYesOrNo,
    #[serde(rename = "gave_too_much")]
    GaveTooMuch,
    #[serde(rename = "scripts_unavailable")]
    ScriptsUnavailable,
    #[serde(rename = "agent_unavailable")]
    AgentUnavailable,
    #[serde(rename = "agent_failed")]
    AgentFailed,
    #[serde(rename = "broken")]
    Broken,
}
impl WorkflowStepFailure {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::ScriptThrew => "script_threw",
            Self::ScriptTooSlow => "script_too_slow",
            Self::ScriptTooBig => "script_too_big",
            Self::NotJson => "not_json",
            Self::NotYesOrNo => "not_yes_or_no",
            Self::GaveTooMuch => "gave_too_much",
            Self::ScriptsUnavailable => "scripts_unavailable",
            Self::AgentUnavailable => "agent_unavailable",
            Self::AgentFailed => "agent_failed",
            Self::Broken => "broken",
        }
    }
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct WorkflowRunStep {
    pub step_id: String,
    pub standing: WorkflowStepStanding,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub way: Option<WorkflowWay>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gave: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub session_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub failure: Option<WorkflowStepFailure>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct WorkflowsFollowListParams {
    pub follow_id: FollowId,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct WorkflowRunsFollowListParams {
    pub follow_id: FollowId,
    pub workflow_id: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct WorkflowRunsFollowViewParams {
    pub follow_id: FollowId,
    pub run_id: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct WorkflowRunParams {
    pub run_id: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct WorkflowRunChangeParams {
    pub request_id: String,
    pub run_id: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct WorkflowRun {
    pub run_id: String,
    pub workflow_id: String,
    pub revision: u64,
    pub standing: WorkflowRunStanding,
    pub tries: u64,
    pub started_at_ms: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub due_at_ms: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ended_at_ms: Option<u64>,
    pub steps: Vec<WorkflowRunStep>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct WorkflowsRunScriptParams {
    pub code: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub start_json: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub steps_json: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub decides: Option<bool>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct WorkflowsRunScriptResult {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub json: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub failure: Option<WorkflowStepFailure>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct WorkflowRunsGetStepParams {
    pub run_id: String,
    pub step_id: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct WorkflowRunsGetStepResult {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub json: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct WorkflowRunsStartParams {
    pub request_id: String,
    pub run_id: String,
    pub workflow_id: String,
    pub if_revision: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub input_json: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct WorkflowRunsAnswerParams {
    pub request_id: String,
    pub run_id: String,
    pub step_id: String,
    pub yes: bool,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum WorkflowProblem {
    #[serde(rename = "too_large")]
    TooLarge,
    #[serde(rename = "name_length")]
    NameLength,
    #[serde(rename = "too_many_steps")]
    TooManySteps,
    #[serde(rename = "too_many_links")]
    TooManyLinks,
    #[serde(rename = "step_id")]
    StepId,
    #[serde(rename = "step_parts")]
    StepParts,
    #[serde(rename = "step_name_length")]
    StepNameLength,
    #[serde(rename = "words_too_long")]
    WordsTooLong,
    #[serde(rename = "script_too_long")]
    ScriptTooLong,
    #[serde(rename = "repeated_step")]
    RepeatedStep,
    #[serde(rename = "not_one_start")]
    NotOneStart,
    #[serde(rename = "link_to_nowhere")]
    LinkToNowhere,
    #[serde(rename = "repeated_link")]
    RepeatedLink,
    #[serde(rename = "wrong_way")]
    WrongWay,
    #[serde(rename = "leads_to_start")]
    LeadsToStart,
    #[serde(rename = "goes_on_after_stop")]
    GoesOnAfterStop,
    #[serde(rename = "circle")]
    Circle,
    #[serde(rename = "not_a_time")]
    NotATime,
    #[serde(rename = "too_often")]
    TooOften,
}
impl WorkflowProblem {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::TooLarge => "too_large",
            Self::NameLength => "name_length",
            Self::TooManySteps => "too_many_steps",
            Self::TooManyLinks => "too_many_links",
            Self::StepId => "step_id",
            Self::StepParts => "step_parts",
            Self::StepNameLength => "step_name_length",
            Self::WordsTooLong => "words_too_long",
            Self::ScriptTooLong => "script_too_long",
            Self::RepeatedStep => "repeated_step",
            Self::NotOneStart => "not_one_start",
            Self::LinkToNowhere => "link_to_nowhere",
            Self::RepeatedLink => "repeated_link",
            Self::WrongWay => "wrong_way",
            Self::LeadsToStart => "leads_to_start",
            Self::GoesOnAfterStop => "goes_on_after_stop",
            Self::Circle => "circle",
            Self::NotATime => "not_a_time",
            Self::TooOften => "too_often",
        }
    }
}
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct WorkflowInvalidDetails {
    pub problem: WorkflowProblem,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub step_id: Option<String>,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum WorkflowErrorCode {
    #[serde(rename = "workflow_not_found")]
    WorkflowNotFound,
    #[serde(rename = "workflow_run_not_found")]
    WorkflowRunNotFound,
    #[serde(rename = "workflow_invalid")]
    WorkflowInvalid,
    #[serde(rename = "workflow_unfinished")]
    WorkflowUnfinished,
    #[serde(rename = "workflow_running")]
    WorkflowRunning,
    #[serde(rename = "workflow_limit_reached")]
    WorkflowLimitReached,
    #[serde(rename = "workflow_run_limit_reached")]
    WorkflowRunLimitReached,
    #[serde(rename = "workflow_run_ended")]
    WorkflowRunEnded,
    #[serde(rename = "workflow_run_not_failed")]
    WorkflowRunNotFailed,
    #[serde(rename = "workflow_not_asked")]
    WorkflowNotAsked,
    #[serde(rename = "workflow_answered")]
    WorkflowAnswered,
    #[serde(rename = "workflow_session_refused")]
    WorkflowSessionRefused,
}
impl WorkflowErrorCode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::WorkflowNotFound => "workflow_not_found",
            Self::WorkflowRunNotFound => "workflow_run_not_found",
            Self::WorkflowInvalid => "workflow_invalid",
            Self::WorkflowUnfinished => "workflow_unfinished",
            Self::WorkflowRunning => "workflow_running",
            Self::WorkflowLimitReached => "workflow_limit_reached",
            Self::WorkflowRunLimitReached => "workflow_run_limit_reached",
            Self::WorkflowRunEnded => "workflow_run_ended",
            Self::WorkflowRunNotFailed => "workflow_run_not_failed",
            Self::WorkflowNotAsked => "workflow_not_asked",
            Self::WorkflowAnswered => "workflow_answered",
            Self::WorkflowSessionRefused => "workflow_session_refused",
        }
    }
}
impl nessa_product_values::ErrorCode for WorkflowErrorCode {
    fn code(&self) -> &'static str {
        self.as_str()
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum DefinitionKind {
    #[serde(rename = "agent")]
    Agent,
    #[serde(rename = "skill")]
    Skill,
}
impl DefinitionKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Agent => "agent",
            Self::Skill => "skill",
        }
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum DefinitionFormat {
    #[serde(rename = "nessa")]
    Nessa,
    #[serde(rename = "claude")]
    Claude,
    #[serde(rename = "codex")]
    Codex,
}
impl DefinitionFormat {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Nessa => "nessa",
            Self::Claude => "claude",
            Self::Codex => "codex",
        }
    }
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DefinitionSkill {
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub version: Option<u64>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DefinitionRuns {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub agent: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub effort: Option<String>,
    pub skills: Vec<DefinitionSkill>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DefinitionLook {
    pub color: String,
    pub picture: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DefinitionSummary {
    pub name: String,
    pub description: String,
    pub latest: u64,
    pub in_use: u64,
    pub archived: bool,
    pub changed_at_ms: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub look: Option<DefinitionLook>,
    pub turns: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub runs: Option<DefinitionRuns>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DefinitionVersion {
    pub version: u64,
    pub digest: String,
    pub note: String,
    pub saved_by: String,
    pub saved_at_ms: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DefinitionsListParams {
    pub kind: DefinitionKind,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub after: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DefinitionsListResult {
    pub items: Vec<DefinitionSummary>,
    pub more: bool,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DefinitionsGetParams {
    pub kind: DefinitionKind,
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub version: Option<u64>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DefinitionFileAbout {
    pub path: String,
    pub bytes: u64,
    pub digest: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DefinitionsGetResult {
    pub latest: u64,
    pub in_use: u64,
    pub archived: bool,
    pub version: DefinitionVersion,
    pub files: Vec<DefinitionFileAbout>,
    pub description: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub runs: Option<DefinitionRuns>,
    pub body_at: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DefinitionsReadFileParams {
    pub kind: DefinitionKind,
    pub name: String,
    pub version: u64,
    pub path: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from: Option<u64>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DefinitionsReadFileResult {
    pub text: String,
    pub bytes: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub next: Option<u64>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DefinitionsListVersionsParams {
    pub kind: DefinitionKind,
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub before: Option<u64>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DefinitionsListVersionsResult {
    pub items: Vec<DefinitionVersion>,
    pub more: bool,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DefinitionFileChange {
    pub path: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub keep_start: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub keep_end: Option<u64>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DefinitionsSaveParams {
    pub request_id: String,
    pub kind: DefinitionKind,
    pub name: String,
    pub files: Vec<DefinitionFileChange>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
    pub if_latest: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub base_version: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub runs: Option<DefinitionRuns>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DefinitionsSetInUseParams {
    pub request_id: String,
    pub kind: DefinitionKind,
    pub name: String,
    pub version: u64,
    pub if_in_use: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DefinitionsSetArchivedParams {
    pub request_id: String,
    pub kind: DefinitionKind,
    pub name: String,
    pub archived: bool,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DefinitionChanged {
    pub version: u64,
    pub latest: u64,
    pub in_use: u64,
    pub archived: bool,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum DefinitionFieldFate {
    #[serde(rename = "same")]
    Same,
    #[serde(rename = "changed")]
    Changed,
    #[serde(rename = "kept_aside")]
    KeptAside,
    #[serde(rename = "dropped")]
    Dropped,
}
impl DefinitionFieldFate {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Same => "same",
            Self::Changed => "changed",
            Self::KeptAside => "kept_aside",
            Self::Dropped => "dropped",
        }
    }
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DefinitionFieldReport {
    pub field: String,
    pub fate: DefinitionFieldFate,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DefinitionsConvertParams {
    pub from: DefinitionFormat,
    pub to: DefinitionFormat,
    pub text: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DefinitionsConvertResult {
    pub text: String,
    pub fields: Vec<DefinitionFieldReport>,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum DefinitionProblem {
    #[serde(rename = "missing")]
    Missing,
    #[serde(rename = "unreadable")]
    Unreadable,
    #[serde(rename = "unknown_field")]
    UnknownField,
    #[serde(rename = "path")]
    Path,
    #[serde(rename = "twice")]
    Twice,
    #[serde(rename = "too_many")]
    TooMany,
    #[serde(rename = "too_large")]
    TooLarge,
    #[serde(rename = "other_name")]
    OtherName,
}
impl DefinitionProblem {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Missing => "missing",
            Self::Unreadable => "unreadable",
            Self::UnknownField => "unknown_field",
            Self::Path => "path",
            Self::Twice => "twice",
            Self::TooMany => "too_many",
            Self::TooLarge => "too_large",
            Self::OtherName => "other_name",
        }
    }
}
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DefinitionInvalidDetails {
    pub problem: DefinitionProblem,
    pub file: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub field: Option<String>,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum DefinitionErrorCode {
    #[serde(rename = "definition_not_found")]
    DefinitionNotFound,
    #[serde(rename = "definition_version_not_found")]
    DefinitionVersionNotFound,
    #[serde(rename = "definition_skill_not_found")]
    DefinitionSkillNotFound,
    #[serde(rename = "definition_invalid")]
    DefinitionInvalid,
    #[serde(rename = "definition_changed")]
    DefinitionChanged,
    #[serde(rename = "definition_archived")]
    DefinitionArchived,
    #[serde(rename = "definitions_full")]
    DefinitionsFull,
    #[serde(rename = "definition_versions_full")]
    DefinitionVersionsFull,
    #[serde(rename = "definition_file_not_found")]
    DefinitionFileNotFound,
}
impl DefinitionErrorCode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::DefinitionNotFound => "definition_not_found",
            Self::DefinitionVersionNotFound => "definition_version_not_found",
            Self::DefinitionSkillNotFound => "definition_skill_not_found",
            Self::DefinitionInvalid => "definition_invalid",
            Self::DefinitionChanged => "definition_changed",
            Self::DefinitionArchived => "definition_archived",
            Self::DefinitionsFull => "definitions_full",
            Self::DefinitionVersionsFull => "definition_versions_full",
            Self::DefinitionFileNotFound => "definition_file_not_found",
        }
    }
}
impl nessa_product_values::ErrorCode for DefinitionErrorCode {
    fn code(&self) -> &'static str {
        self.as_str()
    }
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DefinitionsListNumbersParams {
    pub kind: DefinitionKind,
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub before: Option<u64>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DefinitionNumbers {
    pub version: u64,
    pub turns: u64,
    pub finished: u64,
    pub stopped: u64,
    pub failed: u64,
    pub turns_loaded: u64,
    pub duration_ms: u64,
    pub turns_with_tokens: u64,
    pub input_tokens: u64,
    pub output_tokens: u64,
    pub tool_calls: u64,
    pub tool_failures: u64,
    pub tool_denials: u64,
    pub last_at_ms: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DefinitionsListNumbersResult {
    pub items: Vec<DefinitionNumbers>,
    pub more: bool,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DefinitionsListTurnsParams {
    pub kind: DefinitionKind,
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub version: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub before: Option<u64>,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum DefinitionTurnOutcome {
    #[serde(rename = "finished")]
    Finished,
    #[serde(rename = "stopped")]
    Stopped,
    #[serde(rename = "failed")]
    Failed,
}
impl DefinitionTurnOutcome {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Finished => "finished",
            Self::Stopped => "stopped",
            Self::Failed => "failed",
        }
    }
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DefinitionTurn {
    pub number: u64,
    pub version: u64,
    pub session_id: String,
    pub turn_id: String,
    pub outcome: DefinitionTurnOutcome,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
    pub ended_at_ms: u64,
    pub duration_ms: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub input_tokens: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub output_tokens: Option<u64>,
    pub tool_calls: u64,
    pub tool_failures: u64,
    pub tool_denials: u64,
    pub loads: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DefinitionsListTurnsResult {
    pub items: Vec<DefinitionTurn>,
    pub more: bool,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DefinitionsSetLookParams {
    pub request_id: String,
    pub kind: DefinitionKind,
    pub name: String,
    pub look: DefinitionLook,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum DefinitionSource {
    #[serde(rename = "claude")]
    Claude,
    #[serde(rename = "codex")]
    Codex,
    #[serde(rename = "shared")]
    Shared,
}
impl DefinitionSource {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Claude => "claude",
            Self::Codex => "codex",
            Self::Shared => "shared",
        }
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum DefinitionStanding {
    #[serde(rename = "new")]
    New,
    #[serde(rename = "changed")]
    Changed,
    #[serde(rename = "same")]
    Same,
}
impl DefinitionStanding {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::New => "new",
            Self::Changed => "changed",
            Self::Same => "same",
        }
    }
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DefinitionFoundReady {
    pub name: String,
    pub description: String,
    pub standing: DefinitionStanding,
    pub latest: u64,
    pub archived: bool,
    pub fields: Vec<DefinitionFieldReport>,
    pub needs: Vec<DefinitionSkill>,
    pub left_out: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DefinitionFound {
    pub id: String,
    pub kind: DefinitionKind,
    pub source: DefinitionSource,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ready: Option<DefinitionFoundReady>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub problem: Option<DefinitionInvalidDetails>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DefinitionsListFoundParams {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub after: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DefinitionsListFoundResult {
    pub items: Vec<DefinitionFound>,
    pub more: bool,
    pub unread: Vec<DefinitionSource>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DefinitionsAddFoundParams {
    pub request_id: String,
    pub id: String,
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
    pub if_latest: u64,
}
impl From<nessa_types::app_rights::PluginRight> for PluginRight {
    fn from(right: nessa_types::app_rights::PluginRight) -> Self {
        match right {
            nessa_types::app_rights::PluginRight::SessionsRead => Self::SessionsRead,
            nessa_types::app_rights::PluginRight::SessionsChange => Self::SessionsChange,
            nessa_types::app_rights::PluginRight::SessionsReadEverywhere => {
                Self::SessionsReadEverywhere
            }
            nessa_types::app_rights::PluginRight::SessionsChangeEverywhere => {
                Self::SessionsChangeEverywhere
            }
            nessa_types::app_rights::PluginRight::IssuesRead => Self::IssuesRead,
            nessa_types::app_rights::PluginRight::IssuesChange => Self::IssuesChange,
            nessa_types::app_rights::PluginRight::IssuesReadEverywhere => {
                Self::IssuesReadEverywhere
            }
            nessa_types::app_rights::PluginRight::IssuesChangeEverywhere => {
                Self::IssuesChangeEverywhere
            }
            nessa_types::app_rights::PluginRight::ArtifactsRead => Self::ArtifactsRead,
            nessa_types::app_rights::PluginRight::ArtifactsChange => Self::ArtifactsChange,
            nessa_types::app_rights::PluginRight::ArtifactsReadEverywhere => {
                Self::ArtifactsReadEverywhere
            }
            nessa_types::app_rights::PluginRight::ArtifactsChangeEverywhere => {
                Self::ArtifactsChangeEverywhere
            }
            nessa_types::app_rights::PluginRight::RecordsRead => Self::RecordsRead,
            nessa_types::app_rights::PluginRight::RecordsChange => Self::RecordsChange,
            nessa_types::app_rights::PluginRight::WindowChange => Self::WindowChange,
            nessa_types::app_rights::PluginRight::WindowReadEverywhere => {
                Self::WindowReadEverywhere
            }
            nessa_types::app_rights::PluginRight::WindowChangeEverywhere => {
                Self::WindowChangeEverywhere
            }
            nessa_types::app_rights::PluginRight::MachinesReadEverywhere => {
                Self::MachinesReadEverywhere
            }
            nessa_types::app_rights::PluginRight::MachinesChangeEverywhere => {
                Self::MachinesChangeEverywhere
            }
            nessa_types::app_rights::PluginRight::TerminalsReadEverywhere => {
                Self::TerminalsReadEverywhere
            }
            nessa_types::app_rights::PluginRight::TerminalsChangeEverywhere => {
                Self::TerminalsChangeEverywhere
            }
            nessa_types::app_rights::PluginRight::SharingRead => Self::SharingRead,
            nessa_types::app_rights::PluginRight::SharingChange => Self::SharingChange,
            nessa_types::app_rights::PluginRight::SharingReadEverywhere => {
                Self::SharingReadEverywhere
            }
            nessa_types::app_rights::PluginRight::SharingChangeEverywhere => {
                Self::SharingChangeEverywhere
            }
            nessa_types::app_rights::PluginRight::VoiceReadEverywhere => Self::VoiceReadEverywhere,
            nessa_types::app_rights::PluginRight::VoiceChangeEverywhere => {
                Self::VoiceChangeEverywhere
            }
            nessa_types::app_rights::PluginRight::UsageReadEverywhere => Self::UsageReadEverywhere,
            nessa_types::app_rights::PluginRight::UsageChangeEverywhere => {
                Self::UsageChangeEverywhere
            }
            nessa_types::app_rights::PluginRight::AgentsRead => Self::AgentsRead,
            nessa_types::app_rights::PluginRight::AgentsChangeEverywhere => {
                Self::AgentsChangeEverywhere
            }
            nessa_types::app_rights::PluginRight::ProjectsRead => Self::ProjectsRead,
            nessa_types::app_rights::PluginRight::ProjectsChange => Self::ProjectsChange,
            nessa_types::app_rights::PluginRight::ProjectsReadEverywhere => {
                Self::ProjectsReadEverywhere
            }
            nessa_types::app_rights::PluginRight::ProjectsChangeEverywhere => {
                Self::ProjectsChangeEverywhere
            }
            nessa_types::app_rights::PluginRight::ComputeReadEverywhere => {
                Self::ComputeReadEverywhere
            }
            nessa_types::app_rights::PluginRight::ComputeChangeEverywhere => {
                Self::ComputeChangeEverywhere
            }
            nessa_types::app_rights::PluginRight::SimulatorsReadEverywhere => {
                Self::SimulatorsReadEverywhere
            }
            nessa_types::app_rights::PluginRight::SimulatorsChangeEverywhere => {
                Self::SimulatorsChangeEverywhere
            }
            nessa_types::app_rights::PluginRight::WorkflowsReadEverywhere => {
                Self::WorkflowsReadEverywhere
            }
            nessa_types::app_rights::PluginRight::WorkflowsChangeEverywhere => {
                Self::WorkflowsChangeEverywhere
            }
            nessa_types::app_rights::PluginRight::MessagesReadEverywhere => {
                Self::MessagesReadEverywhere
            }
            nessa_types::app_rights::PluginRight::Everything => Self::Everything,
        }
    }
}
impl From<PluginRight> for nessa_types::app_rights::PluginRight {
    fn from(right: PluginRight) -> Self {
        match right {
            PluginRight::SessionsRead => Self::SessionsRead,
            PluginRight::SessionsChange => Self::SessionsChange,
            PluginRight::SessionsReadEverywhere => Self::SessionsReadEverywhere,
            PluginRight::SessionsChangeEverywhere => Self::SessionsChangeEverywhere,
            PluginRight::IssuesRead => Self::IssuesRead,
            PluginRight::IssuesChange => Self::IssuesChange,
            PluginRight::IssuesReadEverywhere => Self::IssuesReadEverywhere,
            PluginRight::IssuesChangeEverywhere => Self::IssuesChangeEverywhere,
            PluginRight::ArtifactsRead => Self::ArtifactsRead,
            PluginRight::ArtifactsChange => Self::ArtifactsChange,
            PluginRight::ArtifactsReadEverywhere => Self::ArtifactsReadEverywhere,
            PluginRight::ArtifactsChangeEverywhere => Self::ArtifactsChangeEverywhere,
            PluginRight::RecordsRead => Self::RecordsRead,
            PluginRight::RecordsChange => Self::RecordsChange,
            PluginRight::WindowChange => Self::WindowChange,
            PluginRight::WindowReadEverywhere => Self::WindowReadEverywhere,
            PluginRight::WindowChangeEverywhere => Self::WindowChangeEverywhere,
            PluginRight::MachinesReadEverywhere => Self::MachinesReadEverywhere,
            PluginRight::MachinesChangeEverywhere => Self::MachinesChangeEverywhere,
            PluginRight::TerminalsReadEverywhere => Self::TerminalsReadEverywhere,
            PluginRight::TerminalsChangeEverywhere => Self::TerminalsChangeEverywhere,
            PluginRight::SharingRead => Self::SharingRead,
            PluginRight::SharingChange => Self::SharingChange,
            PluginRight::SharingReadEverywhere => Self::SharingReadEverywhere,
            PluginRight::SharingChangeEverywhere => Self::SharingChangeEverywhere,
            PluginRight::VoiceReadEverywhere => Self::VoiceReadEverywhere,
            PluginRight::VoiceChangeEverywhere => Self::VoiceChangeEverywhere,
            PluginRight::UsageReadEverywhere => Self::UsageReadEverywhere,
            PluginRight::UsageChangeEverywhere => Self::UsageChangeEverywhere,
            PluginRight::AgentsRead => Self::AgentsRead,
            PluginRight::AgentsChangeEverywhere => Self::AgentsChangeEverywhere,
            PluginRight::ProjectsRead => Self::ProjectsRead,
            PluginRight::ProjectsChange => Self::ProjectsChange,
            PluginRight::ProjectsReadEverywhere => Self::ProjectsReadEverywhere,
            PluginRight::ProjectsChangeEverywhere => Self::ProjectsChangeEverywhere,
            PluginRight::ComputeReadEverywhere => Self::ComputeReadEverywhere,
            PluginRight::ComputeChangeEverywhere => Self::ComputeChangeEverywhere,
            PluginRight::SimulatorsReadEverywhere => Self::SimulatorsReadEverywhere,
            PluginRight::SimulatorsChangeEverywhere => Self::SimulatorsChangeEverywhere,
            PluginRight::WorkflowsReadEverywhere => Self::WorkflowsReadEverywhere,
            PluginRight::WorkflowsChangeEverywhere => Self::WorkflowsChangeEverywhere,
            PluginRight::MessagesReadEverywhere => Self::MessagesReadEverywhere,
            PluginRight::Everything => Self::Everything,
        }
    }
}
