#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Protection {
    Alone,
    WithComputerKey,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refused {
    TooShort,
    TooObvious,
}

/// Fewest characters with the computer's key, and fewest without it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Lengths {
    pub with_computer_key: usize,
    pub alone: usize,
}

impl Lengths {
    pub fn protection(self, characters: usize) -> Result<Protection, Refused> {
        if characters >= self.alone {
            Ok(Protection::Alone)
        } else if characters >= self.with_computer_key {
            Ok(Protection::WithComputerKey)
        } else {
            Err(Refused::TooShort)
        }
    }
}

const COMMON_CODES: &str = include_str!("../data/common-codes.txt");

/// Surrounding space counts for nothing here, though the vault keeps every byte.
/// `common_passwords` is one lowercase or mixed-case password per line.
pub fn judge(
    password: &str,
    lengths: Lengths,
    common_passwords: &str,
) -> Result<Protection, Refused> {
    let trimmed = password.trim();
    let protection = lengths.protection(trimmed.chars().count())?;
    let listed = |list: &str| {
        list.lines()
            .any(|known| known.eq_ignore_ascii_case(trimmed))
    };
    if repeats(trimmed) || runs(trimmed) || listed(COMMON_CODES) || listed(common_passwords) {
        return Err(Refused::TooObvious);
    }
    Ok(protection)
}

/// The whole text is one shorter piece written again and again.
pub fn repeats(text: &str) -> bool {
    let bytes = text.as_bytes();
    (1..=bytes.len() / 2).any(|length| {
        bytes.len().is_multiple_of(length)
            && text.is_char_boundary(length)
            && bytes
                .chunks_exact(length)
                .all(|piece| piece.eq_ignore_ascii_case(&bytes[..length]))
    })
}

/// Every character is the next one up, or every one the next one down, with 0
/// after 9.
pub fn runs(text: &str) -> bool {
    let all = |follows: fn(u32, u32) -> bool| {
        let mut before = None;
        text.chars().all(|character| {
            let now = u32::from(character.to_ascii_lowercase());
            let fits = before.is_none_or(|before| follows(before, now));
            before = Some(now);
            fits
        })
    };
    all(is_next) || all(|before, now| is_next(now, before))
}

fn is_next(before: u32, now: u32) -> bool {
    now == before + 1 || (before, now) == (u32::from('9'), u32::from('0'))
}
