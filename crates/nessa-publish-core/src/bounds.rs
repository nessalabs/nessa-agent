pub const MOST_NAME_BYTES: usize = 30;
pub const MOST_NOTE_BYTES: usize = 256;

pub fn is_name(name: &str) -> bool {
    name.len() <= MOST_NAME_BYTES
        && name.split('-').all(|word| {
            !word.is_empty()
                && word
                    .bytes()
                    .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit())
        })
}

pub fn is_note(note: &str) -> bool {
    (1..=MOST_NOTE_BYTES).contains(&note.len())
        && !note
            .chars()
            .any(|letter| letter.is_control() && letter != '\n')
}
