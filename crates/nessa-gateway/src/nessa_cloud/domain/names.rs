const MAX_DEVICE_NAME: usize = 100;
const FALLBACK_NAME: &str = "Nessa";

pub fn listed_name(machine: Option<String>) -> String {
    machine
        .filter(|name| {
            (1..=MAX_DEVICE_NAME).contains(&name.len()) && !name.chars().any(refused_in_a_name)
        })
        .unwrap_or_else(|| FALLBACK_NAME.to_owned())
}

const MOST_SHOWN_BYTES: usize = 64;

pub fn shown_name(listed: &str) -> Option<String> {
    let mut shown = String::new();
    for letter in listed.chars().filter(|letter| !refused_in_a_name(*letter)) {
        if shown.len() + letter.len_utf8() > MOST_SHOWN_BYTES {
            break;
        }
        shown.push(letter);
    }
    let shown = shown.trim();
    (!shown.is_empty()).then(|| shown.to_owned())
}

fn refused_in_a_name(letter: char) -> bool {
    letter.is_control()
        || matches!(
            letter,
            '\u{00AD}' | '\u{061C}' | '\u{200B}'..='\u{200F}' | '\u{2060}'..='\u{2064}' | '\u{FEFF}'
            | '\u{2028}' | '\u{2029}' | '\u{202A}'..='\u{202E}' | '\u{2066}'..='\u{2069}'
        )
}
