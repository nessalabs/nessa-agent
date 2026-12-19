//! Pure windowing, row eviction, and turn-part slicing bounds.

/// Start index of the trailing window of at most `max` elements in a slice of
/// `total` elements.
pub const fn tail_window_start(total: usize, max: usize) -> usize {
    total.saturating_sub(max)
}

/// A position inside a turn's parts: part index and UTF-8 byte offset within
/// that part's text.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct PartPosition {
    /// Zero-based index into the turn's parts.
    pub part: usize,
    /// UTF-8 byte offset within the part's text (`0` for part boundary).
    pub byte: usize,
}

/// Minimal metadata of one turn part needed to validate slice bounds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PartMeta {
    /// Whether the part represents a tool call (which cannot be split mid-text).
    pub is_tool: bool,
    /// Byte length of the part's text.
    pub text_len: usize,
}

/// Whether `at` names a valid cut boundary within `parts`.
pub fn part_position_fits(
    at: PartPosition,
    parts: &[PartMeta],
    is_char_boundary: impl Fn(usize, usize) -> bool,
) -> bool {
    if at.byte == 0 {
        return at.part <= parts.len();
    }
    parts.get(at.part).is_some_and(|part| {
        !part.is_tool && at.byte < part.text_len && is_char_boundary(at.part, at.byte)
    })
}

/// Validated edit plan for slicing a turn's parts to `[from, to)`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TurnCutPlan {
    /// `from == to` with `from.is_some()`: clear all parts.
    ClearAll,
    /// Truncate the tail (if `to` is given) and then drain the head (if `from`
    /// is given).
    Slice {
        /// New length to truncate `parts` to, when `to` is `Some`.
        truncate_parts: Option<usize>,
        /// `(part_index, byte_len)` to truncate `parts[part_index].text` to,
        /// when `to` splits a part (`to.byte > 0`).
        truncate_part_text: Option<(usize, usize)>,
        /// Number of leading parts to drain (`0` when `from` is `None`).
        drain_parts: usize,
        /// Number of leading bytes to drain from the first remaining part (`0`
        /// when `from` is `None` or `from.byte == 0`).
        drain_first_text: usize,
    },
}

/// Validates `[from, to)` against `parts` and produces an in-bounds [`TurnCutPlan`].
///
/// Returns `None` if either position does not fit `parts`, splits a tool part
/// or non-character boundary, or if `from > to`.
pub fn plan_turn_cut(
    parts: &[PartMeta],
    from: Option<PartPosition>,
    to: Option<PartPosition>,
    is_char_boundary: impl Fn(usize, usize) -> bool,
) -> Option<TurnCutPlan> {
    if from.is_some_and(|at| !part_position_fits(at, parts, &is_char_boundary))
        || to.is_some_and(|at| !part_position_fits(at, parts, &is_char_boundary))
    {
        return None;
    }
    if from.zip(to).is_some_and(|(from, to)| from > to) {
        return None;
    }
    if from.is_some() && from == to {
        return Some(TurnCutPlan::ClearAll);
    }
    let (truncate_parts, truncate_part_text) = match to {
        Some(to) => {
            let new_len = to.part + usize::from(to.byte > 0);
            let text_trunc = (to.byte > 0).then_some((to.part, to.byte));
            (Some(new_len), text_trunc)
        }
        None => (None, None),
    };
    let len_after_trunc = truncate_parts.map_or(parts.len(), |n| n.min(parts.len()));
    let (drain_parts, drain_first_text) = match from {
        Some(from) => (from.part.min(len_after_trunc), from.byte),
        None => (0, 0),
    };
    Some(TurnCutPlan::Slice {
        truncate_parts,
        truncate_part_text,
        drain_parts,
        drain_first_text,
    })
}

/// Minimal view of one listed message row for eviction decisions.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WindowRow<Id> {
    /// Execution id of the row.
    pub id: Id,
    /// Execution id of the host turn this row joined, if steered/injected.
    pub steering_target: Option<Id>,
    /// Whether this row must stay listed if possible (e.g. running turn).
    pub stays: bool,
}

/// Writes indices (oldest first) that leave together when `index` leaves into
/// `out` and returns the number of indices written.
pub fn leaving_together_into<Id: PartialEq>(
    rows: &[WindowRow<Id>],
    index: usize,
    out: &mut [usize],
) -> usize {
    let Some(host_row) = rows.get(index) else {
        return 0;
    };
    let host = &host_row.id;
    let mut count = 0;
    for (at, row) in rows.iter().enumerate() {
        if (at == index || row.steering_target.as_ref() == Some(host)) && count < out.len() {
            out[count] = at;
            count += 1;
        }
    }
    count
}

/// Indices (oldest first) that leave together when `index` leaves: `index` and
/// every listed row that joined its turn.
pub fn leaving_together<Id: PartialEq>(rows: &[WindowRow<Id>], index: usize) -> Vec<usize> {
    let mut out = vec![0usize; rows.len()];
    let count = leaving_together_into(rows, index, &mut out);
    out.truncate(count);
    out
}

/// Oldest row the window may give up: not one that `stays`, nor one that joined
/// a turn that `stays`.
pub fn oldest_leaving<Id: PartialEq>(rows: &[WindowRow<Id>]) -> Option<usize> {
    rows.iter().position(|row| {
        !row.stays
            && !row.steering_target.as_ref().is_some_and(|target| {
                rows.iter()
                    .any(|listed| &listed.id == target && listed.stays)
            })
    })
}

/// Writes the next eviction batch into `out` and returns the count written.
pub fn giving_up_into<Id: PartialEq>(rows: &[WindowRow<Id>], out: &mut [usize]) -> usize {
    if let Some(oldest) = oldest_leaving(rows) {
        return leaving_together_into(rows, oldest, out);
    }
    if let Some(at) = rows
        .iter()
        .position(|row| row.steering_target.is_some())
        .or((!rows.is_empty()).then_some(0))
    {
        if !out.is_empty() {
            out[0] = at;
            return 1;
        }
    }
    0
}

/// Rows the window gives up next: the oldest that may go together with what
/// joined it, or when every row stays, the oldest row that joined another turn,
/// or index `0` as a last resort.
pub fn giving_up<Id: PartialEq>(rows: &[WindowRow<Id>]) -> Vec<usize> {
    let mut out = vec![0usize; rows.len()];
    let count = giving_up_into(rows, &mut out);
    out.truncate(count);
    out
}

/// Writes the bounded eviction batch into `out` (ensuring at least one row
/// remains when `rows.len() > 1`) and returns the number of evicted rows (`0`
/// when `rows.len() <= 1`).
pub fn bound_eviction_into<Id: PartialEq>(rows: &[WindowRow<Id>], out: &mut [usize]) -> usize {
    let listed = rows.len();
    if listed <= 1 {
        return 0;
    }
    let count = giving_up_into(rows, out);
    if count >= listed {
        // Drop the first index so at least one row remains in the window.
        let mut i = 1;
        while i < count {
            out[i - 1] = out[i];
            i += 1;
        }
        count - 1
    } else {
        count
    }
}

/// Eviction batch for bounding a view: when more than one row is listed, picks
/// [`giving_up`] and ensures at least one row remains in the window.
pub fn bound_eviction_rows<Id: PartialEq>(rows: &[WindowRow<Id>]) -> Option<Vec<usize>> {
    let mut out = vec![0usize; rows.len()];
    let count = bound_eviction_into(rows, &mut out);
    if count == 0 {
        return None;
    }
    out.truncate(count);
    Some(out)
}

/// Listed rows whose joined host turn is not present in `rows`, oldest first.
pub fn stray_rows<Id: PartialEq>(rows: &[WindowRow<Id>]) -> Vec<usize> {
    let mut out = Vec::with_capacity(rows.len());
    for (at, row) in rows.iter().enumerate() {
        if row
            .steering_target
            .as_ref()
            .is_some_and(|target| !rows.iter().any(|listed| &listed.id == target))
        {
            out.push(at);
        }
    }
    out
}

/// Flags produced by removing a sorted set of row indices from a window.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct CutFlags {
    /// True when a prefix of rows starting at index 0 was removed (readable as
    /// earlier turns).
    pub earlier: bool,
    /// True when at least one non-prefix row was removed, leaving a gap.
    pub truncated: bool,
}

/// Classifies a strictly-increasing slice of removed row indices into
/// `earlier` (contiguous prefix from 0) vs `truncated` (gap).
pub fn classify_cut(rows: &[usize]) -> CutFlags {
    let mut flags = CutFlags::default();
    for (n, at) in rows.iter().enumerate() {
        if *at == n {
            flags.earlier = true;
        } else {
            flags.truncated = true;
        }
    }
    flags
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bound_eviction_never_empties_window() {
        let rows = [
            WindowRow {
                id: "t1",
                steering_target: None,
                stays: false,
            },
            WindowRow {
                id: "t2",
                steering_target: Some("t1"),
                stays: false,
            },
        ];
        // Both t1 and t2 would leave together, so bound_eviction_rows skips the first
        // and leaves t1 so the window stays non-empty.
        assert_eq!(bound_eviction_rows(&rows), Some(vec![1]));
    }

    #[test]
    fn classify_cut_distinguishes_prefix_and_gap() {
        assert_eq!(
            classify_cut(&[0, 1]),
            CutFlags {
                earlier: true,
                truncated: false
            }
        );
        assert_eq!(
            classify_cut(&[0, 2]),
            CutFlags {
                earlier: true,
                truncated: true
            }
        );
        assert_eq!(
            classify_cut(&[1]),
            CutFlags {
                earlier: false,
                truncated: true
            }
        );
    }
}
