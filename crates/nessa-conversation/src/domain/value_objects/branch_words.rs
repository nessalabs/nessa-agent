const MOST_WORDS: usize = 5;
const LONGEST_WORD: usize = 12;
const MOST_LOOKED_AT: usize = 200;
const SAYS_A_SECRET: [&str; 7] = [
    "password",
    "passwords",
    "passphrase",
    "passcode",
    "secret",
    "credential",
    "credentials",
];

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BranchWords(String);

fn is_plain(word: &str) -> bool {
    (1..=LONGEST_WORD).contains(&word.len()) && word.bytes().all(|byte| byte.is_ascii_alphabetic())
}

impl BranchWords {
    pub fn of(text: &str) -> Option<Self> {
        let trims = |word: &str| {
            word.trim_matches(|each: char| ".,;:!?()\"'".contains(each))
                .to_ascii_lowercase()
        };
        let said: Vec<_> = text
            .split_whitespace()
            .take(MOST_LOOKED_AT)
            .map(trims)
            .collect();
        if said
            .iter()
            .any(|word| SAYS_A_SECRET.contains(&word.as_str()))
        {
            return None;
        }
        let words: Vec<_> = said
            .into_iter()
            .filter(|word| is_plain(word))
            .take(MOST_WORDS)
            .collect();
        (!words.is_empty()).then(|| Self(words.join("-")))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}
