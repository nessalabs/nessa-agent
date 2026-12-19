use crate::window::{
    bound_eviction_into, classify_cut, giving_up_into, plan_turn_cut, tail_window_start, PartMeta,
    PartPosition, TurnCutPlan, WindowRow,
};

#[kani::proof]
fn proof_tail_window_start_bounds() {
    let total: usize = kani::any();
    let max: usize = kani::any();
    let start = tail_window_start(total, max);
    assert!(start <= total);
    assert!(total - start <= max);
    kani::cover!(total > max, "window truncated from front");
    kani::cover!(total <= max, "window fits completely");
}

#[kani::proof]
#[kani::unwind(5)]
fn proof_plan_turn_cut_in_bounds() {
    let len: usize = kani::any();
    kani::assume(len <= 3);

    let mut parts = [
        PartMeta {
            is_tool: false,
            text_len: 0,
        };
        3
    ];
    for p in &mut parts {
        p.is_tool = kani::any();
        p.text_len = kani::any();
        kani::assume(p.text_len <= 16);
    }
    let slice = &parts[..len];

    let has_from: bool = kani::any();
    let from = has_from.then(|| PartPosition {
        part: kani::any(),
        byte: kani::any(),
    });
    let has_to: bool = kani::any();
    let to = has_to.then(|| PartPosition {
        part: kani::any(),
        byte: kani::any(),
    });

    let plan = plan_turn_cut(slice, from, to, |_, _| true);
    match plan {
        None => {
            kani::cover!(true, "invalid turn cut rejected");
        }
        Some(TurnCutPlan::ClearAll) => {
            kani::cover!(true, "equal bounds clear all parts");
            assert!(from.is_some());
            assert_eq!(from, to);
        }
        Some(TurnCutPlan::Slice {
            truncate_parts,
            truncate_part_text,
            drain_parts,
            drain_first_text,
        }) => {
            let mut sim_lens = [0usize; 3];
            let mut i = 0;
            while i < 3 {
                if i < len {
                    sim_lens[i] = slice[i].text_len;
                }
                i += 1;
            }
            let mut sim_count = len;

            if let Some(new_len) = truncate_parts {
                assert!(new_len <= sim_count);
                sim_count = new_len;
            }
            if let Some((part_idx, byte_len)) = truncate_part_text {
                assert!(part_idx < sim_count);
                assert!(!slice[part_idx].is_tool);
                assert!(byte_len < sim_lens[part_idx]);
                sim_lens[part_idx] = byte_len;
                kani::cover!(true, "split tail part");
            }
            assert!(drain_parts <= sim_count);
            let remaining = sim_count - drain_parts;
            if drain_first_text > 0 && remaining > 0 {
                let first_orig = drain_parts;
                assert!(!slice[first_orig].is_tool);
                assert!(drain_first_text < sim_lens[first_orig]);
                kani::cover!(
                    truncate_part_text.is_some_and(|(p, _)| p == first_orig),
                    "same-part slice with both from and to"
                );
                kani::cover!(true, "split head part");
            }
        }
    }
}

#[kani::proof]
#[kani::unwind(5)]
fn proof_classify_cut_invariants() {
    let len: usize = kani::any();
    kani::assume(len <= 3);
    let mut rows = [0usize; 3];
    for i in 0..len {
        rows[i] = kani::any();
        kani::assume(rows[i] <= 4);
        if i > 0 {
            kani::assume(rows[i] > rows[i - 1]);
        }
    }
    let slice = &rows[..len];
    let flags = classify_cut(slice);
    assert_eq!(flags.earlier, slice.first() == Some(&0));
    let has_gap = slice.iter().enumerate().any(|(i, &at)| at != i);
    assert_eq!(flags.truncated, has_gap);
    kani::cover!(flags.earlier && !flags.truncated, "contiguous prefix eviction");
    kani::cover!(flags.truncated, "gapped eviction sets truncated");
    kani::cover!(len == 0, "empty eviction");
}

#[kani::proof]
#[kani::unwind(5)]
fn proof_bound_eviction_never_empties() {
    let len: usize = kani::any();
    kani::assume(len <= 3);

    let make_row = |id: u8| {
        let target: u8 = kani::any();
        kani::assume(target <= 3);
        let steering_target = (target < 3).then_some(target);
        WindowRow {
            id,
            steering_target,
            stays: kani::any(),
        }
    };

    let all_rows = [make_row(0), make_row(1), make_row(2)];
    let rows = &all_rows[..len];

    let mut given_buf = [0usize; 3];
    let given_len = giving_up_into(rows, &mut given_buf);
    let given = &given_buf[..given_len];
    for pair in given.windows(2) {
        assert!(pair[0] < pair[1]);
    }
    for &idx in given {
        assert!(idx < len);
    }

    let mut evict_buf = [0usize; 3];
    let evict_len = bound_eviction_into(rows, &mut evict_buf);
    if len <= 1 {
        assert_eq!(evict_len, 0);
        kani::cover!(true, "single-or-empty window not evicted");
    } else {
        let evict = &evict_buf[..evict_len];
        assert!(!evict.is_empty());
        assert!(evict.len() < len);
        for pair in evict.windows(2) {
            assert!(pair[0] < pair[1]);
        }
        for &idx in evict {
            assert!(idx < len);
        }
        kani::cover!(evict.len() > 1, "grouped eviction");
        kani::cover!(evict.len() == 1, "single-row eviction");
    }
}
