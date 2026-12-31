const MOST_WORDS: usize = 5;
const LONGEST_WORD: usize = 12;
const MOST_LOOKED_AT: usize = 200;
const SECRET_STEMS: [&str; 8] = [
    "passw",
    "passphrase",
    "passcode",
    "pwd",
    "secret",
    "credential",
    "apikey",
    "privatekey",
];
const SECRET_WORDS: [&str; 5] = ["pass", "pin", "token", "tokens", "key"];

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BranchWords(String);

fn is_plain(word: &str) -> bool {
    (1..=LONGEST_WORD).contains(&word.len()) && word.bytes().all(|byte| byte.is_ascii_alphabetic())
}

fn says_a_secret(word: &str) -> bool {
    let joined: String = word.chars().filter(char::is_ascii_alphabetic).collect();
    SECRET_STEMS.iter().any(|stem| joined.contains(stem))
        || word
            .split(|each: char| !each.is_ascii_alphabetic())
            .any(|part| SECRET_WORDS.contains(&part))
}

impl BranchWords {
    pub fn of(text: &str) -> Option<Self> {
        let said: Vec<_> = text
            .split_whitespace()
            .take(MOST_LOOKED_AT)
            .map(str::to_ascii_lowercase)
            .collect();
        if said.iter().any(|word| says_a_secret(word)) {
            return None;
        }
        let words: Vec<_> = said
            .iter()
            .map(|word| word.trim_matches(|each: char| ".,;:!?()\"'*_`".contains(each)))
            .filter(|word| is_plain(word))
            .take(MOST_WORDS)
            .collect();
        (!words.is_empty()).then(|| Self(words.join("-")))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}
