pub const MAX_CONNECTIONS: usize = 64;
pub const MAX_WAITING_EVENTS: usize = 256;
pub const MAX_PRESENCE_BYTES: usize = 1024;
pub const CHANGE_PER_DOCUMENT: usize = 2;
pub const FIRST_OUTSIDE_WRITER: u32 = 1 << 31;
pub const MAX_NEW_OUTSIDE_WRITERS: usize = 8;
pub const MAX_OUTSIDE_SHOWN: usize = 256;
pub const STATE_PER_DOCUMENT: usize = 2;
pub const STATE_PER_CHANGE: usize = 16;
pub const SPLICE_STATE_BYTES: usize = 128;
pub const COPY_AFTER_CHANGES: u64 = 512;
pub const COPY_AFTER_BYTES: u64 = 1024 * 1024;

pub fn is_live_document(media_type: &str) -> bool {
    media_type == "text/markdown"
}

pub fn change_fits(waiting_bytes: usize, added_bytes: usize, document_bytes: usize) -> bool {
    fits(
        waiting_bytes,
        added_bytes,
        document_bytes.saturating_mul(CHANGE_PER_DOCUMENT),
    )
}

pub fn fits(document_bytes: usize, added_bytes: usize, limit: usize) -> bool {
    document_bytes
        .checked_add(added_bytes)
        .is_some_and(|total| total <= limit)
}

pub fn state_growth(change_bytes: usize) -> usize {
    change_bytes.saturating_mul(STATE_PER_CHANGE)
}

pub fn splice_growth(inserted_bytes: usize, splices: usize) -> usize {
    inserted_bytes.saturating_add(splices.saturating_mul(SPLICE_STATE_BYTES))
}

pub fn state_fits(state_bytes: usize, document_bytes: usize) -> bool {
    state_bytes <= document_bytes.saturating_mul(STATE_PER_DOCUMENT)
}

pub fn adds_only_as<W: Copy, P: PartialEq>(
    person: &P,
    writers: &[W],
    holder: impl Fn(W) -> Option<P>,
) -> bool {
    writers
        .iter()
        .all(|writer| holder(*writer).is_some_and(|held_by| held_by == *person))
}

pub fn number_from(drawn: u32, is_person: bool) -> u32 {
    let half = FIRST_OUTSIDE_WRITER / 2;
    if is_person {
        half + drawn % half
    } else {
        (drawn % half).max(1)
    }
}

pub fn is_outside(writer: u32) -> bool {
    writer >= FIRST_OUTSIDE_WRITER
}

pub fn copy_is_due(changes: u64, bytes: u64) -> bool {
    changes >= COPY_AFTER_CHANGES || bytes >= COPY_AFTER_BYTES
}
