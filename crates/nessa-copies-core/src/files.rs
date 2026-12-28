pub const PART_BYTES: u64 = 8 * 1024 * 1024;
pub const MOST_FILE_BYTES: u64 = 64 * 1024 * 1024;
pub const MOST_PARTS: u32 = 256;
pub const MOST_DETAILS_BYTES: usize = 32 * 1024;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Room {
    pub parts: u32,
    pub details: usize,
}

pub fn parts_of(bytes: u64) -> Option<u32> {
    if bytes == 0 || bytes > MOST_FILE_BYTES {
        return None;
    }
    u32::try_from(bytes.div_ceil(PART_BYTES)).ok()
}

pub fn first_that_fits(oldest_first: &[Room], room: Room) -> Option<usize> {
    let mut left = room;
    let mut first = None;
    for (index, one) in oldest_first.iter().enumerate().rev() {
        let (Some(parts), Some(details)) = (
            left.parts.checked_sub(one.parts),
            left.details.checked_sub(one.details),
        ) else {
            break;
        };
        left = Room { parts, details };
        first = Some(index);
    }
    first
}
