use crate::source::{check, domain_starts};

const ALPHABET: [u8; 3] = [b'a', b'.', b'-'];

fn any_source<const N: usize>() -> [u8; N] {
    let mut bytes = [0u8; N];
    for byte in &mut bytes {
        *byte = ALPHABET[usize::from(kani::any::<u8>() % 3)];
    }
    bytes
}

fn every_domain_is_a_source_it_ends_with(text: &[u8]) {
    if check(text).is_err() {
        return;
    }
    let mut count = 0usize;
    for start in domain_starts(text) {
        if count == 0 {
            assert_eq!(start, 0);
        } else {
            assert_eq!(text[start - 1], b'.');
            assert!(check(&text[start..]).is_ok());
        }
        count += 1;
    }
    assert!(count >= 1);
    kani::cover!(count > 1);
}

#[kani::proof]
#[kani::unwind(7)]
fn proof_plugin_006_every_domain_of_a_source_is_a_source_it_ends_with() {
    every_domain_is_a_source_it_ends_with(&any_source::<5>());
}
