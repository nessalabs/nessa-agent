const MOST_WORDS: usize = 5;
const LONGEST_WORD: usize = 12;
const MOST_LOOKED_AT: usize = 200;
const SECRET_STEMS: [&str; 10] = [
    "passw",
    "passphrase",
    "passcode",
    "passkey",
    "pwd",
    "secret",
    "credential",
    "token",
    "apikey",
    "privatekey",
];
const SECRET_WORDS: [&str; 5] = ["pass", "pin", "pins", "key", "keys"];

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BranchWords(String);

fn is_plain(word: &str) -> bool {
    (1..=LONGEST_WORD).contains(&word.len()) && word.bytes().all(|byte| byte.is_ascii_alphabetic())
}

fn parts_of(word: &str) -> Vec<String> {
    let mut parts = vec![String::new()];
    let mut was_small = false;
    let mut letters = word.chars().peekable();
    while let Some(each) = letters.next() {
        let is_small_next = letters.peek().is_some_and(char::is_ascii_lowercase);
        let begins = each.is_ascii_uppercase() && (was_small || is_small_next);
        let is_letter = each.is_ascii_alphabetic();
        if !is_letter || begins {
            parts.push(String::new());
        }
        if let (true, Some(part)) = (is_letter, parts.last_mut()) {
            part.push(each.to_ascii_lowercase());
        }
        was_small = each.is_ascii_lowercase();
    }
    parts
}

fn says_a_secret(word: &str) -> bool {
    let parts = parts_of(word);
    let joined = parts.concat();
    SECRET_STEMS.iter().any(|stem| joined.contains(stem))
        || parts
            .iter()
            .any(|part| SECRET_WORDS.contains(&part.as_str()))
}

impl BranchWords {
    pub fn of(text: &str) -> Option<Self> {
        let said: Vec<_> = text.split_whitespace().take(MOST_LOOKED_AT).collect();
        if said.iter().any(|word| says_a_secret(word)) {
            return None;
        }
        let words: Vec<_> = said
            .iter()
            .map(|word| word.trim_matches(|each: char| ".,;:!?()\"'*_`".contains(each)))
            .filter(|word| is_plain(word))
            .map(str::to_ascii_lowercase)
            .take(MOST_WORDS)
            .collect();
        (!words.is_empty()).then(|| Self(words.join("-")))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}
