/// Letters in a recovery code, without the dashes between its groups.
pub const LETTERS: usize = 28;
/// Letters in each group.
pub const GROUP: usize = 4;
/// Length as written, with dashes.
pub const WRITTEN: usize = LETTERS + LETTERS / GROUP - 1;

const ALPHABET: &[u8; 32] = b"0123456789ABCDEFGHJKMNPQRSTVWXYZ";
const CHECK_BITS: u32 = 12;
const CHECK_POLYNOMIAL: u32 = 0x80F;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Mistyped;

/// The code as a person reads it: seven groups of four with dashes.
pub fn write(random: &[u8; 16]) -> [u8; WRITTEN] {
    let letters = letters(random);
    let mut written = [b'-'; WRITTEN];
    for (index, letter) in letters.iter().enumerate() {
        written[index + index / GROUP] = ALPHABET[usize::from(*letter)];
    }
    written
}

/// Case, spaces and dashes are forgiven, O is 0, and I and L are 1. A single
/// wrong letter, or two neighbours swapped, is always refused.
pub fn read(typed: &str) -> Result<[u8; 16], Mistyped> {
    let mut letters = [0u8; LETTERS];
    let mut count = 0;
    for character in typed.chars() {
        if character.is_whitespace() || matches!(character, '-' | '–' | '—') {
            continue;
        }
        let letter = u8::try_from(character)
            .ok()
            .and_then(value)
            .ok_or(Mistyped)?;
        *letters.get_mut(count).ok_or(Mistyped)? = letter;
        count += 1;
    }
    if count != LETTERS {
        return Err(Mistyped);
    }
    unletter(&letters)
}

pub(crate) fn value(letter: u8) -> Option<u8> {
    let letter = match letter.to_ascii_uppercase() {
        b'O' => b'0',
        b'I' | b'L' => b'1',
        other => other,
    };
    ALPHABET
        .iter()
        .position(|known| *known == letter)
        .and_then(|index| u8::try_from(index).ok())
}

pub(crate) fn letters(random: &[u8; 16]) -> [u8; LETTERS] {
    let check = check(random);
    let mut letters = [0; LETTERS];
    for (index, letter) in letters.iter_mut().enumerate() {
        for offset in 0..5 {
            *letter = *letter << 1 | bit(random, check, index * 5 + offset);
        }
    }
    letters
}

pub(crate) fn unletter(letters: &[u8; LETTERS]) -> Result<[u8; 16], Mistyped> {
    let mut random = [0u8; 16];
    let mut found = 0u32;
    for index in 0..LETTERS * 5 {
        let bit = letters[index / 5] >> (4 - index % 5) & 1;
        if index < 128 {
            random[index / 8] = random[index / 8] << 1 | bit;
        } else {
            found = found << 1 | u32::from(bit);
        }
    }
    if found == check(&random) {
        Ok(random)
    } else {
        Err(Mistyped)
    }
}

fn bit(random: &[u8; 16], check: u32, index: usize) -> u8 {
    if index < 128 {
        random[index / 8] >> (7 - index % 8) & 1
    } else {
        u8::from(check >> (139 - index) & 1 == 1)
    }
}

fn check(random: &[u8; 16]) -> u32 {
    let mut rest = 0;
    for byte in random {
        rest ^= u32::from(*byte) << (CHECK_BITS - 8);
        for _ in 0..8 {
            let carried = rest >> (CHECK_BITS - 1) & 1 == 1;
            rest = rest << 1 & ((1 << CHECK_BITS) - 1);
            if carried {
                rest ^= CHECK_POLYNOMIAL;
            }
        }
    }
    rest
}
