fn turns_text(each: char) -> bool {
    matches!(each, '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}')
}

fn is_seen(each: char) -> bool {
    let is_empty =
        matches!(each, '\u{ad}' | '\u{200b}'..='\u{200f}' | '\u{2060}'..='\u{2064}' | '\u{feff}');
    !each.is_whitespace() && !is_empty
}

pub(crate) fn is_word(word: &str, most: usize) -> bool {
    word.chars().count() <= most
        && word.chars().any(is_seen)
        && !word
            .chars()
            .any(|each| each.is_control() || turns_text(each))
}
