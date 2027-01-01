#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(kani, derive(kani::Arbitrary))]
pub enum Standing {
    Looking,
    Found,
    Likely,
    Several,
    NotFound,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(kani, derive(kani::Arbitrary))]
pub struct StandingFacts {
    pub has_answer: bool,
    pub has_claim: bool,
    pub tried: Option<bool>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StandingRefusal {
    AnswerNeeded,
    AnswerTooSoon,
    ClaimNeeded,
    TriedAndDidNotHold,
}

impl Standing {
    pub fn answers(self) -> bool {
        matches!(self, Self::Found | Self::Likely | Self::Several)
    }

    pub fn admits(self, facts: StandingFacts) -> Result<(), StandingRefusal> {
        match (self.answers(), facts.has_answer) {
            (true, false) => return Err(StandingRefusal::AnswerNeeded),
            (false, true) => return Err(StandingRefusal::AnswerTooSoon),
            _ => {}
        }
        if self.answers() && !facts.has_claim {
            return Err(StandingRefusal::ClaimNeeded);
        }
        if self == Self::Found && facts.tried == Some(false) {
            return Err(StandingRefusal::TriedAndDidNotHold);
        }
        Ok(())
    }
}

pub fn causes_itself(causes: &[Vec<usize>]) -> Option<usize> {
    let mut waiting: Vec<usize> = causes.iter().map(Vec::len).collect();
    let mut effects = vec![Vec::new(); causes.len()];
    for (claim, because) in causes.iter().enumerate() {
        for cause in because {
            effects.get_mut(*cause)?.push(claim);
        }
    }
    let mut settled: Vec<usize> = (0..causes.len())
        .filter(|claim| waiting[*claim] == 0)
        .collect();
    while let Some(cause) = settled.pop() {
        for effect in &effects[cause] {
            waiting[*effect] -= 1;
            if waiting[*effect] == 0 {
                settled.push(*effect);
            }
        }
    }
    waiting.iter().position(|left| *left > 0)
}

pub const LINES_AROUND: usize = 2;
pub const MAX_LINE_CHARS: usize = 400;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FoundWords {
    pub line: usize,
    pub times: usize,
    pub before: Vec<String>,
    pub hit: String,
    pub after: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Search {
    pub lines: usize,
    pub found: Option<FoundWords>,
}

pub fn search(text: &str, words: &str) -> Search {
    let words = words.trim();
    let mut lines = 0;
    let mut before: Vec<String> = Vec::new();
    let mut found: Option<FoundWords> = None;
    for raw in text.lines() {
        lines += 1;
        let line = plain_line(raw);
        let at = (!words.is_empty()).then(|| line.find(words)).flatten();
        match (&mut found, at) {
            (Some(found), at) => {
                found.times += usize::from(at.is_some());
                if found.after.len() < LINES_AROUND {
                    found.after.push(clipped(&line, 0, 0));
                }
            }
            (None, Some(at)) => {
                found = Some(FoundWords {
                    line: lines,
                    times: 1,
                    before: std::mem::take(&mut before),
                    hit: clipped(&line, line[..at].chars().count(), words.chars().count()),
                    after: Vec::new(),
                });
            }
            (None, None) => {
                if before.len() == LINES_AROUND {
                    before.remove(0);
                }
                before.push(clipped(&line, 0, 0));
            }
        }
    }
    Search { lines, found }
}

fn plain_line(raw: &str) -> String {
    let mut line = String::with_capacity(raw.len());
    let mut chars = raw.chars().peekable();
    while let Some(char) = chars.next() {
        if char == '\u{1b}' {
            if chars.next_if_eq(&'[').is_some() {
                for escaped in chars.by_ref() {
                    if ('\u{40}'..='\u{7e}').contains(&escaped) {
                        break;
                    }
                }
            }
        } else if char == '\t' || !char.is_control() {
            line.push(char);
        }
    }
    line
}

fn clipped(line: &str, words_at: usize, words: usize) -> String {
    let length = line.chars().count();
    let most = MAX_LINE_CHARS.max(words + MAX_LINE_CHARS / 4);
    if length <= most {
        return line.to_owned();
    }
    let from = words_at
        .saturating_sub(MAX_LINE_CHARS / 8)
        .min(length - most);
    let kept: String = line.chars().skip(from).take(most).collect();
    let start = if from > 0 { "…" } else { "" };
    let end = if from + most < length { "…" } else { "" };
    format!("{start}{kept}{end}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spec_investigate_001_every_state_with_every_answer_and_try() {
        use Standing::*;
        let mut admitted = 0;
        for standing in [Looking, Found, Likely, Several, NotFound] {
            for has_answer in [false, true] {
                for has_claim in [false, true] {
                    for tried in [None, Some(true), Some(false)] {
                        let answers = matches!(standing, Found | Likely | Several);
                        let fits = has_answer == answers
                            && (!answers || has_claim)
                            && !(standing == Found && tried == Some(false));
                        let facts = StandingFacts {
                            has_answer,
                            has_claim,
                            tried,
                        };
                        assert_eq!(
                            standing.admits(facts).is_ok(),
                            fits,
                            "{standing:?} {facts:?}"
                        );
                        admitted += usize::from(fits);
                    }
                }
            }
        }
        assert_eq!(admitted, 20);
    }

    fn reaches_itself(causes: &[Vec<usize>], from: usize) -> bool {
        let mut seen = vec![false; causes.len()];
        let mut next = causes[from].clone();
        while let Some(claim) = next.pop() {
            if claim == from {
                return true;
            }
            if !std::mem::replace(&mut seen[claim], true) {
                next.extend(&causes[claim]);
            }
        }
        false
    }

    #[test]
    fn spec_investigate_001_every_graph_of_three_claims() {
        let mut loops = 0;
        for bits in 0_u32..512 {
            let causes: Vec<Vec<usize>> = (0..3)
                .map(|claim| {
                    (0..3)
                        .filter(|cause| bits & (1 << (claim * 3 + cause)) != 0)
                        .collect()
                })
                .collect();
            let expected = (0..3).any(|claim| reaches_itself(&causes, claim));
            assert_eq!(causes_itself(&causes).is_some(), expected, "{causes:?}");
            loops += usize::from(expected);
        }
        assert_eq!(512 - loops, 25);
    }

    #[test]
    fn spec_investigate_002_quote_is_kept_with_its_place() {
        let log =
            "one\ntwo\nthree\n\u{1b}[31merror\u{1b}[0m: gone\nfive\nsix\nseven\nerror: gone\n";
        let found = search(log, " error: gone ").found.unwrap();
        assert_eq!(found.line, 4);
        assert_eq!(found.times, 2);
        assert_eq!(found.before, ["two", "three"]);
        assert_eq!(found.hit, "error: gone");
        assert_eq!(found.after, ["five", "six"]);
    }

    #[test]
    fn words_that_are_nowhere_say_how_much_was_searched() {
        assert_eq!(
            search("a\nb\n", "c"),
            Search {
                lines: 2,
                found: None
            }
        );
        assert_eq!(search("a\n", "  ").found, None);
    }

    #[test]
    fn a_long_line_is_cut_around_the_words() {
        let line = format!("{}needle{}", "é".repeat(5_000), "x".repeat(5_000));
        let hit = search(&line, "needle").found.unwrap().hit;
        assert!(hit.contains("needle"), "{hit}");
        assert_eq!(hit.chars().count(), MAX_LINE_CHARS + 2);
        let words = "n".repeat(900);
        let line = format!("{}{words}{}", "é".repeat(5_000), "x".repeat(5_000));
        let hit = search(&line, &words).found.unwrap().hit;
        assert!(hit.contains(&words), "{hit}");
    }
}
