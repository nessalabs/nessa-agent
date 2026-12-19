use crate::pagination::{
    fit_tool_cap, next_fit_budget, resolve_earlier_range, resolve_transcript_end, PageStep,
    TranscriptPageStepper,
};

#[kani::proof]
fn proof_resolve_transcript_end_bounds() {
    let copied_len: usize = kani::any();
    let records_len: usize = kani::any();
    let has_before: bool = kani::any();
    let before = has_before.then(|| kani::any::<u64>());

    match resolve_transcript_end(copied_len, records_len, before) {
        Ok(end) => {
            let total = copied_len.checked_add(records_len).unwrap();
            assert!(end <= total);
            if let Some(b) = before {
                assert_eq!(end as u64, b);
                kani::cover!(b < total as u64, "valid mid-history cursor");
            } else {
                assert_eq!(end, total);
                kani::cover!(true, "default cursor at end");
            }
        }
        Err(_) => {
            kani::cover!(true, "invalid or overflowing cursor rejected");
        }
    }
}

#[kani::proof]
#[kani::unwind(5)]
fn proof_transcript_pagination_no_overlap_no_gap() {
    let total: usize = kani::any();
    kani::assume(total <= 3);
    let limit: usize = kani::any();
    kani::assume((1..=2).contains(&limit));
    let max_scan: usize = kani::any();
    kani::assume((1..=2).contains(&max_scan));
    let page_bytes: usize = kani::any();
    kani::assume((1..=4).contains(&page_bytes));

    let mut matched = [false; 3];
    let mut sizes = [0usize; 3];
    for i in 0..total {
        matched[i] = kani::any();
        sizes[i] = kani::any();
        kani::assume((1..=page_bytes).contains(&sizes[i]));
    }

    let mut cursor: Option<u64> = Some(total as u64);
    let mut emitted_mask = [false; 3];
    let mut last_emitted: Option<usize> = None;
    let mut pages = 0usize;

    while let Some(before) = cursor {
        pages += 1;
        assert!(pages <= total + 1);

        let end = resolve_transcript_end(0, total, Some(before)).unwrap();
        let mut stepper = TranscriptPageStepper::new(limit, max_scan, page_bytes);
        let mut next: Option<u64> = None;
        let mut page_used = 0usize;

        for index in (0..end).rev() {
            if let PageStep::Stop { next: n } = stepper.before_visit(index) {
                next = Some(n);
                break;
            }
            if !matched[index] {
                continue;
            }
            match stepper.accept_turn(index, sizes[index]) {
                PageStep::Stop { next: n } => {
                    next = Some(n);
                    break;
                }
                PageStep::Continue => {
                    // No overlap: each index emitted at most once, in strict descending order.
                    assert!(!emitted_mask[index]);
                    if let Some(prev) = last_emitted {
                        assert!(index < prev);
                    }
                    emitted_mask[index] = true;
                    last_emitted = Some(index);
                    page_used += sizes[index];
                }
            }
        }

        assert!(page_used <= page_bytes);
        assert!(stepper.emitted() <= limit);
        assert!(stepper.scanned() <= max_scan);
        if let Some(n) = next {
            // Strictly decreasing cursor prevents infinite loops and overlap.
            assert!(n < before);
            assert!(n > 0);
            kani::cover!(true, "multi-page continuation");
        }
        cursor = next;
    }

    // Zero gap: every matched item was emitted exactly once.
    for i in 0..total {
        assert_eq!(emitted_mask[i], matched[i]);
    }
    kani::cover!(pages > 1, "multiple pages traversed");
    kani::cover!(total == 0, "empty transcript");
}

#[kani::proof]
fn proof_earlier_range_and_fit_budget() {
    let total: usize = kani::any();
    let last: usize = kani::any();
    let first: usize = kani::any();

    match resolve_earlier_range(total, last, first) {
        Some(range) => {
            assert!(range.first <= range.last);
            assert!(range.last < total);
            kani::cover!(range.first == range.last, "single-turn earlier range");
            kani::cover!(range.first < range.last, "multi-turn earlier range");
        }
        None => {
            assert!(last >= total || first > last);
            kani::cover!(true, "invalid earlier range rejected");
        }
    }

    let budget: usize = kani::any();
    assert!(fit_tool_cap(budget) >= 1);
    match next_fit_budget(budget) {
        Some(next) => {
            assert!(next < budget);
            assert!(next > 0);
            kani::cover!(true, "budget halved");
        }
        None => {
            assert!(budget <= 1);
            kani::cover!(true, "budget exhausted");
        }
    }
}
