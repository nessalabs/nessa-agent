//! Bounds the constructors in this crate enforce.
//!
//! Each constant is the one cap for that value. A read, a screenshot, a
//! publication, an act batch, and a history stack name a remainder or keep a
//! fixed window, so a caller can tell a partial answer from a whole one.

use std::time::Duration;

/// Most bytes of page text one read returns.
pub const MAX_READ_TEXT_BYTES: usize = 48 * 1024;

/// Most accessibility elements one read returns.
pub const MAX_READ_ELEMENTS: usize = 200;

/// Most bytes in one element role or accessible name.
pub const MAX_ELEMENT_FIELD_BYTES: usize = 400;

/// Most bytes of an isolated-world evaluation result.
pub const MAX_EVAL_BYTES: usize = 48 * 1024;

/// Most bytes of a screenshot the bridge will carry.
pub const MAX_SCREENSHOT_BYTES: usize = 1_500_000;

/// Longest edge, in pixels, of a screenshot the bridge will carry.
pub const MAX_SCREENSHOT_LONG_EDGE_PX: u32 = 2_000;

/// Most tabs one window publication lists.
pub const MAX_PUBLISHED_TABS: usize = 32;

/// Most steps one act batch carries.
pub const MAX_ACT_STEPS: usize = 16;

/// Most bytes typed by one act step.
pub const MAX_TYPE_BYTES: usize = 4_000;

/// Most bytes of a key name in one press step.
pub const MAX_KEY_BYTES: usize = 32;

/// Most bytes of a select value.
pub const MAX_SELECT_BYTES: usize = 400;

/// Most bytes of a request id.
pub const MAX_REQUEST_ID_BYTES: usize = 64;

/// Most bytes of a search template.
pub const MAX_TEMPLATE_BYTES: usize = 2_048;

/// How long the desktop has to start what one bridge request asks for.
///
/// The request carries this time, and the desktop counts it from the moment
/// the request arrives. It is shorter than [`BRIDGE_ANSWER_WAIT`], so the
/// caller gives up only after the desktop has dropped the request.
pub const BRIDGE_ALLOWANCE: Duration = Duration::from_secs(2);

/// How long the caller waits for the answer to one bridge request.
pub const BRIDGE_ANSWER_WAIT: Duration = Duration::from_secs(3);

const _: () = assert!(BRIDGE_ALLOWANCE.as_millis() < BRIDGE_ANSWER_WAIT.as_millis());

/// Most bytes of a search query before it is encoded.
pub const MAX_QUERY_BYTES: usize = 2_000;

/// Most entries one tab's history stack keeps. Older entries are dropped.
pub const MAX_HISTORY_ENTRIES: usize = 50;

/// Most characters in the organization label on a policy snapshot.
pub const MAX_ORG_LABEL_CHARS: usize = 200;

/// Most bytes of a download's suggested file name.
pub const MAX_DOWNLOAD_NAME_BYTES: usize = 255;

/// Most bytes of a download handoff destination.
pub const MAX_DOWNLOAD_DESTINATION_BYTES: usize = 1_024;

/// Most bytes of a client-certificate subject the auth hook names.
pub const MAX_CERTIFICATE_NAME_BYTES: usize = 200;

/// Most bytes of an isolated-world name.
pub const MAX_WORLD_NAME_BYTES: usize = 64;
