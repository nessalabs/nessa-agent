use crate::cursor::{evaluate_cursor_advance, CursorDecision, CursorProgress};

#[kani::proof]
#[kani::unwind(4)]
fn proof_cursor_advance_monotonic_and_stale() {
    let has_current: bool = kani::any();
    let same_incarnation: bool = kani::any();

    let cur = CursorProgress {
        position: kani::any(),
        downloaded: kani::any(),
        observed_head: kani::any(),
    };
    let next = CursorProgress {
        position: kani::any(),
        downloaded: kani::any(),
        observed_head: kani::any(),
    };

    let current = has_current.then_some(("a", cur));
    let next_inc = if same_incarnation { "a" } else { "b" };
    let decision = evaluate_cursor_advance(current, next_inc, next);

    match decision {
        CursorDecision::Accept => {
            kani::cover!(!has_current, "initial cursor accepted");
            kani::cover!(has_current, "monotonic advance accepted");
            if has_current {
                assert!(same_incarnation);
                assert!(next.position >= cur.position);
                assert!(next.downloaded >= cur.downloaded);
                assert!(next.observed_head >= cur.observed_head);
            }
        }
        CursorDecision::RejectDifferentIncarnation => {
            kani::cover!(true, "different incarnation rejected");
            assert!(has_current);
            assert!(!same_incarnation);
        }
        CursorDecision::RejectBehind {
            mark_stale,
            read_through,
        } => {
            kani::cover!(mark_stale, "behind read with newer head marks stale");
            kani::cover!(!mark_stale, "behind read without newer head not stale");
            assert!(has_current);
            assert!(same_incarnation);
            assert!(
                next.position < cur.position
                    || next.downloaded < cur.downloaded
                    || next.observed_head < cur.observed_head
            );
            assert_eq!(read_through, next.downloaded);
            assert_eq!(mark_stale, next.observed_head > cur.observed_head);
        }
    }
}
