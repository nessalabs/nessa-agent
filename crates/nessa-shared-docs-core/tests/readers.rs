use nessa_shared_docs_core::readers::{next_key_step, KeyStep};
use std::collections::BTreeSet;

fn subset(bits: u8) -> BTreeSet<u8> {
    (0..4).filter(|bit| bits & (1 << bit) != 0).collect()
}

#[test]
fn spec_shareddoc_003_steps_end_with_the_people_on_the_list_and_take_back_first() {
    for joined in 0..16 {
        for start in 0..16 {
            let joined = subset(joined);
            let mut readers = subset(start);
            let mut steps = 0;
            let mut gave = false;
            while let Some(step) = next_key_step(&joined, &readers.clone()) {
                steps += 1;
                assert!(steps <= 4);
                match step {
                    KeyStep::Give(person) => {
                        gave = true;
                        assert!(joined.contains(person) && readers.insert(*person));
                    }
                    KeyStep::TakeBack(person) => {
                        assert!(!gave && !joined.contains(person) && readers.remove(person));
                    }
                }
            }
            assert_eq!(readers, joined);
        }
    }
}
