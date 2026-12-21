use crate::source::AppSource;

const ALPHABET: [u8; 4] = [b'a', b'b', b'.', b'-'];

#[kani::proof]
#[kani::unwind(8)]
fn proof_plugin_006_every_domain_of_a_source_is_a_source_it_ends_with() {
    let mut bytes = [0u8; 6];
    for byte in &mut bytes {
        *byte = ALPHABET[usize::from(kani::any::<u8>() % 4)];
    }
    let length = usize::from(kani::any::<u8>() % 7);
    let Ok(text) = core::str::from_utf8(&bytes[..length]) else {
        return;
    };
    let Ok(source) = AppSource::new(text) else {
        kani::cover!(true);
        return;
    };
    kani::cover!(source.domains().count() > 1);
    let mut first = true;
    for domain in source.domains() {
        assert!(source.as_str().ends_with(domain));
        assert!(AppSource::new(domain).is_ok());
        if first {
            assert_eq!(domain, source.as_str());
            first = false;
        } else {
            let cut = source.as_str().len() - domain.len();
            assert_eq!(source.as_str().as_bytes()[cut - 1], b'.');
        }
    }
    assert!(!first);
}
