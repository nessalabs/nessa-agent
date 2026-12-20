use super::decision_explain::{day_bucket_start, utf8_floor_boundary};

#[kani::proof]
fn proof_day_bucket_start_aligns_and_bounds_remainder() {
    let at_ms = u64::from(kani::any::<u16>());
    let day_ms = u64::from(kani::any::<u8>());
    kani::assume(day_ms <= 64);
    let bucket = day_bucket_start(at_ms, day_ms);
    if day_ms == 0 {
        kani::cover!(day_ms == 0);
        assert_eq!(bucket, at_ms);
    } else {
        kani::cover!(at_ms % day_ms == 0);
        kani::cover!(at_ms % day_ms != 0);
        assert!(bucket <= at_ms);
        assert_eq!(bucket % day_ms, 0);
        assert!(at_ms - bucket < day_ms);
    }
}

#[kani::proof]
#[kani::unwind(10)]
fn proof_utf8_floor_boundary_never_splits_codepoint() {
    let bytes: [u8; 8] = kani::any();
    kani::assume((bytes[0] & 0xc0) != 0x80);
    let len: usize = kani::any();
    kani::assume(len <= 8);
    let max_bytes: usize = kani::any();
    kani::assume(max_bytes <= 10);

    let slice = &bytes[..len];
    let end = utf8_floor_boundary(slice, max_bytes);

    assert!(end <= len);
    assert!(end <= max_bytes);
    if end < len {
        assert_ne!(slice[end] & 0xc0, 0x80);
    }
    if len <= max_bytes {
        assert_eq!(end, len);
    }
    kani::cover!(end == len && len > 0);
    kani::cover!(end < max_bytes && end < len);
    kani::cover!(end == max_bytes && end < len);
}
