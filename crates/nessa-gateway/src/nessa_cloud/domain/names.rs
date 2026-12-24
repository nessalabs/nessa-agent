const MOST_LISTED_BYTES: usize = 100;
const MOST_SHOWN_BYTES: usize = 64;
const FALLBACK_NAME: &str = "Nessa";

pub fn listed_name(machine: Option<String>) -> String {
    machine
        .and_then(|name| in_plain_sight(&name, MOST_LISTED_BYTES))
        .unwrap_or_else(|| FALLBACK_NAME.to_owned())
}

pub fn shown_name(listed: &str) -> Option<String> {
    in_plain_sight(listed, MOST_SHOWN_BYTES)
}

fn in_plain_sight(name: &str, most_bytes: usize) -> Option<String> {
    let seen: String = name
        .chars()
        .filter(|letter| letter.is_whitespace() || !hides_or_turns(*letter))
        .collect();
    let words: Vec<_> = seen.split_whitespace().collect();
    let mut kept = words.join(" ");
    let fits = |at: &usize| kept.is_char_boundary(*at);
    let end = (0..=most_bytes.min(kept.len())).rev().find(fits)?;
    kept.truncate(end);
    let kept = kept.trim_end();
    (!kept.is_empty()).then(|| kept.to_owned())
}

fn hides_or_turns(letter: char) -> bool {
    letter.is_control()
        || matches!(
            letter,
            '\u{AD}'
                | '\u{34F}'
                | '\u{61C}'
                | '\u{115F}'..='\u{1160}'
                | '\u{17B4}'..='\u{17B5}'
                | '\u{180B}'..='\u{180F}'
                | '\u{200B}'..='\u{200F}'
                | '\u{202A}'..='\u{202E}'
                | '\u{2060}'..='\u{206F}'
                | '\u{2800}'
                | '\u{3164}'
                | '\u{FE00}'..='\u{FE0F}'
                | '\u{FEFF}'
                | '\u{FFA0}'
                | '\u{FFF0}'..='\u{FFFB}'
                | '\u{E0000}'..='\u{E0FFF}'
        )
}
