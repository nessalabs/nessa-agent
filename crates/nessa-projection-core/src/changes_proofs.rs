use crate::guide::{
    parts_in_range, range_in_bounds, range_side_for_status, Side, MAX_GUIDE_PARTS, MIN_GUIDE_PARTS,
};
use crate::listing::{cap_and_truncation, ChangedStatus, Totals};
use crate::path::RepoPath;
use crate::text::{is_binary, line_count};

#[kani::proof]
fn proof_guide_parts_and_range_invariants() {
    let parts: usize = kani::any();
    if parts_in_range(parts) {
        assert!((MIN_GUIDE_PARTS..=MAX_GUIDE_PARTS).contains(&parts));
        kani::cover!(parts == MIN_GUIDE_PARTS, "min guide parts accepted");
        kani::cover!(parts == MAX_GUIDE_PARTS, "max guide parts accepted");
    } else {
        assert!(parts < MIN_GUIDE_PARTS || parts > MAX_GUIDE_PARTS);
        kani::cover!(parts == 0, "zero parts rejected");
        kani::cover!(parts > MAX_GUIDE_PARTS, "too many parts rejected");
    }

    let start: u64 = kani::any();
    let end: u64 = kani::any();
    let has_lines: bool = kani::any();
    let lines = has_lines.then(|| kani::any::<u64>());
    let ok = range_in_bounds(start, end, lines);
    if ok {
        let total = lines.unwrap();
        assert!(start >= 1);
        assert!(start <= end);
        assert!(end <= total);
        kani::cover!(start == end, "single-line range");
        kani::cover!(start < end, "multi-line range");
    } else {
        kani::cover!(lines.is_none(), "missing text side rejected");
        kani::cover!(lines.is_some() && start == 0, "zero-based start rejected");
        kani::cover!(lines.is_some() && start > end, "inverted range rejected");
    }

    let status = match kani::any::<u8>() % 5 {
        0 => ChangedStatus::Added,
        1 => ChangedStatus::Modified,
        2 => ChangedStatus::Deleted,
        3 => ChangedStatus::Renamed,
        _ => ChangedStatus::Submodule,
    };
    assert_eq!(
        range_side_for_status(status),
        if status == ChangedStatus::Deleted {
            Side::Old
        } else {
            Side::New
        }
    );
}

#[kani::proof]
fn proof_totals_accumulate_no_overflow() {
    let a0: u64 = kani::any();
    let d0: u64 = kani::any();
    let a1: u64 = kani::any();
    let d1: u64 = kani::any();
    let a2: u64 = kani::any();
    let d2: u64 = kani::any();

    let totals = Totals::accumulate(3, [(a0, d0), (a1, d1), (a2, d2)]);
    assert_eq!(totals.files, 3);
    assert!(totals.additions >= a0 && totals.additions >= a1 && totals.additions >= a2);
    assert!(totals.deletions >= d0 && totals.deletions >= d1 && totals.deletions >= d2);
    kani::cover!(
        a0.checked_add(a1).is_none() && totals.additions == u64::MAX,
        "additions saturate on overflow"
    );
    kani::cover!(
        a0.checked_add(a1).and_then(|s| s.checked_add(a2)).is_some(),
        "exact additions without overflow"
    );
}

#[kani::proof]
#[kani::unwind(8)]
fn proof_text_line_count_and_binary() {
    let len: usize = kani::any();
    kani::assume(len <= 5);
    let mut buf = [0u8; 5];
    for b in &mut buf {
        *b = match kani::any::<u8>() % 4 {
            0 => 0,
            1 => b'\n',
            2 => b'a',
            _ => b'b',
        };
    }
    let slice = &buf[..len];

    let lines = line_count(slice);
    if len == 0 {
        assert_eq!(lines, 0);
        kani::cover!(true, "empty file has 0 lines");
    } else {
        assert!(lines >= 1);
        assert!(lines <= len as u64);
        kani::cover!(slice[len - 1] == b'\n', "trailing newline");
        kani::cover!(slice[len - 1] != b'\n', "no trailing newline");
    }

    let bin = is_binary(slice);
    assert_eq!(bin, slice.contains(&0));
    kani::cover!(bin, "binary detected");
    kani::cover!(!bin && len > 0, "text detected");
}

#[kani::proof]
#[kani::unwind(6)]
fn proof_repo_path_invariants() {
    let len: usize = kani::any();
    kani::assume(len <= 4);
    let mut bytes = [b'a'; 4];
    for b in &mut bytes {
        *b = match kani::any::<u8>() % 6 {
            0 => b'a',
            1 => b'/',
            2 => b'.',
            3 => b'\\',
            4 => 0,
            _ => b'b',
        };
    }
    let slice = &bytes[..len];
    if RepoPath::is_valid_bytes(slice) {
        assert!(!slice.is_empty());
        assert!(slice.len() <= RepoPath::MAX_BYTES);
        assert_ne!(slice[0], b'/');
        assert_ne!(slice[len - 1], b'/');
        let mut has_slash = false;
        let mut i = 0;
        while i < len {
            assert_ne!(slice[i], 0);
            assert_ne!(slice[i], b'\\');
            if slice[i] == b'/' {
                has_slash = true;
                if i + 1 < len {
                    assert_ne!(slice[i + 1], b'/');
                }
            }
            i += 1;
        }
        assert!(slice != b"." && slice != b"..");
        kani::cover!(has_slash, "nested repo path accepted");
        kani::cover!(!has_slash, "top-level repo path accepted");
    } else {
        kani::cover!(true, "invalid repo path rejected");
    }
}

#[kani::proof]
fn proof_listing_cap_and_truncation_invariants() {
    let before_filter_len: usize = kani::any();
    let after_filter_len: usize = kani::any();
    kani::assume(after_filter_len <= before_filter_len);
    let already_truncated: bool = kani::any();
    let max_listed_files: usize = kani::any();

    let (retained, truncated) = cap_and_truncation(
        before_filter_len,
        after_filter_len,
        already_truncated,
        max_listed_files,
    );

    assert!(retained <= max_listed_files);
    assert!(retained <= after_filter_len);
    assert!(retained <= before_filter_len);
    if already_truncated
        || after_filter_len < before_filter_len
        || after_filter_len > max_listed_files
    {
        assert!(truncated);
    } else {
        assert!(!truncated);
        assert_eq!(retained, before_filter_len);
    }
    kani::cover!(
        truncated && !already_truncated && after_filter_len < before_filter_len,
        "path filter triggered truncation"
    );
    kani::cover!(
        truncated && !already_truncated && after_filter_len > max_listed_files,
        "file cap triggered truncation"
    );
    kani::cover!(!truncated && retained > 0, "untruncated listing");
}
