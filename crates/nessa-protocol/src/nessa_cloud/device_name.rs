use nessa_types::hidden_text::hidden_character;

pub const MAX_NAME_BYTES: usize = 64;
pub const PHONE_PLATFORM: &str = "ios";

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct NameProblem;

pub fn validate_name(name: &str) -> Result<(), NameProblem> {
    let shows_nothing = |letter: char| letter.is_whitespace() || hidden_character(letter);
    if name.chars().all(shows_nothing)
        || name.len() > MAX_NAME_BYTES
        || name.chars().any(refused_in_name)
    {
        return Err(NameProblem);
    }
    Ok(())
}

fn refused_in_name(character: char) -> bool {
    character.is_control()
        || matches!(
            character,
            '\u{2028}' | '\u{2029}' | '\u{202A}'..='\u{202E}' | '\u{2066}'..='\u{2069}'
        )
}
