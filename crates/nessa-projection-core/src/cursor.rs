//! Committed cursor state and monotonic advance rules.

/// A view's place in committed history.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CommittedCursor {
    /// The stored history's incarnation; positions compare only within one.
    pub incarnation: String,
    /// The committed position the view was folded through.
    pub position: u64,
    /// The history's head as that read observed it.
    pub observed_head: u64,
    /// How far the read this view last answered downloaded: at least
    /// `position` when that read replaced the view, less when it was behind
    /// the view and refused. A reader of a stale view compares it, not
    /// `position`, to tell a read that got further from one that got nowhere.
    pub read_through: u64,
}

/// The three monotonic numeric axes of a committed read within one incarnation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CursorProgress {
    /// Committed fold position.
    pub position: u64,
    /// How far the read downloaded.
    pub downloaded: u64,
    /// Observed head of history.
    pub observed_head: u64,
}

/// Outcome of comparing an incoming committed read against the current cursor.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CursorDecision {
    /// The read is at or ahead of the current cursor on every axis (or there is
    /// no prior cursor), so it replaces the view.
    Accept,
    /// The read belongs to a different history incarnation and is ignored.
    RejectDifferentIncarnation,
    /// The read is in the same incarnation but behind on at least one axis.
    RejectBehind {
        /// Whether the rejected read observed a newer head than the view.
        mark_stale: bool,
        /// Updated `read_through` progress from the rejected read.
        read_through: u64,
    },
}

/// Decides whether an incoming read at `(next_incarnation, next)` may replace a
/// view currently at `(current_incarnation, current)`.
pub fn evaluate_cursor_advance(
    current: Option<(&str, CursorProgress)>,
    next_incarnation: &str,
    next: CursorProgress,
) -> CursorDecision {
    let Some((current_incarnation, current)) = current else {
        return CursorDecision::Accept;
    };
    if current_incarnation != next_incarnation {
        return CursorDecision::RejectDifferentIncarnation;
    }
    if next.position < current.position
        || next.downloaded < current.downloaded
        || next.observed_head < current.observed_head
    {
        return CursorDecision::RejectBehind {
            mark_stale: next.observed_head > current.observed_head,
            read_through: next.downloaded,
        };
    }
    CursorDecision::Accept
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_initial_or_monotonic_advance() {
        let cur = CursorProgress {
            position: 10,
            downloaded: 12,
            observed_head: 15,
        };
        assert_eq!(
            evaluate_cursor_advance(None, "inc-a", cur),
            CursorDecision::Accept
        );
        assert_eq!(
            evaluate_cursor_advance(Some(("inc-a", cur)), "inc-a", cur),
            CursorDecision::Accept
        );
    }

    #[test]
    fn rejects_other_incarnation_without_marking_stale() {
        let cur = CursorProgress {
            position: 10,
            downloaded: 12,
            observed_head: 15,
        };
        assert_eq!(
            evaluate_cursor_advance(Some(("inc-a", cur)), "inc-b", cur),
            CursorDecision::RejectDifferentIncarnation
        );
    }

    #[test]
    fn rejects_behind_and_marks_stale_only_when_head_moved() {
        let cur = CursorProgress {
            position: 10,
            downloaded: 12,
            observed_head: 15,
        };
        assert_eq!(
            evaluate_cursor_advance(
                Some(("inc-a", cur)),
                "inc-a",
                CursorProgress {
                    position: 9,
                    downloaded: 11,
                    observed_head: 20,
                }
            ),
            CursorDecision::RejectBehind {
                mark_stale: true,
                read_through: 11,
            }
        );
        assert_eq!(
            evaluate_cursor_advance(
                Some(("inc-a", cur)),
                "inc-a",
                CursorProgress {
                    position: 9,
                    downloaded: 11,
                    observed_head: 15,
                }
            ),
            CursorDecision::RejectBehind {
                mark_stale: false,
                read_through: 11,
            }
        );
    }
}
