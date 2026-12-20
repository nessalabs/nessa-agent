//! Pure transcript and earlier-turns pagination cursor math.

/// Default byte budget for one transcript page.
pub const TRANSCRIPT_PAGE_BYTES: usize = 30 * 1024;
/// Maximum number of turns scanned per transcript page before pausing with a
/// continuation cursor.
pub const MAX_TRANSCRIPT_SCAN: usize = 256;
/// Maximum number of turns listed on one page of earlier turns.
pub const MAX_EARLIER_PAGE_TURNS: usize = 128;

/// Error returned when a pagination cursor is out of range.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InvalidCursor;

/// Resolves the exclusive upper bound `end` for a reverse transcript page over
/// `copied_len + records_len` total turns.
pub fn resolve_transcript_end(
    copied_len: usize,
    records_len: usize,
    before: Option<u64>,
) -> Result<usize, InvalidCursor> {
    let total = copied_len.checked_add(records_len).ok_or(InvalidCursor)?;
    let total_u64 = total as u64;
    let end = before.unwrap_or(total_u64);
    if end > total_u64 {
        return Err(InvalidCursor);
    }
    usize::try_from(end).map_err(|_| InvalidCursor)
}

/// Decision returned by [`TranscriptPageStepper`] when visiting a candidate
/// turn index during reverse pagination.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PageStep {
    /// Continue scanning / emit this turn.
    Continue,
    /// Stop pagination and return `next` as the continuation cursor.
    Stop {
        /// Exclusive upper bound for the next page.
        next: u64,
    },
}

/// Pure reverse-pagination stepper enforcing turn-count, scan-count, and
/// byte-budget limits without overlapping or skipping indices.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TranscriptPageStepper {
    limit: usize,
    max_scan: usize,
    remaining_bytes: usize,
    emitted: usize,
    scanned: usize,
}

impl TranscriptPageStepper {
    /// Creates a new stepper with the given `limit`, `max_scan`, and `page_bytes`.
    pub const fn new(limit: usize, max_scan: usize, page_bytes: usize) -> Self {
        Self {
            limit,
            max_scan,
            remaining_bytes: page_bytes,
            emitted: 0,
            scanned: 0,
        }
    }

    /// Creates a stepper using the default transcript page byte budget and scan
    /// cap, saturating `limit` to `usize::MAX` on narrower targets.
    pub fn for_transcript(limit: u64) -> Self {
        Self::new(
            usize::try_from(limit).unwrap_or(usize::MAX),
            MAX_TRANSCRIPT_SCAN,
            TRANSCRIPT_PAGE_BYTES,
        )
    }

    /// Checks whether scanning `index` (from `(0..end).rev()`) should stop due
    /// to `limit` or `max_scan`. Must be called once per loop iteration before
    /// inspecting the turn at `index`.
    pub fn before_visit(&mut self, index: usize) -> PageStep {
        if self.emitted == self.limit || self.scanned == self.max_scan {
            return PageStep::Stop {
                next: (index as u64).saturating_add(1),
            };
        }
        self.scanned = self.scanned.saturating_add(1);
        PageStep::Continue
    }

    /// Attempts to accept a turn of `size` bytes at `index` into the current
    /// page. If `size` exceeds `remaining_bytes`, stops and returns `index + 1`
    /// so the turn is revisited on the next page.
    pub fn accept_turn(&mut self, index: usize, size: usize) -> PageStep {
        if size > self.remaining_bytes {
            return PageStep::Stop {
                next: (index as u64).saturating_add(1),
            };
        }
        self.remaining_bytes -= size;
        self.emitted = self.emitted.saturating_add(1);
        PageStep::Continue
    }

    /// Remaining byte budget on this page.
    pub const fn remaining_bytes(&self) -> usize {
        self.remaining_bytes
    }

    /// Number of turns accepted onto this page so far.
    pub const fn emitted(&self) -> usize {
        self.emitted
    }

    /// Number of candidate turns scanned so far.
    pub const fn scanned(&self) -> usize {
        self.scanned
    }
}

/// Halves a text-clipping budget while fitting a single transcript turn into
/// [`TRANSCRIPT_PAGE_BYTES`]; returns `None` when the budget is exhausted.
pub const fn next_fit_budget(budget: usize) -> Option<usize> {
    let next = budget / 2;
    if next == 0 {
        None
    } else {
        Some(next)
    }
}

/// Maximum number of tools retained for a given fit `budget`.
pub const fn fit_tool_cap(budget: usize) -> usize {
    let cap = budget / 256;
    if cap == 0 {
        1
    } else {
        cap
    }
}

/// Validated inclusive turn-index range `[first, last]` for `earlier_turns`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EarlierTurnRange {
    /// Earliest turn index to include.
    pub first: usize,
    /// Latest turn index to inspect (skipped when `before.at` is `None`).
    pub last: usize,
}

/// Validates `first <= last < total` for an earlier-turns query.
pub const fn resolve_earlier_range(
    total: usize,
    last: usize,
    first: usize,
) -> Option<EarlierTurnRange> {
    if last >= total || first > last {
        return None;
    }
    Some(EarlierTurnRange { first, last })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolve_transcript_end_rejects_out_of_bounds() {
        assert_eq!(resolve_transcript_end(2, 3, None), Ok(5));
        assert_eq!(resolve_transcript_end(2, 3, Some(5)), Ok(5));
        assert_eq!(resolve_transcript_end(2, 3, Some(6)), Err(InvalidCursor));
    }

    #[test]
    fn stepper_advances_cursor_without_overlap_or_gap() {
        let sizes = [10usize, 10, 10, 10, 10];
        let mut cursor = Some(sizes.len() as u64);
        let mut seen = Vec::new();
        while let Some(before) = cursor {
            let end = resolve_transcript_end(0, sizes.len(), Some(before)).unwrap();
            let mut stepper = TranscriptPageStepper::new(2, 256, 15);
            let mut next = None;
            for index in (0..end).rev() {
                if let PageStep::Stop { next: n } = stepper.before_visit(index) {
                    next = Some(n);
                    break;
                }
                if let PageStep::Stop { next: n } = stepper.accept_turn(index, sizes[index]) {
                    next = Some(n);
                    break;
                }
                seen.push(index);
            }
            cursor = next;
        }
        assert_eq!(seen, vec![4, 3, 2, 1, 0]);
    }
}
