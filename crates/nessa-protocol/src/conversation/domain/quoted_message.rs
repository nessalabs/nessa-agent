use std::borrow::Cow;

const OPEN: &str = "<chat-quote>";
const CLOSE: &str = "</chat-quote>";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct QuotedPassage {
    pub quote: String,
    pub comment: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct QuotedMessage {
    pub passages: Vec<QuotedPassage>,
    pub text: String,
}

fn escaped(line: &str, tag: &str) -> bool {
    line.starts_with('\\') && line.trim_start_matches('\\') == tag
}

fn quote_line(line: &str) -> Option<&str> {
    match line.strip_prefix('>')? {
        "" => Some(""),
        rest => rest.strip_prefix(' '),
    }
}

impl QuotedMessage {
    pub fn parse(message: &str) -> Option<Self> {
        let opening = message.split('\n').next().unwrap_or("");
        if opening != OPEN && !escaped(opening, OPEN) {
            return None;
        }
        let all: Vec<&str> = message.split('\n').collect();
        let mut passages = Vec::new();
        let mut at = 0;
        while all.get(at) == Some(&OPEN) {
            let mut line = at + 1;
            let mut quoted = Vec::new();
            while let Some(said) = all.get(line).and_then(|text| quote_line(text)) {
                quoted.push(said);
                line += 1;
            }
            if quoted.is_empty() {
                return None;
            }
            let mut comment = Vec::new();
            if all.get(line) == Some(&"") {
                line += 1;
                while let Some(text) = all.get(line).filter(|text| **text != CLOSE) {
                    comment.push(if escaped(text, CLOSE) {
                        &text[1..]
                    } else {
                        text
                    });
                    line += 1;
                }
                if comment.is_empty() {
                    return None;
                }
            }
            if all.get(line) != Some(&CLOSE) {
                return None;
            }
            passages.push(QuotedPassage {
                quote: quoted.join("\n"),
                comment: comment.join("\n"),
            });
            at = line + 1;
            if at == all.len() {
                break;
            }
            if !all[at].is_empty() {
                return None;
            }
            at += 1;
            if at == all.len() {
                return None;
            }
        }
        let rest = &all[at.min(all.len())..];
        let first = rest.first().copied().unwrap_or("");
        if passages.is_empty() && !escaped(first, OPEN) {
            return None;
        }
        let text = match rest.split_first() {
            Some((first, after)) if escaped(first, OPEN) => std::iter::once(&first[1..])
                .chain(after.iter().copied())
                .collect::<Vec<_>>()
                .join("\n"),
            _ => rest.join("\n"),
        };
        Some(Self { passages, text })
    }

    pub fn line(message: &str) -> Cow<'_, str> {
        let Some(quoted) = Self::parse(message) else {
            return Cow::Borrowed(message);
        };
        if !quoted.text.is_empty() {
            return Cow::Owned(quoted.text);
        }
        match quoted.passages.into_iter().next() {
            Some(first) if !first.comment.is_empty() => Cow::Owned(first.comment),
            Some(first) => Cow::Owned(first.quote),
            None => Cow::Owned(String::new()),
        }
    }
}

#[cfg(test)]
#[path = "../../../tests/conversation/quoted_message.rs"]
mod tests;
