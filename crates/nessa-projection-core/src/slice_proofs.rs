use crate::slice::{
    clipped, clipped_encoded, encoded_prefix, json_char_encoded_len, removed_size, resized,
};

fn symbolic_str() -> &'static str {
    match kani::any::<u8>() % 3 {
        0 => "",
        1 => "a\"b",
        _ => "é\u{0001}",
    }
}

#[kani::proof]
#[kani::unwind(8)]
fn proof_clipped_utf8_bounds() {
    let s = symbolic_str();
    let bytes: usize = kani::any();
    let out = clipped(s, bytes);

    assert!(out.len() <= bytes);
    assert!(out.len() <= s.len());
    assert!(s.is_char_boundary(out.len()));
    assert_eq!(out.as_bytes(), &s.as_bytes()[..out.len()]);

    if out.len() < s.len() {
        let next_char = s[out.len()..].chars().next().unwrap();
        assert!(out.len() + next_char.len_utf8() > bytes);
        kani::cover!(true, "clipped shortened string");
    } else {
        kani::cover!(true, "clipped kept whole string");
    }
}

#[kani::proof]
#[kani::unwind(8)]
fn proof_clipped_encoded_bounds() {
    let s = symbolic_str();
    let max: usize = kani::any();
    kani::assume(max <= 10);

    let out = clipped_encoded(s, max);
    assert!(s.is_char_boundary(out.len()));
    let encoded_len: usize = out.chars().map(json_char_encoded_len).sum();
    assert!(encoded_len <= max);

    if out.len() < s.len() {
        let next_char = s[out.len()..].chars().next().unwrap();
        assert!(encoded_len + json_char_encoded_len(next_char) > max);
        kani::cover!(true, "clipped_encoded shortened string");
    } else {
        kani::cover!(true, "clipped_encoded kept whole string");
    }
}

#[kani::proof]
#[kani::unwind(8)]
fn proof_encoded_prefix_bounds() {
    let s = symbolic_str();
    let bytes: usize = kani::any();
    kani::assume(bytes <= 10);

    match encoded_prefix(s, bytes) {
        Some(at) => {
            assert!(at <= s.len());
            assert!(s.is_char_boundary(at));
            let pref_encoded: usize = s[..at].chars().map(json_char_encoded_len).sum();
            assert!(pref_encoded >= bytes);
            kani::cover!(at > 0, "encoded_prefix found non-empty prefix");
        }
        None => {
            kani::cover!(true, "encoded_prefix exhausted string");
        }
    }
}

#[kani::proof]
fn proof_resized_and_removed_size_no_overflow() {
    let size: usize = kani::any();
    let before: usize = kani::any();
    let after: usize = kani::any();
    let entry_bytes: usize = kani::any();

    let r = resized(size, before, after);
    let rem = removed_size(size, entry_bytes);

    assert!(rem <= size);
    kani::cover!(before > size, "resized saturates subtraction");
    kani::cover!(after > before && r >= size, "resized grows");
    kani::cover!(
        entry_bytes == usize::MAX && rem == 0,
        "removed_size handles max entry"
    );
}
