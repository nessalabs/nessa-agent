use crate::recovery_code::{letters, unletter, value, Mistyped, LETTERS};

#[kani::proof]
#[kani::unwind(141)]
fn proof_vaultshort_008_every_code_reads_back() {
    let random: [u8; 16] = kani::any();
    let written = letters(&random);
    kani::cover!(written[LETTERS - 1] == 31);
    assert_eq!(unletter(&written), Ok(random));
}

#[kani::proof]
#[kani::unwind(141)]
fn proof_vaultshort_008_one_wrong_letter_is_always_caught() {
    let random: [u8; 16] = kani::any();
    let place: usize = kani::any();
    let wrong: u8 = kani::any();
    kani::assume(place < LETTERS && wrong < 32);
    let mut typed = letters(&random);
    kani::assume(typed[place] != wrong);
    kani::cover!(place == 0);
    kani::cover!(place == LETTERS - 1);
    typed[place] = wrong;
    assert_eq!(unletter(&typed), Err(Mistyped));
}

#[kani::proof]
#[kani::unwind(34)]
fn proof_vaultshort_008_only_look_alikes_share_a_value() {
    let (one, other): (u8, u8) = (kani::any(), kani::any());
    kani::assume(one.is_ascii_uppercase() || one.is_ascii_digit());
    kani::assume(other.is_ascii_uppercase() || other.is_ascii_digit());
    let alike = |letter| match letter {
        b'O' => b'0',
        b'I' | b'L' => b'1',
        other => other,
    };
    kani::cover!(one != other && value(one).is_some() && value(one) == value(other));
    kani::cover!(value(one).is_none());
    assert_eq!(value(one).is_none(), one == b'U');
    if one != b'U' && value(one) == value(other) {
        assert_eq!(alike(one), alike(other));
    }
}
