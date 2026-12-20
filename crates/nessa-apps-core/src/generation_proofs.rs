use crate::generation::Generation;

#[kani::proof]
fn proof_plugin_002_next_is_strictly_greater_or_none() {
    let raw: u64 = kani::any();
    let current = Generation::new(raw);
    match current.next() {
        Some(next) => {
            assert!(next > current);
            assert!(!next.admits(current));
            assert!(next.admits(next));
        }
        None => assert_eq!(raw, u64::MAX),
    }
}

#[kani::proof]
fn proof_plugin_002_admits_only_the_same_generation() {
    let a = Generation::new(u64::from(kani::any::<u8>()));
    let b = Generation::new(u64::from(kani::any::<u8>()));
    assert_eq!(a.admits(b), a == b);
}
