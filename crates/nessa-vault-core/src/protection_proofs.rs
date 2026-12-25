use crate::protection::{Lengths, Protection, Refused};

#[kani::proof]
fn proof_vaultshort_001_the_length_alone_decides_the_protection() {
    let lengths = Lengths {
        with_computer_key: kani::any(),
        alone: kani::any(),
    };
    kani::assume(lengths.with_computer_key < lengths.alone);
    let characters: usize = kani::any();
    let protection = lengths.protection(characters);
    kani::cover!(protection == Ok(Protection::Alone));
    kani::cover!(protection == Ok(Protection::WithComputerKey));
    kani::cover!(protection == Err(Refused::TooShort));
    assert_eq!(
        protection == Ok(Protection::Alone),
        characters >= lengths.alone
    );
    assert_eq!(protection.is_err(), characters < lengths.with_computer_key);
}
