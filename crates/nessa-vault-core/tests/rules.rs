use nessa_vault_core::{
    protection::{judge, Lengths, Protection, Refused},
    recovery_code::{read, write, Mistyped, WRITTEN},
    tries::Waits,
};

const LENGTHS: Lengths = Lengths {
    with_computer_key: 4,
    alone: 15,
};
const WAITS: Waits = Waits {
    free: 5,
    first_wait: 30,
    longest_wait: 3600,
};

fn judged(password: &str) -> Result<Protection, Refused> {
    judge(
        password,
        LENGTHS,
        "123456789012345\ncorrect horse battery\n",
    )
}

#[test]
fn spec_vaultshort_001_length_decides() {
    assert_eq!(judged("739"), Err(Refused::TooShort));
    assert_eq!(judged("  7391 "), Ok(Protection::WithComputerKey));
    assert_eq!(judged("blue kettle 47"), Ok(Protection::WithComputerKey));
    assert_eq!(judged("blue kettle 471"), Ok(Protection::Alone));
    assert_eq!(judged("äöü7"), Ok(Protection::WithComputerKey));
    assert_eq!(judged("    "), Err(Refused::TooShort));
}

#[test]
fn spec_vaultshort_002_obvious_codes_refused() {
    for code in [
        "1111",
        "1212",
        "1234",
        "4321",
        "0123",
        "7890",
        "0987",
        "abcd",
        "DCBA",
        "AbAb",
        "2580",
        "1998",
        "PassWord",
        "qwerty",
        "123456789012345",
        "Correct Horse Battery",
        "abcdefghijklmnop",
        "repeatablerepeatablerepeatable",
        "9012",
    ] {
        assert_eq!(judged(code), Err(Refused::TooObvious), "{code}");
    }
}

#[test]
fn spec_vaultshort_002_ordinary_codes_taken() {
    for code in ["7391", "8046", "1235", "9753", "red7", "x9Kd2p"] {
        assert_eq!(judged(code), Ok(Protection::WithComputerKey), "{code}");
    }
}

#[test]
fn spec_vaultshort_002_most_four_digit_codes_are_free_to_pick() {
    let taken = (0..10_000)
        .filter(|code| judged(&format!("{code:04}")).is_ok())
        .count();
    assert!(taken > 9_700, "{taken}");
}

#[test]
fn spec_vaultshort_007_waits_double() {
    let waits: Vec<_> = (0..15).map(|wrong| WAITS.seconds(wrong)).collect();
    assert_eq!(
        waits,
        [0, 0, 0, 0, 0, 30, 60, 120, 240, 480, 960, 1920, 3600, 3600, 3600]
    );
    assert_eq!(WAITS.seconds(WAITS.worst()), 3600);
    assert_eq!(WAITS.seconds(u32::MAX), 3600);
}

fn some_codes() -> impl Iterator<Item = [u8; 16]> {
    (0u64..500).map(|seed| {
        let mut state = seed;
        std::array::from_fn(|_| {
            state = state
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            (state >> 56) as u8
        })
    })
}

#[test]
fn spec_vaultshort_008_reads_back() {
    for random in some_codes() {
        let written = write(&random);
        let text = std::str::from_utf8(&written).unwrap();
        assert_eq!(text.len(), WRITTEN);
        assert_eq!(read(text), Ok(random));
        let loose = text
            .replace('-', " ")
            .to_lowercase()
            .replace('0', "o")
            .replace('1', "l");
        assert_eq!(read(&format!("\n {loose} ")), Ok(random));
        assert_eq!(read(&text.replace('-', "").replace('1', "I")), Ok(random));
    }
}

#[test]
fn spec_vaultshort_008_one_wrong_letter() {
    for random in some_codes().take(40) {
        let mut letters: Vec<char> = String::from_utf8(write(&random).to_vec())
            .unwrap()
            .replace('-', "")
            .chars()
            .collect();
        for place in 1..letters.len() {
            if letters[place] != letters[place - 1] {
                letters.swap(place, place - 1);
                assert_eq!(read(&letters.iter().collect::<String>()), Err(Mistyped));
                letters.swap(place, place - 1);
            }
        }
        letters.pop();
        assert_eq!(read(&letters.iter().collect::<String>()), Err(Mistyped));
        letters.extend(['0', '0']);
        assert_eq!(read(&letters.iter().collect::<String>()), Err(Mistyped));
    }
    assert_eq!(read(""), Err(Mistyped));
    assert_eq!(read(&"U".repeat(28)), Err(Mistyped));
}
