const MAX_DEVICE_NAME: usize = 100;
const FALLBACK_NAME: &str = "Nessa";

pub fn listed_name(machine: Option<String>) -> String {
    machine
        .filter(|name| {
            (1..=MAX_DEVICE_NAME).contains(&name.len()) && !name.chars().any(refused_in_a_name)
        })
        .unwrap_or_else(|| FALLBACK_NAME.to_owned())
}

fn refused_in_a_name(letter: char) -> bool {
    letter.is_control()
        || matches!(
            letter,
            '\u{2028}' | '\u{2029}' | '\u{202A}'..='\u{202E}' | '\u{2066}'..='\u{2069}'
        )
}
