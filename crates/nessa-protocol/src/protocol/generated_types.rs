//! Generated from `protocol/schemas/v1/*.json` — do not edit by hand.
//!
//! **Source of truth:** `protocol/schemas/v1/` (payload shapes).
//! Regenerate: `pnpm protocol:generate`
//!
//! Envelope helpers (`RequestFrame` encode/decode) stay hand-written in
//! `frames.rs`; this file is the payload/type catalog only.

#![allow(dead_code)]

use serde::{Deserialize, Serialize};
use serde_json::Value;

use nessa_product_values::Applied;

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ClientInfo {
    /// Client application or instance identifier.
    pub id: String,
    /// Client software version.
    pub version: String,
    /// Runtime or host platform. Use other when none applies.
    pub platform: ClientPlatform,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum ClientPlatform {
    #[serde(rename = "node")]
    Node,
    #[serde(rename = "browser")]
    Browser,
    #[serde(rename = "macos")]
    Macos,
    #[serde(rename = "linux")]
    Linux,
    #[serde(rename = "windows")]
    Windows,
    #[serde(rename = "other")]
    Other,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum ClientRole {
    #[serde(rename = "surface")]
    Surface,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct GatewayError {
    /// Machine-readable error identifier.
    pub code: String,
    /// Server-provided explanation of the rejection.
    pub message: String,
    /// Whether the refused call may have happened: no when nothing did, unknown when it may have.
    pub applied: Applied,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    /// Optional structured context; its shape depends on the error code.
    pub details: Option<serde_json::Value>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Deserialize, Serialize)]
pub struct HealthParams {}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct HealthResult {
    /// Whether the health probe succeeded.
    pub ok: bool,
    /// Current runtime availability reported by the gateway.
    pub runtime_status: RuntimeStatus,
    /// Time since server startup in milliseconds.
    pub uptime_ms: i64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    /// Read-only namespace webhook status when configured. No recipient, credential or conversation identifiers are disclosed.
    pub webhook: Option<WebhookStatus>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum RuntimeStatus {
    #[serde(rename = "ready")]
    Ready,
    #[serde(rename = "starting")]
    Starting,
    #[serde(rename = "unavailable")]
    Unavailable,
    #[serde(rename = "error")]
    Error,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum Scope {
    #[serde(rename = "server.read")]
    ServerRead,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum ShortcutAction {
    #[serde(rename = "panel.summon")]
    PanelSummon,
    #[serde(rename = "panel.newTab")]
    PanelNewTab,
    #[serde(rename = "panel.closeTab")]
    PanelCloseTab,
    #[serde(rename = "panel.activateTab")]
    PanelActivateTab,
    #[serde(rename = "panel.previousTab")]
    PanelPreviousTab,
    #[serde(rename = "panel.nextTab")]
    PanelNextTab,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ShortcutArgs {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    /// Zero-based index among open tabs.
    pub index: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    /// Preferred later: pin a binding to a conversation id when open.
    pub conversation_id: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ShortcutBinding {
    /// Tauri-style accelerator, e.g. CmdOrCtrl+Shift+D.
    pub keys: String,
    /// Action requested when the binding fires.
    pub action: ShortcutAction,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    /// Optional action-specific arguments.
    pub args: Option<ShortcutArgs>,
    /// Context in which the binding applies.
    pub scope: ShortcutScope,
    /// Surface on which the binding applies.
    pub surface: ShortcutSurface,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum ShortcutScope {
    #[serde(rename = "global")]
    Global,
    #[serde(rename = "focused")]
    Focused,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ShortcutsDocument {
    /// Shortcut document format version.
    pub version: i64,
    /// Ordered keyboard bindings supplied by the server.
    pub bindings: Vec<ShortcutBinding>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum ShortcutSurface {
    #[serde(rename = "desktop")]
    Desktop,
    #[serde(rename = "browser")]
    Browser,
    #[serde(rename = "*")]
    Any,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SurfaceInfo {
    /// Kind of user-facing surface.
    pub kind: SurfaceKind,
    /// Identifier distinguishing instances of this surface.
    pub instance: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum SurfaceKind {
    #[serde(rename = "panel")]
    Panel,
    #[serde(rename = "web")]
    Web,
    #[serde(rename = "desktop")]
    Desktop,
    #[serde(rename = "cli")]
    Cli,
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
pub enum WebhookPendingOutcome {
    #[serde(rename = "none")]
    None,
    #[serde(rename = "unposted")]
    Unposted,
    #[serde(rename = "response")]
    Response,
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

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct WebhookStatus {
    pub pending_outcome: WebhookPendingOutcome,
    pub native_mutations: WebhookNativeMutations,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    /// Most recent non-attempt refusal in this process; it can remain after progress and is not current authority or a delivery outcome.
    pub last_refusal: Option<WebhookRefusal>,
}
pub fn wire_shape_applied(value: &Value) -> bool {
    value
        .as_str()
        .is_some_and(|text| ["no", "unknown"].contains(&text))
}
pub fn wire_shape_gateway_error(value: &Value) -> bool {
    value.as_object().is_some_and(|object| {
        object.get("code").is_some_and(|field| {
            let _ = field;
            field.as_str().is_some_and(|text| text.chars().count() >= 1)
        }) && object.get("message").is_some_and(|field| {
            let _ = field;
            field.is_string()
        }) && object.get("applied").is_some_and(|field| {
            let _ = field;
            wire_shape_applied(field)
        }) && object.get("details").is_none_or(|field| {
            let _ = field;
            true
        }) && object
            .keys()
            .all(|key| ["code", "message", "applied", "details"].contains(&key.as_str()))
    })
}
pub fn wire_shape_res_frame(value: &Value) -> bool {
    value.as_object().is_some_and(|object| {
        object.get("type").is_some_and(|field| {
            let _ = field;
            field.as_str() == Some("res")
        }) && object.get("id").is_some_and(|field| {
            let _ = field;
            field.as_str().is_some_and(|text| text.chars().count() >= 1)
        }) && object.get("ok").is_some_and(|field| {
            let _ = field;
            field.is_boolean()
        }) && object.get("payload").is_none_or(|field| {
            let _ = field;
            true
        }) && object.get("error").is_none_or(|field| {
            let _ = field;
            wire_shape_gateway_error(field)
        }) && object
            .keys()
            .all(|key| ["type", "id", "ok", "payload", "error"].contains(&key.as_str()))
    })
}
pub fn wire_shape_event_frame(value: &Value) -> bool {
    value.as_object().is_some_and(|object| {
        object.get("type").is_some_and(|field| {
            let _ = field;
            field.as_str() == Some("event")
        }) && object.get("event").is_some_and(|field| {
            let _ = field;
            field.as_str().is_some_and(|text| text.chars().count() >= 1)
        }) && object.get("payload").is_some_and(|field| {
            let _ = field;
            true
        }) && object.get("seq").is_some_and(|field| {
            let _ = field;
            field.as_u64().is_some()
        }) && object.get("stateVersion").is_some_and(|field| {
            let _ = field;
            field.as_u64().is_some()
        }) && object
            .keys()
            .all(|key| ["type", "event", "payload", "seq", "stateVersion"].contains(&key.as_str()))
    })
}

/// Schema-derived response presence agreement; index = ok*4 + payload*2 + error.
pub const RESPONSE_PRESENCE: [bool; 8] = [false, true, false, false, false, false, true, false];
