pub const MAX_CONNECTIONS: usize = 64;
pub const MAX_JOINED: usize = 32;
pub const MAX_UNREAD_BYTES: usize = 32 * 1024 * 1024;
pub const MAX_WAITING_EVENTS: usize = 256;
pub const MAX_PRESENCE_BYTES: usize = 1024;
pub const CHANGE_PER_DOCUMENT: usize = 2;
pub const MAX_NEW_OUTSIDE_WRITERS: usize = 8;
pub const MAX_OUTSIDE_SHOWN: usize = 256;
pub const STATE_PER_DOCUMENT: usize = 2;
pub const FIRST_PERSON_NUMBER: u32 = 1 << 30;
pub const COPY_AFTER_CHANGES: u64 = 512;
pub const COPY_AFTER_BYTES: u64 = 1024 * 1024;

pub fn is_live_document(media_type: &str) -> bool {
    media_type == "text/markdown"
}

pub fn fits(document_bytes: usize, added_bytes: usize, limit: usize) -> bool {
    document_bytes
        .checked_add(added_bytes)
        .is_some_and(|total| total <= limit)
}

pub fn number_from(drawn: u32, is_person: bool) -> u32 {
    let own = drawn % FIRST_PERSON_NUMBER;
    if is_person {
        FIRST_PERSON_NUMBER + own
    } else {
        own.max(1)
    }
}

pub fn is_person_number(number: u32) -> bool {
    number >= FIRST_PERSON_NUMBER
}

pub fn copy_is_due(changes: u64, bytes: u64) -> bool {
    changes >= COPY_AFTER_CHANGES || bytes >= COPY_AFTER_BYTES
}
