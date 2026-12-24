//! Shared typed payloads, shortcuts, and wire frames generated from protocol schemas.
mod defaults;
mod encode;
mod frames;
mod generated_types;
mod json;
pub use defaults::default_shortcuts;
pub use encode::{error_message, LISTED_ROOM_BYTES, MAX_PAYLOAD_BYTES};
pub use frames::{EventFrame, OutgoingMessage, RequestFrame, ResponseFrame};
pub use generated_types::{
    ClientInfo, ClientPlatform, ClientRole, GatewayError, Scope, ShortcutAction, ShortcutArgs,
    ShortcutBinding, ShortcutScope, ShortcutSurface, ShortcutsDocument, SurfaceInfo, SurfaceKind,
};
pub use json::{unique_envelope, unique_value};
