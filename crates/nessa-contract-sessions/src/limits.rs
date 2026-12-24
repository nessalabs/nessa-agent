pub const BACKGROUND_TASK_ID_PATTERN: &str = "^[A-Za-z0-9_-]+$";
pub const MIN_BACKGROUND_TASK_ID_CHARACTERS: usize = 1;
pub const MAX_BACKGROUND_TASK_ID_CHARACTERS: usize = 128;
pub const TRANSCRIPT_STATES: &[&str] = &[
    "not_loaded",
    "partial",
    "complete_empty",
    "complete",
    "stale",
    "unknown",
];
pub const MAX_RECORD_PAGE_RECORDS: usize = 16;
pub const MAX_RECORD_PAGE_PAYLOAD_BYTES: usize = 65546;
pub const MAX_REVIEW_RANGE_BYTES: usize = 32768;
pub const MAX_LISTED_REVIEWS: usize = 144;
pub const MAX_LISTED_CONVERSATIONS: usize = 500;
pub const MAX_REVIEW_ENTRY_TOOL_NAME_BYTES: usize = 64;
pub const MAX_QUESTION_ENTRY_MESSAGE_BYTES: usize = 48;
pub const MAX_VOICE_READ_PATH_CHARACTERS: usize = 1024;
pub const MAX_VOICE_READ_QUERY_CHARACTERS: usize = 200;
pub const MAX_VOICE_READ_OFFSET: usize = 9007199254740991;
pub const MIN_EVENT_SUBSCRIPTION_KINDS: usize = 1;
pub const MAX_EVENT_SUBSCRIPTION_KINDS: usize = 5;
pub const UNIQUE_EVENT_SUBSCRIPTION_KINDS: bool = true;
pub const NON_NULL_EVENT_SUBSCRIPTION_OPTIONS: &[&str] = &["after", "replay", "kinds"];
