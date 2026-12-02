use super::Validated;
use std::cell::Cell;
use std::collections::HashMap;
use std::sync::Arc;

const SLOTS: u8 = 3;
const KEYS: u8 = 3;
const MAX: usize = 2;
const LENGTH: u32 = 6;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Answer {
    slot: u8,
    key: u8,
    validation: u32,
}

struct Model {
    held: HashMap<u8, (u8, u32)>,
}

impl Model {
    fn expects_validation(&self, slot: u8, key: u8) -> bool {
        self.held.get(&slot).is_none_or(|(held, _)| *held != key)
    }

    fn validated(&mut self, slot: u8, key: u8, validation: u32) {
        if self.held.len() >= MAX && !self.held.contains_key(&slot) {
            self.held.clear();
        }
        self.held.insert(slot, (key, validation));
    }
}

fn run(operations: &[(u8, u8)]) {
    let cache: Validated<u8, u8, Answer> = Validated::with_max(MAX);
    let mut model = Model {
        held: HashMap::new(),
    };
    let validations = Cell::new(0_u32);
    for &(slot, key) in operations {
        let before = validations.get();
        let expects = model.expects_validation(slot, key);
        let answer = cache.get(&slot, &key, || {
            validations.set(validations.get() + 1);
            Answer {
                slot,
                key,
                validation: validations.get(),
            }
        });
        assert_eq!((answer.slot, answer.key), (slot, key), "{operations:?}");
        assert_eq!(
            validations.get() - before,
            u32::from(expects),
            "{operations:?}"
        );
        if expects {
            model.validated(slot, key, answer.validation);
        } else {
            assert_eq!(answer.validation, model.held[&slot].1, "{operations:?}");
        }
        assert!(cache.slots().len() <= MAX, "{operations:?}");
        assert_eq!(cache.slots().len(), model.held.len(), "{operations:?}");
    }
}

#[test]
fn every_sequence_validates_exactly_when_the_slot_holds_another_input() {
    let alphabet: Vec<(u8, u8)> = (0..SLOTS)
        .flat_map(|slot| (0..KEYS).map(move |key| (slot, key)))
        .collect();
    let base = alphabet.len();
    let mut checked = 0_usize;
    for length in 0..=LENGTH {
        let count = base.pow(length);
        for index in 0..count {
            let mut rest = index;
            let operations: Vec<(u8, u8)> = (0..length)
                .map(|_| {
                    let operation = alphabet[rest % base];
                    rest /= base;
                    operation
                })
                .collect();
            run(&operations);
            checked += 1;
        }
    }
    assert_eq!(
        checked,
        (0..=LENGTH).map(|length| base.pow(length)).sum::<usize>()
    );
}

#[test]
fn a_failed_validation_is_kept_for_its_input_and_dropped_for_the_next() {
    let cache: Validated<(), u8, Result<u8, ()>> = Validated::new();
    let calls = Cell::new(0);
    let validate = |key: u8| {
        calls.set(calls.get() + 1);
        if key == 0 {
            Err(())
        } else {
            Ok(key)
        }
    };
    assert_eq!(cache.get(&(), &0, || validate(0)), Err(()));
    assert_eq!(cache.get(&(), &0, || validate(0)), Err(()));
    assert_eq!(calls.get(), 1);
    assert_eq!(cache.get(&(), &1, || validate(1)), Ok(1));
    assert_eq!(cache.get(&(), &0, || validate(0)), Err(()));
    assert_eq!(calls.get(), 3);
}

#[test]
fn racing_revisions_never_answer_another_input() {
    let cache: Arc<Validated<(), u32, u32>> = Arc::new(Validated::new());
    let threads: Vec<_> = (0..4_u32)
        .map(|thread| {
            let cache = Arc::clone(&cache);
            std::thread::spawn(move || {
                for round in 0..2_000_u32 {
                    let key = (round + thread) % 3;
                    assert_eq!(cache.get(&(), &key, || key), key);
                }
            })
        })
        .collect();
    for thread in threads {
        thread.join().expect("no thread panics");
    }
}
