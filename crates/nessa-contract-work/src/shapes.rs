#![allow(clippy::enum_variant_names)]
use nessa_product_values::shapes::{
    ArtifactActorKind, ArtifactAnchor, ArtifactComment, ArtifactCommentCursor, ArtifactCommentId,
    ArtifactCommentReply, ArtifactFolderId, ArtifactId, ArtifactKind, ArtifactPlace,
    ArtifactVersion, ConversationArtifact, FollowId, FollowPlace, IssueSource, IssueSourceView,
    ListCursor, ReferenceKind, WorkOwner,
};
use serde::{Deserialize, Serialize};

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ArtifactReadParams {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub conversation_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub artifact_id: Option<ArtifactId>,
    pub digest: String,
    pub mime_type: String,
    pub size: u64,
    pub offset: u64,
    pub max_bytes: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ArtifactGetParams {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub conversation_id: Option<String>,
    pub artifact_id: ArtifactId,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ArtifactGetResult {
    pub artifact: ConversationArtifact,
    pub change: u64,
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
    pub at: Option<u64>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ArtifactLibraryParams {
    pub sort: ArtifactLibrarySort,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cursor: Option<ArtifactLibraryCursor>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub limit: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub channel_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub folder_id: Option<ArtifactFolderId>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reach: Option<ArtifactReach>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kind: Option<ArtifactKind>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub app: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub query: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ArtifactLibraryRow {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub conversation_id: Option<String>,
    pub artifact_id: ArtifactId,
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    pub mime_type: String,
    pub kind: ArtifactKind,
    pub size: u64,
    pub version: ArtifactVersion,
    pub digest: String,
    pub recorded_at: u64,
    pub publisher: ArtifactActorKind,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub app: Option<String>,
    pub reach: ArtifactReach,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub channel_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub place: Option<ArtifactPlace>,
    pub change: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub chat_title: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub opened_at: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub recent_at: Option<u64>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ArtifactLibraryResult {
    pub rows: Vec<ArtifactLibraryRow>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub next: Option<ArtifactLibraryCursor>,
    pub whole: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kinds: Option<Vec<ArtifactKind>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub apps: Option<Vec<String>>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ArtifactOpenedParams {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub conversation_id: Option<String>,
    pub artifact_id: ArtifactId,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ArtifactOpenedResult {
    pub marked: bool,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ArtifactVersionsParams {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub conversation_id: Option<String>,
    pub artifact_id: ArtifactId,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub after: Option<ArtifactVersion>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ArtifactVersionsResult {
    pub artifact_id: ArtifactId,
    pub versions: Vec<ConversationArtifact>,
    pub more: bool,
    pub change: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ArtifactUpload {
    pub digest: String,
    pub size: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ArtifactReviseParams {
    pub conversation_id: String,
    pub request_id: String,
    pub artifact_id: ArtifactId,
    pub base_version: ArtifactVersion,
    pub upload: ArtifactUpload,
    pub replace: bool,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ArtifactWriteResult {
    pub request_id: String,
    pub artifact_id: ArtifactId,
    pub version: ArtifactVersion,
    pub change: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ArtifactSaveParams {
    pub project_id: String,
    pub request_id: String,
    pub name: String,
    pub media_type: String,
    pub content: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ArtifactSaveResult {
    pub request_id: String,
    pub conversation_id: String,
    pub artifact_id: ArtifactId,
    pub version: ArtifactVersion,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ArtifactCommentsParams {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub conversation_id: Option<String>,
    pub artifact_id: ArtifactId,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cursor: Option<ArtifactCommentCursor>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ArtifactCommentsResult {
    pub artifact_id: ArtifactId,
    pub comments: Vec<ArtifactComment>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub next: Option<ArtifactCommentCursor>,
    pub change: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ArtifactRepliesParams {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub conversation_id: Option<String>,
    pub artifact_id: ArtifactId,
    pub comment_id: ArtifactCommentId,
    pub before: ArtifactCommentCursor,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ArtifactRepliesResult {
    pub artifact_id: ArtifactId,
    pub comment_id: ArtifactCommentId,
    pub replies: Vec<ArtifactCommentReply>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub earlier: Option<ArtifactCommentCursor>,
    pub change: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ArtifactCommentParams {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub conversation_id: Option<String>,
    pub request_id: String,
    pub artifact_id: ArtifactId,
    pub version: ArtifactVersion,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub anchor: Option<ArtifactAnchor>,
    pub text: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ArtifactReplyParams {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub conversation_id: Option<String>,
    pub request_id: String,
    pub artifact_id: ArtifactId,
    pub comment_id: ArtifactCommentId,
    pub text: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ArtifactResolveParams {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub conversation_id: Option<String>,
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
    pub change: u64,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum ArtifactChangeKind {
    #[serde(rename = "version")]
    Version,
    #[serde(rename = "comments")]
    Comments,
    #[serde(rename = "renamed")]
    Renamed,
    #[serde(rename = "moved")]
    Moved,
    #[serde(rename = "unpublished")]
    Unpublished,
}
impl ArtifactChangeKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Version => "version",
            Self::Comments => "comments",
            Self::Renamed => "renamed",
            Self::Moved => "moved",
            Self::Unpublished => "unpublished",
        }
    }
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ArtifactChanged {
    pub conversation_id: String,
    pub artifact_id: ArtifactId,
    pub kind: ArtifactChangeKind,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub version: Option<ArtifactVersion>,
    pub change: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ArtifactReadResult {
    pub offset: u64,
    pub data: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct McpAppReference {
    pub execution_id: String,
    pub tool_id: String,
    pub instance_id: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct McpReleaseAppParams {
    pub conversation_id: String,
    pub request_id: String,
    pub app: McpAppReference,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct McpSendMessageParams {
    pub conversation_id: String,
    pub request_id: String,
    pub app: McpAppReference,
    pub server: String,
    pub text: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct McpSendMessageResult {
    pub execution_id: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct McpUpdateModelContextParams {
    pub conversation_id: String,
    pub request_id: String,
    pub app: McpAppReference,
    pub server: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub structured_content_json: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct McpCallToolParams {
    pub conversation_id: String,
    pub request_id: String,
    pub app: McpAppReference,
    pub server: String,
    pub tool: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub arguments_json: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct McpCallToolResult {
    pub result_json: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct McpReadResourceParams {
    pub conversation_id: String,
    pub request_id: String,
    pub app: McpAppReference,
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
pub struct McpReadResourceResult {
    pub uri: String,
    pub mime_type: String,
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
    pub id: Option<String>,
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
    pub revision: String,
    pub id: String,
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
pub struct AppsTrustedResult {
    pub servers: Vec<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AppsUntrustParams {
    pub request_id: String,
    pub server: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AppsUntrustResult {
    pub request_id: String,
    pub applied: bool,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AppPackageAsset {
    pub path: String,
    pub bytes: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AppPackage {
    pub manifest: String,
    pub assets: Vec<AppPackageAsset>,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum AppViewPlace {
    #[serde(rename = "sidebar")]
    Sidebar,
    #[serde(rename = "pane")]
    Pane,
}
impl AppViewPlace {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Sidebar => "sidebar",
            Self::Pane => "pane",
        }
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum AppViewOpens {
    #[serde(rename = "here")]
    Here,
    #[serde(rename = "beside")]
    Beside,
}
impl AppViewOpens {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Here => "here",
            Self::Beside => "beside",
        }
    }
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AppView {
    pub id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    pub places: Vec<AppViewPlace>,
    pub opens: AppViewOpens,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AppCommand {
    pub id: String,
    pub title: String,
    pub on: Vec<ReferenceKind>,
    pub view: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AppReview {
    pub app_id: String,
    pub package_version: String,
    pub entrypoint: String,
    pub asset_count: u64,
    pub digest: String,
    pub requested_capabilities: Vec<AppRight>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub server: Option<AppServer>,
    pub desktop: Vec<AppDesktopRequest>,
    pub trust: AppTrust,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source: Option<AppSource>,
    pub views: Vec<AppView>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AppServer {
    pub entry: String,
    pub runtime: AppServerRuntime,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum AppTrust {
    #[serde(rename = "nessa")]
    Nessa,
    #[serde(rename = "team")]
    Team,
    #[serde(rename = "local")]
    Local,
    #[serde(rename = "blocked")]
    Blocked,
}
impl AppTrust {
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
pub enum AppDesktopRequest {
    #[serde(rename = "localCode")]
    LocalCode,
    #[serde(rename = "notifications")]
    Notifications,
    #[serde(rename = "tray")]
    Tray,
}
impl AppDesktopRequest {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::LocalCode => "localCode",
            Self::Notifications => "notifications",
            Self::Tray => "tray",
        }
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum AppServerRuntime {
    #[serde(rename = "node")]
    Node,
    #[serde(rename = "bun")]
    Bun,
}
impl AppServerRuntime {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Node => "node",
            Self::Bun => "bun",
        }
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum AppRight {
    #[serde(rename = "chats.read")]
    ChatsRead,
    #[serde(rename = "chats.change")]
    ChatsChange,
    #[serde(rename = "chats.read.everywhere")]
    ChatsReadEverywhere,
    #[serde(rename = "chats.change.everywhere")]
    ChatsChangeEverywhere,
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
    #[serde(rename = "workspace.change")]
    WorkspaceChange,
    #[serde(rename = "workspace.read.everywhere")]
    WorkspaceReadEverywhere,
    #[serde(rename = "workspace.change.everywhere")]
    WorkspaceChangeEverywhere,
    #[serde(rename = "devices.read.everywhere")]
    DevicesReadEverywhere,
    #[serde(rename = "devices.change.everywhere")]
    DevicesChangeEverywhere,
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
    #[serde(rename = "everything")]
    Everything,
}
impl AppRight {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::ChatsRead => "chats.read",
            Self::ChatsChange => "chats.change",
            Self::ChatsReadEverywhere => "chats.read.everywhere",
            Self::ChatsChangeEverywhere => "chats.change.everywhere",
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
            Self::WorkspaceChange => "workspace.change",
            Self::WorkspaceReadEverywhere => "workspace.read.everywhere",
            Self::WorkspaceChangeEverywhere => "workspace.change.everywhere",
            Self::DevicesReadEverywhere => "devices.read.everywhere",
            Self::DevicesChangeEverywhere => "devices.change.everywhere",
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
            Self::Everything => "everything",
        }
    }
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AppRecordCursor {
    pub revision: u64,
    pub deletions: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AppRecord {
    pub key: String,
    pub json: String,
    pub revision: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub conversation_id: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AppRecordListParams {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub prefix: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub after: Option<AppRecordCursor>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AppRecordListResult {
    pub records: Vec<AppRecord>,
    pub cursor: AppRecordCursor,
    pub more: bool,
    pub restarted: bool,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AppRecordReadParams {
    pub key: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AppRecordReadResult {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub record: Option<AppRecord>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AppRecordWriteParams {
    pub key: String,
    pub json: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub if_revision: Option<u64>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AppRecordWriteResult {
    pub revision: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AppRecordDeleteParams {
    pub key: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub if_revision: Option<u64>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AppRecordDeleteResult {
    pub deleted: bool,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum AppRecordErrorCode {
    #[serde(rename = "app_record_conflict")]
    AppRecordConflict,
    #[serde(rename = "app_records_full")]
    AppRecordsFull,
}
impl AppRecordErrorCode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::AppRecordConflict => "app_record_conflict",
            Self::AppRecordsFull => "app_records_full",
        }
    }
}
impl nessa_product_values::ErrorCode for AppRecordErrorCode {
    fn code(&self) -> &'static str {
        self.as_str()
    }
}
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AppRecordConflict {
    pub revision: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AppsStarterParams {
    pub app_id: String,
    pub package_version: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub server: Option<AppServerRuntime>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub page: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub page_transfer: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AppsPackageResult {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub package: Option<AppPackage>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub transfer: Option<AppTransfer>,
    pub review: AppReview,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AppsReviewParams {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub package: Option<AppPackage>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub transfer: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AppsInstallParams {
    pub request_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub package: Option<AppPackage>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub transfer: Option<String>,
    pub reviewed_digest: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub turned_off: Option<Vec<AppRight>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mounted_sidebar: Option<bool>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AppSetupView {
    pub step: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub project_id: Option<String>,
    pub trust: AppTrust,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct InstalledApp {
    pub app_id: String,
    pub package_version: String,
    pub digest: AppDigest,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source: Option<AppSource>,
    pub views: Vec<AppView>,
    pub commands: Vec<AppCommand>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub conversations: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub running: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mounted_sidebar: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub setup: Option<AppSetupView>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AppsSetMountedParams {
    pub request_id: String,
    pub app_id: String,
    pub sidebar: bool,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AppsPermissionsParams {
    pub app_id: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AppsPermissionsResult {
    pub requested: Vec<AppRight>,
    pub turned_off: Vec<AppRight>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AppsSetPermissionParams {
    pub request_id: String,
    pub app_id: String,
    pub permission: AppRight,
    pub on: bool,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AppsSetPermissionResult {
    pub request_id: String,
    pub turned_off: Vec<AppRight>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AppsSetMountedResult {
    pub request_id: String,
    pub app: InstalledApp,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AppsInstallResult {
    pub request_id: String,
    pub app: InstalledApp,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AppsUpdateParams {
    pub request_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub package: Option<AppPackage>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub transfer: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reviewed_digest: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub turned_off: Option<Vec<AppRight>>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AppsUpdateResult {
    pub request_id: String,
    pub review: AppReview,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub app: Option<InstalledApp>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub turned_off: Option<Vec<AppRight>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub added: Option<Vec<AppRight>>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AppsInstalledResult {
    pub apps: Vec<InstalledApp>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AppsReadParams {
    pub app_id: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AppCatalogueEntry {
    pub app_id: String,
    pub name: String,
    pub package_version: String,
    pub digest: AppDigest,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    pub trust: AppCatalogueTrust,
    pub requested_capabilities: Vec<AppRight>,
    pub desktop: Vec<AppDesktopRequest>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub replaces: Option<AppDigest>,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum AppCatalogueTrust {
    #[serde(rename = "nessa")]
    Nessa,
    #[serde(rename = "team")]
    Team,
}
impl AppCatalogueTrust {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Nessa => "nessa",
            Self::Team => "team",
        }
    }
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AppsCatalogueResult {
    pub entries: Vec<AppCatalogueEntry>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AppsCatalogueReadParams {
    pub app_id: String,
    pub digest: AppDigest,
}
pub type AppDigest = String;
pub type AppSource = String;
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AppsApproveVersionParams {
    pub request_id: String,
    pub app_id: String,
    pub digest: AppDigest,
    pub approved: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub package: Option<AppPackage>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub transfer: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AppsApproveVersionResult {
    pub request_id: String,
    pub changed: bool,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AppsBlockSourceParams {
    pub request_id: String,
    pub source: AppSource,
    pub blocked: bool,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AppsBlockSourceResult {
    pub request_id: String,
    pub ended: Vec<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AppsUninstallParams {
    pub request_id: String,
    pub app_id: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AppsUninstallResult {
    pub request_id: String,
    pub app_id: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AppsIssueCredentialParams {
    pub request_id: String,
    pub app_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub digest: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AppsIssueCredentialResult {
    pub request_id: String,
    pub app_id: String,
    pub credential_id: String,
    pub credential: String,
    pub expires_at: u64,
    pub capabilities: Vec<AppRight>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AppsRevokeCredentialsParams {
    pub request_id: String,
    pub app_id: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AppsRevokeCredentialsResult {
    pub request_id: String,
    pub app_id: String,
    pub revoked: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AppsStopParams {
    pub request_id: String,
    pub app_id: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AppsStopResult {
    pub request_id: String,
    pub app_id: String,
    pub stopped: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AppTransfer {
    pub transfer_id: String,
    pub size: u64,
    pub digest: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AppsTransferBeginParams {
    pub size: u64,
    pub digest: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AppsTransferBeginResult {
    pub transfer_id: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AppsTransferWriteParams {
    pub transfer_id: String,
    pub offset: u64,
    pub data: String,
    pub last: bool,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AppsTransferWriteResult {
    pub received: u64,
    pub complete: bool,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AppsTransferReadParams {
    pub transfer_id: String,
    pub offset: u64,
    pub max_bytes: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AppsTransferReadResult {
    pub offset: u64,
    pub data: String,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum AppsErrorCode {
    #[serde(rename = "apps_not_configured")]
    AppsNotConfigured,
    #[serde(rename = "app_package_invalid")]
    AppPackageInvalid,
    #[serde(rename = "app_package_too_large")]
    AppPackageTooLarge,
    #[serde(rename = "app_review_stale")]
    AppReviewStale,
    #[serde(rename = "app_already_installed")]
    AppAlreadyInstalled,
    #[serde(rename = "apps_limit_reached")]
    AppsLimitReached,
    #[serde(rename = "app_not_installed")]
    AppNotInstalled,
    #[serde(rename = "apps_storage_unavailable")]
    AppsStorageUnavailable,
    #[serde(rename = "apps_audit_unavailable")]
    AppsAuditUnavailable,
    #[serde(rename = "app_requests_nothing")]
    AppRequestsNothing,
    #[serde(rename = "app_credential_conflict")]
    AppCredentialConflict,
    #[serde(rename = "app_credentials_unavailable")]
    AppCredentialsUnavailable,
    #[serde(rename = "app_conversations_unavailable")]
    AppConversationsUnavailable,
    #[serde(rename = "app_transfer_not_found")]
    AppTransferNotFound,
    #[serde(rename = "app_transfer_mismatch")]
    AppTransferMismatch,
    #[serde(rename = "app_transfer_capacity")]
    AppTransferCapacity,
    #[serde(rename = "app_blocked")]
    AppBlocked,
    #[serde(rename = "app_team_rules_full")]
    AppTeamRulesFull,
    #[serde(rename = "app_source_missing")]
    AppSourceMissing,
    #[serde(rename = "app_request_conflict")]
    AppRequestConflict,
    #[serde(rename = "app_permission_not_requested")]
    AppPermissionNotRequested,
}
impl AppsErrorCode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::AppsNotConfigured => "apps_not_configured",
            Self::AppPackageInvalid => "app_package_invalid",
            Self::AppPackageTooLarge => "app_package_too_large",
            Self::AppReviewStale => "app_review_stale",
            Self::AppAlreadyInstalled => "app_already_installed",
            Self::AppsLimitReached => "apps_limit_reached",
            Self::AppNotInstalled => "app_not_installed",
            Self::AppsStorageUnavailable => "apps_storage_unavailable",
            Self::AppsAuditUnavailable => "apps_audit_unavailable",
            Self::AppRequestsNothing => "app_requests_nothing",
            Self::AppCredentialConflict => "app_credential_conflict",
            Self::AppCredentialsUnavailable => "app_credentials_unavailable",
            Self::AppConversationsUnavailable => "app_conversations_unavailable",
            Self::AppTransferNotFound => "app_transfer_not_found",
            Self::AppTransferMismatch => "app_transfer_mismatch",
            Self::AppTransferCapacity => "app_transfer_capacity",
            Self::AppBlocked => "app_blocked",
            Self::AppTeamRulesFull => "app_team_rules_full",
            Self::AppSourceMissing => "app_source_missing",
            Self::AppRequestConflict => "app_request_conflict",
            Self::AppPermissionNotRequested => "app_permission_not_requested",
        }
    }
}
impl nessa_product_values::ErrorCode for AppsErrorCode {
    fn code(&self) -> &'static str {
        self.as_str()
    }
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct McpServersRevokeParams {
    pub revision: String,
    pub id: String,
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
    pub servers: Vec<McpServerListEntry>,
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
    pub revision: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub previous_name: Option<String>,
    pub server: McpServerInput,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct McpServersRemoveParams {
    pub revision: String,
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
pub struct McpServersInspectParams {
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
pub struct McpServersInspectResult {
    pub complete: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cut: Option<McpServersInspectCut>,
    pub tools: Vec<McpInspectedTool>,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum McpServersErrorCode {
    #[serde(rename = "mcp_servers_not_configured")]
    McpServersNotConfigured,
    #[serde(rename = "mcp_servers_invalid")]
    McpServersInvalid,
    #[serde(rename = "mcp_servers_reserved_name")]
    McpServersReservedName,
    #[serde(rename = "mcp_servers_not_found")]
    McpServersNotFound,
    #[serde(rename = "mcp_servers_revision_conflict")]
    McpServersRevisionConflict,
    #[serde(rename = "mcp_servers_busy")]
    McpServersBusy,
    #[serde(rename = "mcp_servers_config_invalid")]
    McpServersConfigInvalid,
    #[serde(rename = "mcp_servers_config_too_large")]
    McpServersConfigTooLarge,
    #[serde(rename = "mcp_servers_storage_unavailable")]
    McpServersStorageUnavailable,
    #[serde(rename = "audit_unavailable")]
    AuditUnavailable,
    #[serde(rename = "mcp_servers_stopping")]
    McpServersStopping,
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
    #[serde(rename = "mcp_server_session_collision")]
    McpServerSessionCollision,
    #[serde(rename = "mcp_servers_authorization_held")]
    McpServersAuthorizationHeld,
    #[serde(rename = "mcp_servers_store_unavailable")]
    McpServersStoreUnavailable,
    #[serde(rename = "mcp_servers_registration_unsupported")]
    McpServersRegistrationUnsupported,
    #[serde(rename = "mcp_servers_discovery_failed")]
    McpServersDiscoveryFailed,
    #[serde(rename = "mcp_servers_authorization_incomplete")]
    McpServersAuthorizationIncomplete,
}
impl McpServersErrorCode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::McpServersNotConfigured => "mcp_servers_not_configured",
            Self::McpServersInvalid => "mcp_servers_invalid",
            Self::McpServersReservedName => "mcp_servers_reserved_name",
            Self::McpServersNotFound => "mcp_servers_not_found",
            Self::McpServersRevisionConflict => "mcp_servers_revision_conflict",
            Self::McpServersBusy => "mcp_servers_busy",
            Self::McpServersConfigInvalid => "mcp_servers_config_invalid",
            Self::McpServersConfigTooLarge => "mcp_servers_config_too_large",
            Self::McpServersStorageUnavailable => "mcp_servers_storage_unavailable",
            Self::AuditUnavailable => "audit_unavailable",
            Self::McpServersStopping => "mcp_servers_stopping",
            Self::McpServerStartFailed => "mcp_server_start_failed",
            Self::McpServerTimedOut => "mcp_server_timed_out",
            Self::McpServerGone => "mcp_server_gone",
            Self::McpServerMalformed => "mcp_server_malformed",
            Self::McpServerRemoteError => "mcp_server_remote_error",
            Self::McpServerUnreachable => "mcp_server_unreachable",
            Self::McpServerUnauthorized => "mcp_server_unauthorized",
            Self::McpServerInsufficientScope => "mcp_server_insufficient_scope",
            Self::McpServerSessionCollision => "mcp_server_session_collision",
            Self::McpServersAuthorizationHeld => "mcp_servers_authorization_held",
            Self::McpServersStoreUnavailable => "mcp_servers_store_unavailable",
            Self::McpServersRegistrationUnsupported => "mcp_servers_registration_unsupported",
            Self::McpServersDiscoveryFailed => "mcp_servers_discovery_failed",
            Self::McpServersAuthorizationIncomplete => "mcp_servers_authorization_incomplete",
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
pub struct ProviderCloseParams {
    pub project_id: String,
    pub provider_source_version: u64,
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
pub struct ProviderCloseResult {
    pub outcome: ProviderCloseOutcome,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ProviderProbeParams {
    #[serde(
        default,
        deserialize_with = "nessa_product_values::present",
        skip_serializing_if = "Option::is_none"
    )]
    pub binding: Option<ProviderProjectBinding>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ProviderProbeResult {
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
pub struct GithubLiveEventsParams {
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
    #[serde(rename = "github_not_configured")]
    GithubNotConfigured,
    #[serde(rename = "github_unreachable")]
    GithubUnreachable,
    #[serde(rename = "github_rejected")]
    GithubRejected,
    #[serde(rename = "github_storage_unavailable")]
    GithubStorageUnavailable,
    #[serde(rename = "github_audit_unavailable")]
    GithubAuditUnavailable,
    #[serde(rename = "github_live_unavailable")]
    GithubLiveUnavailable,
    #[serde(rename = "github_live_capacity")]
    GithubLiveCapacity,
    #[serde(rename = "vault_locked")]
    VaultLocked,
    #[serde(rename = "github_not_connected")]
    GithubNotConnected,
}
impl GithubErrorCode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::GithubNotConfigured => "github_not_configured",
            Self::GithubUnreachable => "github_unreachable",
            Self::GithubRejected => "github_rejected",
            Self::GithubStorageUnavailable => "github_storage_unavailable",
            Self::GithubAuditUnavailable => "github_audit_unavailable",
            Self::GithubLiveUnavailable => "github_live_unavailable",
            Self::GithubLiveCapacity => "github_live_capacity",
            Self::VaultLocked => "vault_locked",
            Self::GithubNotConnected => "github_not_connected",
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
pub struct GithubRepositoriesResult {
    pub repositories: Vec<GithubRepository>,
    pub complete: bool,
    pub install_url: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct GithubFeedParams {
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
    pub body: String,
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
    pub body: String,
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
pub struct GithubFeedResult {
    pub viewer_login: String,
    pub repositories: Vec<String>,
    pub issues: Vec<GithubFeedIssue>,
    pub pull_requests: Vec<GithubFeedPull>,
    pub truncated: bool,
    pub fetched_at_ms: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct GithubCommentsParams {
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
pub struct GithubCommentsResult {
    pub comments: Vec<GithubFeedComment>,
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
pub struct GithubReactCommentParams {
    pub repository: String,
    pub comment_id: u64,
    pub content: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct GithubReactCommentResult {
    pub id: u64,
    pub content: String,
    pub created: bool,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct GithubUnreactCommentParams {
    pub repository: String,
    pub comment_id: u64,
    pub reaction_id: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct GithubUnreactCommentResult {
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
    pub thread_id: String,
    pub started_at: u64,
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
    pub created_at: u64,
    pub updated_at: u64,
    pub version: u64,
    pub change_seq: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lead: Option<IssueAssignment>,
    pub helpers: Vec<IssueAssignment>,
    pub child_count: u64,
    pub done_children: u64,
    pub entry_count: u64,
    pub last_entry_at: u64,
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
    pub thread_id: Option<String>,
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
    pub thread_id: String,
    pub decision_id: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct IssueEntry {
    pub entry_id: String,
    pub at: u64,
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
    #[serde(rename = "issue_stale")]
    IssueStale,
    #[serde(rename = "issue_closed")]
    IssueClosed,
    #[serde(rename = "issue_status_move")]
    IssueStatusMove,
    #[serde(rename = "issue_already_there")]
    IssueAlreadyThere,
    #[serde(rename = "issue_not_there")]
    IssueNotThere,
    #[serde(rename = "issue_unchanged")]
    IssueUnchanged,
    #[serde(rename = "issue_own_parent")]
    IssueOwnParent,
    #[serde(rename = "issue_too_many_links")]
    IssueTooManyLinks,
    #[serde(rename = "issue_thread_not_found")]
    IssueThreadNotFound,
    #[serde(rename = "issue_project_external")]
    IssueProjectExternal,
    #[serde(rename = "issue_project_not_external")]
    IssueProjectNotExternal,
    #[serde(rename = "issue_source_not_connected")]
    IssueSourceNotConnected,
    #[serde(rename = "issue_source_not_found")]
    IssueSourceNotFound,
    #[serde(rename = "issue_source_unauthorized")]
    IssueSourceUnauthorized,
    #[serde(rename = "issue_source_unreachable")]
    IssueSourceUnreachable,
    #[serde(rename = "issue_not_permitted")]
    IssueNotPermitted,
    #[serde(rename = "issues_unavailable")]
    IssuesUnavailable,
    #[serde(rename = "issue_parent_cycle")]
    IssueParentCycle,
    #[serde(rename = "issue_parent_too_deep")]
    IssueParentTooDeep,
    #[serde(rename = "issue_parent_other_project")]
    IssueParentOtherProject,
    #[serde(rename = "issue_too_many_helpers")]
    IssueTooManyHelpers,
    #[serde(rename = "issue_mirror_field")]
    IssueMirrorField,
    #[serde(rename = "issue_source_stale")]
    IssueSourceStale,
    #[serde(rename = "issue_source_pending")]
    IssueSourcePending,
    #[serde(rename = "issue_source_rate_limited")]
    IssueSourceRateLimited,
    #[serde(rename = "issue_thread_not_started")]
    IssueThreadNotStarted,
    #[serde(rename = "issue_slot_closed")]
    IssueSlotClosed,
    #[serde(rename = "issue_slot_capacity")]
    IssueSlotCapacity,
}
impl IssueErrorCode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::InvalidRequest => "invalid_request",
            Self::IssueNotFound => "issue_not_found",
            Self::IssueStale => "issue_stale",
            Self::IssueClosed => "issue_closed",
            Self::IssueStatusMove => "issue_status_move",
            Self::IssueAlreadyThere => "issue_already_there",
            Self::IssueNotThere => "issue_not_there",
            Self::IssueUnchanged => "issue_unchanged",
            Self::IssueOwnParent => "issue_own_parent",
            Self::IssueTooManyLinks => "issue_too_many_links",
            Self::IssueThreadNotFound => "issue_thread_not_found",
            Self::IssueProjectExternal => "issue_project_external",
            Self::IssueProjectNotExternal => "issue_project_not_external",
            Self::IssueSourceNotConnected => "issue_source_not_connected",
            Self::IssueSourceNotFound => "issue_source_not_found",
            Self::IssueSourceUnauthorized => "issue_source_unauthorized",
            Self::IssueSourceUnreachable => "issue_source_unreachable",
            Self::IssueNotPermitted => "issue_not_permitted",
            Self::IssuesUnavailable => "issues_unavailable",
            Self::IssueParentCycle => "issue_parent_cycle",
            Self::IssueParentTooDeep => "issue_parent_too_deep",
            Self::IssueParentOtherProject => "issue_parent_other_project",
            Self::IssueTooManyHelpers => "issue_too_many_helpers",
            Self::IssueMirrorField => "issue_mirror_field",
            Self::IssueSourceStale => "issue_source_stale",
            Self::IssueSourcePending => "issue_source_pending",
            Self::IssueSourceRateLimited => "issue_source_rate_limited",
            Self::IssueThreadNotStarted => "issue_thread_not_started",
            Self::IssueSlotClosed => "issue_slot_closed",
            Self::IssueSlotCapacity => "issue_slot_capacity",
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
pub struct IssueCreateParams {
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
    pub parent: Option<String>,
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
    pub lead_thread_id: Option<String>,
    #[serde(
        default,
        deserialize_with = "nessa_product_values::present",
        skip_serializing_if = "Option::is_none"
    )]
    pub start_lead: Option<IssueStartLead>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct IssueCreateResult {
    pub issue: Issue,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct IssueListParams {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub provider_reviews_for: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub provider_discussion_for: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub provider_source_version: Option<u64>,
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
    pub before: Option<IssueCursor>,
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
    pub source_version: u64,
    pub more: bool,
    pub issues: Vec<ProviderBoardCard>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct IssueListResult {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub provider_board: Option<ProviderBoard>,
    pub issues: Vec<IssueCard>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub before: Option<IssueCursor>,
    pub head: IssueCursor,
    pub more: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub restarted: Option<bool>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct IssueReadParams {
    #[serde(
        default,
        deserialize_with = "nessa_product_values::present",
        skip_serializing_if = "Option::is_none"
    )]
    pub owner: Option<WorkOwner>,
    pub issue: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub before: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct IssueReadResult {
    pub issue: Issue,
    pub entries: Vec<IssueEntry>,
    pub more_entries: bool,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct IssueUpdateParams {
    #[serde(
        default,
        deserialize_with = "nessa_product_values::present",
        skip_serializing_if = "Option::is_none"
    )]
    pub owner: Option<WorkOwner>,
    pub issue: String,
    pub version: u64,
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
    pub parent: Option<Option<String>>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct IssueUpdateResult {
    pub issue: Issue,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct IssueSetStatusParams {
    #[serde(
        default,
        deserialize_with = "nessa_product_values::present",
        skip_serializing_if = "Option::is_none"
    )]
    pub owner: Option<WorkOwner>,
    pub issue: String,
    pub version: u64,
    pub action: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct IssueSetStatusResult {
    pub issue: Issue,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct IssueHandOffParams {
    #[serde(
        default,
        deserialize_with = "nessa_product_values::present",
        skip_serializing_if = "Option::is_none"
    )]
    pub owner: Option<WorkOwner>,
    pub issue: String,
    pub version: u64,
    #[serde(
        default,
        deserialize_with = "nessa_product_values::present",
        skip_serializing_if = "Option::is_none"
    )]
    pub thread_id: Option<Option<String>>,
    #[serde(
        default,
        deserialize_with = "nessa_product_values::present",
        skip_serializing_if = "Option::is_none"
    )]
    pub start_lead: Option<IssueStartLead>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct IssueHandOffResult {
    pub issue: Issue,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct IssueSetHelperParams {
    #[serde(
        default,
        deserialize_with = "nessa_product_values::present",
        skip_serializing_if = "Option::is_none"
    )]
    pub owner: Option<WorkOwner>,
    pub issue: String,
    pub version: u64,
    pub thread_id: String,
    pub helping: bool,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct IssueSetHelperResult {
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
pub struct IssueSlotParams {
    #[serde(
        default,
        deserialize_with = "nessa_product_values::present",
        skip_serializing_if = "Option::is_none"
    )]
    pub owner: Option<WorkOwner>,
    pub issue: String,
    pub slot: IssueSlotName,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct IssueSlotResult {
    pub issue_version: u64,
    pub source_version: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub page_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub page: Option<IssueSlotPage>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub transfer: Option<AppTransfer>,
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
pub struct IssueSlotCallParams {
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
pub struct IssueSlotCloseParams {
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
pub struct IssueSlotCallResult {
    pub outcome: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub comment: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct IssueCommentParams {
    #[serde(
        default,
        deserialize_with = "nessa_product_values::present",
        skip_serializing_if = "Option::is_none"
    )]
    pub owner: Option<WorkOwner>,
    pub issue: String,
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
pub struct IssueCommentResult {
    pub entry_id: String,
    pub issue_id: String,
    pub at: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct IssueLinkExternalParams {
    #[serde(
        default,
        deserialize_with = "nessa_product_values::present",
        skip_serializing_if = "Option::is_none"
    )]
    pub owner: Option<WorkOwner>,
    pub issue: String,
    pub version: u64,
    pub external: IssueExternal,
    pub linked: bool,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct IssueLinkExternalResult {
    pub issue: Issue,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct IssueSyncStatus {
    pub state: String,
    pub source_version: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_synced_at: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_outcome: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_attempt_at: Option<u64>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct IssueReadSourceParams {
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
pub struct IssueSetSourceParams {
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
    pub source_version: Option<u64>,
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
pub struct IssueSyncParams {
    #[serde(
        default,
        deserialize_with = "nessa_product_values::present",
        skip_serializing_if = "Option::is_none"
    )]
    pub provider_source_version: Option<u64>,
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
pub struct IssueSyncResult {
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
    pub created_at: u64,
    pub updated_at: u64,
    pub version: u64,
    pub change_seq: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lead: Option<IssueAssignment>,
    pub helpers: Vec<IssueAssignment>,
    pub child_count: u64,
    pub done_children: u64,
    pub helper_count: u64,
    pub entry_count: u64,
    pub last_entry_at: u64,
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
    pub lead_thread_id: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct IssueEntryAck {
    pub entry_id: String,
    pub issue_id: String,
    pub at: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct IssueReadTextParams {
    #[serde(
        default,
        deserialize_with = "nessa_product_values::present",
        skip_serializing_if = "Option::is_none"
    )]
    pub owner: Option<WorkOwner>,
    pub issue: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub entry_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub field: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct IssueReadTextResult {
    pub text: String,
    pub bytes: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct IssueFollowParams {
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
pub struct IssueFollowed {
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
pub struct IssueChildrenParams {
    pub issue: String,
    #[serde(
        default,
        deserialize_with = "nessa_product_values::present",
        skip_serializing_if = "Option::is_none"
    )]
    pub owner: Option<WorkOwner>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cursor: Option<IssueChildrenCursor>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct IssueChildrenResult {
    pub issues: Vec<IssueCard>,
    pub complete: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cursor: Option<IssueChildrenCursor>,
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
pub struct IssueReadGithubParams {
    #[serde(
        default,
        deserialize_with = "nessa_product_values::present",
        skip_serializing_if = "Option::is_none"
    )]
    pub owner: Option<WorkOwner>,
    pub issue: String,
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
pub struct IssueReadGithubResult {
    pub issue_id: String,
    pub read_at: u64,
    pub fresh: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub retry_at: Option<u64>,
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
    #[serde(rename = "conversation_not_found")]
    ConversationNotFound,
    #[serde(rename = "capabilities_refused")]
    CapabilitiesRefused,
    #[serde(rename = "comment_target_gone")]
    CommentTargetGone,
    #[serde(rename = "quota")]
    Quota,
    #[serde(rename = "rate_limited")]
    RateLimited,
    #[serde(rename = "idempotency_conflict")]
    IdempotencyConflict,
    #[serde(rename = "stale_version")]
    StaleVersion,
    #[serde(rename = "replace_required")]
    ReplaceRequired,
    #[serde(rename = "not_a_document")]
    NotADocument,
    #[serde(rename = "version_cap")]
    VersionCap,
    #[serde(rename = "attachment_not_found")]
    AttachmentNotFound,
}
impl ArtifactErrorCode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::ArtifactNotFound => "artifact_not_found",
            Self::ConversationNotFound => "conversation_not_found",
            Self::CapabilitiesRefused => "capabilities_refused",
            Self::CommentTargetGone => "comment_target_gone",
            Self::Quota => "quota",
            Self::RateLimited => "rate_limited",
            Self::IdempotencyConflict => "idempotency_conflict",
            Self::StaleVersion => "stale_version",
            Self::ReplaceRequired => "replace_required",
            Self::NotADocument => "not_a_document",
            Self::VersionCap => "version_cap",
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
    #[serde(rename = "conversation_not_found")]
    ConversationNotFound,
    #[serde(rename = "stale_change")]
    StaleChange,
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
    #[serde(rename = "links_full")]
    LinksFull,
    #[serde(rename = "request_conflict")]
    RequestConflict,
    #[serde(rename = "library_storage_unavailable")]
    LibraryStorageUnavailable,
}
impl LibraryErrorCode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::InvalidRequest => "invalid_request",
            Self::ArtifactNotFound => "artifact_not_found",
            Self::FolderNotFound => "folder_not_found",
            Self::ProjectNotFound => "project_not_found",
            Self::ConversationNotFound => "conversation_not_found",
            Self::StaleChange => "stale_change",
            Self::FolderCycle => "folder_cycle",
            Self::DifferentOwner => "different_owner",
            Self::TypeChanged => "type_changed",
            Self::LibraryLimitReached => "library_limit_reached",
            Self::ArtifactStorageFull => "artifact_storage_full",
            Self::LinksFull => "links_full",
            Self::RequestConflict => "request_conflict",
            Self::LibraryStorageUnavailable => "library_storage_unavailable",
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
pub struct ArtifactPlacement {
    pub request_id: String,
    pub artifact_id: ArtifactId,
    pub name: String,
    pub place: ArtifactPlace,
    pub change: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ArtifactCreateParams {
    pub request_id: String,
    pub name: String,
    pub place: ArtifactPlace,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ArtifactRenameParams {
    pub request_id: String,
    pub artifact_id: ArtifactId,
    pub expected_name: String,
    pub name: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ArtifactMoveParams {
    pub request_id: String,
    pub artifact_id: ArtifactId,
    pub place: ArtifactPlace,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ArtifactDeleteParams {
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
pub struct ArtifactChatsParams {
    pub artifact_id: ArtifactId,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cursor: Option<ListCursor>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ArtifactChat {
    pub conversation_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    pub made: bool,
    pub linked_at: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ArtifactChatsResult {
    pub artifact_id: ArtifactId,
    pub chats: Vec<ArtifactChat>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub next: Option<ListCursor>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ArtifactLinkParams {
    pub request_id: String,
    pub artifact_id: ArtifactId,
    pub conversation_id: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ArtifactFollowParams {
    pub follow_id: FollowId,
    pub artifact_id: ArtifactId,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ArtifactFollowed {
    pub version: ArtifactVersion,
    pub change: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ArtifactFolder {
    pub folder_id: ArtifactFolderId,
    pub name: String,
    pub place: ArtifactPlace,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub channel_id: Option<String>,
    pub reach: ArtifactReach,
    pub change: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct FolderPlacement {
    pub folder_id: ArtifactFolderId,
    pub name: String,
    pub place: ArtifactPlace,
    pub change: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct FolderListParams {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub channel_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cursor: Option<ListCursor>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct FolderListResult {
    pub folders: Vec<ArtifactFolder>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub next: Option<ListCursor>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct FolderCreateParams {
    pub request_id: String,
    pub name: String,
    pub place: ArtifactPlace,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct FolderRenameParams {
    pub request_id: String,
    pub folder_id: ArtifactFolderId,
    pub expected_name: String,
    pub name: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct FolderMoveParams {
    pub request_id: String,
    pub folder_id: ArtifactFolderId,
    pub place: ArtifactPlace,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct FolderDeleteParams {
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
impl From<nessa_types::app_rights::AppRight> for AppRight {
    fn from(right: nessa_types::app_rights::AppRight) -> Self {
        match right {
            nessa_types::app_rights::AppRight::ChatsRead => Self::ChatsRead,
            nessa_types::app_rights::AppRight::ChatsChange => Self::ChatsChange,
            nessa_types::app_rights::AppRight::ChatsReadEverywhere => Self::ChatsReadEverywhere,
            nessa_types::app_rights::AppRight::ChatsChangeEverywhere => Self::ChatsChangeEverywhere,
            nessa_types::app_rights::AppRight::IssuesRead => Self::IssuesRead,
            nessa_types::app_rights::AppRight::IssuesChange => Self::IssuesChange,
            nessa_types::app_rights::AppRight::IssuesReadEverywhere => Self::IssuesReadEverywhere,
            nessa_types::app_rights::AppRight::IssuesChangeEverywhere => {
                Self::IssuesChangeEverywhere
            }
            nessa_types::app_rights::AppRight::ArtifactsRead => Self::ArtifactsRead,
            nessa_types::app_rights::AppRight::ArtifactsChange => Self::ArtifactsChange,
            nessa_types::app_rights::AppRight::ArtifactsReadEverywhere => {
                Self::ArtifactsReadEverywhere
            }
            nessa_types::app_rights::AppRight::ArtifactsChangeEverywhere => {
                Self::ArtifactsChangeEverywhere
            }
            nessa_types::app_rights::AppRight::RecordsRead => Self::RecordsRead,
            nessa_types::app_rights::AppRight::RecordsChange => Self::RecordsChange,
            nessa_types::app_rights::AppRight::WorkspaceChange => Self::WorkspaceChange,
            nessa_types::app_rights::AppRight::WorkspaceReadEverywhere => {
                Self::WorkspaceReadEverywhere
            }
            nessa_types::app_rights::AppRight::WorkspaceChangeEverywhere => {
                Self::WorkspaceChangeEverywhere
            }
            nessa_types::app_rights::AppRight::DevicesReadEverywhere => Self::DevicesReadEverywhere,
            nessa_types::app_rights::AppRight::DevicesChangeEverywhere => {
                Self::DevicesChangeEverywhere
            }
            nessa_types::app_rights::AppRight::TerminalsReadEverywhere => {
                Self::TerminalsReadEverywhere
            }
            nessa_types::app_rights::AppRight::TerminalsChangeEverywhere => {
                Self::TerminalsChangeEverywhere
            }
            nessa_types::app_rights::AppRight::SharingRead => Self::SharingRead,
            nessa_types::app_rights::AppRight::SharingChange => Self::SharingChange,
            nessa_types::app_rights::AppRight::SharingReadEverywhere => Self::SharingReadEverywhere,
            nessa_types::app_rights::AppRight::SharingChangeEverywhere => {
                Self::SharingChangeEverywhere
            }
            nessa_types::app_rights::AppRight::VoiceReadEverywhere => Self::VoiceReadEverywhere,
            nessa_types::app_rights::AppRight::VoiceChangeEverywhere => Self::VoiceChangeEverywhere,
            nessa_types::app_rights::AppRight::UsageReadEverywhere => Self::UsageReadEverywhere,
            nessa_types::app_rights::AppRight::UsageChangeEverywhere => Self::UsageChangeEverywhere,
            nessa_types::app_rights::AppRight::AgentsRead => Self::AgentsRead,
            nessa_types::app_rights::AppRight::AgentsChangeEverywhere => {
                Self::AgentsChangeEverywhere
            }
            nessa_types::app_rights::AppRight::ProjectsRead => Self::ProjectsRead,
            nessa_types::app_rights::AppRight::ProjectsChange => Self::ProjectsChange,
            nessa_types::app_rights::AppRight::ProjectsReadEverywhere => {
                Self::ProjectsReadEverywhere
            }
            nessa_types::app_rights::AppRight::ProjectsChangeEverywhere => {
                Self::ProjectsChangeEverywhere
            }
            nessa_types::app_rights::AppRight::ComputeReadEverywhere => Self::ComputeReadEverywhere,
            nessa_types::app_rights::AppRight::ComputeChangeEverywhere => {
                Self::ComputeChangeEverywhere
            }
            nessa_types::app_rights::AppRight::Everything => Self::Everything,
        }
    }
}
impl From<AppRight> for nessa_types::app_rights::AppRight {
    fn from(right: AppRight) -> Self {
        match right {
            AppRight::ChatsRead => Self::ChatsRead,
            AppRight::ChatsChange => Self::ChatsChange,
            AppRight::ChatsReadEverywhere => Self::ChatsReadEverywhere,
            AppRight::ChatsChangeEverywhere => Self::ChatsChangeEverywhere,
            AppRight::IssuesRead => Self::IssuesRead,
            AppRight::IssuesChange => Self::IssuesChange,
            AppRight::IssuesReadEverywhere => Self::IssuesReadEverywhere,
            AppRight::IssuesChangeEverywhere => Self::IssuesChangeEverywhere,
            AppRight::ArtifactsRead => Self::ArtifactsRead,
            AppRight::ArtifactsChange => Self::ArtifactsChange,
            AppRight::ArtifactsReadEverywhere => Self::ArtifactsReadEverywhere,
            AppRight::ArtifactsChangeEverywhere => Self::ArtifactsChangeEverywhere,
            AppRight::RecordsRead => Self::RecordsRead,
            AppRight::RecordsChange => Self::RecordsChange,
            AppRight::WorkspaceChange => Self::WorkspaceChange,
            AppRight::WorkspaceReadEverywhere => Self::WorkspaceReadEverywhere,
            AppRight::WorkspaceChangeEverywhere => Self::WorkspaceChangeEverywhere,
            AppRight::DevicesReadEverywhere => Self::DevicesReadEverywhere,
            AppRight::DevicesChangeEverywhere => Self::DevicesChangeEverywhere,
            AppRight::TerminalsReadEverywhere => Self::TerminalsReadEverywhere,
            AppRight::TerminalsChangeEverywhere => Self::TerminalsChangeEverywhere,
            AppRight::SharingRead => Self::SharingRead,
            AppRight::SharingChange => Self::SharingChange,
            AppRight::SharingReadEverywhere => Self::SharingReadEverywhere,
            AppRight::SharingChangeEverywhere => Self::SharingChangeEverywhere,
            AppRight::VoiceReadEverywhere => Self::VoiceReadEverywhere,
            AppRight::VoiceChangeEverywhere => Self::VoiceChangeEverywhere,
            AppRight::UsageReadEverywhere => Self::UsageReadEverywhere,
            AppRight::UsageChangeEverywhere => Self::UsageChangeEverywhere,
            AppRight::AgentsRead => Self::AgentsRead,
            AppRight::AgentsChangeEverywhere => Self::AgentsChangeEverywhere,
            AppRight::ProjectsRead => Self::ProjectsRead,
            AppRight::ProjectsChange => Self::ProjectsChange,
            AppRight::ProjectsReadEverywhere => Self::ProjectsReadEverywhere,
            AppRight::ProjectsChangeEverywhere => Self::ProjectsChangeEverywhere,
            AppRight::ComputeReadEverywhere => Self::ComputeReadEverywhere,
            AppRight::ComputeChangeEverywhere => Self::ComputeChangeEverywhere,
            AppRight::Everything => Self::Everything,
        }
    }
}
