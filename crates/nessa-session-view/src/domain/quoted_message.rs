use std::borrow::Cow;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PassageKind {
    Quote,
    Element,
}

impl PassageKind {
    const ALL: [Self; 2] = [Self::Quote, Self::Element];

    const fn open(self) -> &'static str {
        match self {
            Self::Quote => "<chat-quote>",
            Self::Element => "<page-element>",
        }
    }

    const fn close(self) -> &'static str {
        match self {
            Self::Quote => "</chat-quote>",
            Self::Element => "</page-element>",
        }
    }

    fn opened_by(line: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|kind| kind.open() == line)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct QuotedPassage {
    pub kind: PassageKind,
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

fn escaped_open(line: &str) -> bool {
    PassageKind::ALL
        .into_iter()
        .any(|kind| escaped(line, kind.open()))
}

fn quote_line(line: &str) -> Option<&str> {
    match line.strip_prefix('>')? {
        "" => Some(""),
        rest => rest.strip_prefix(' '),
    }
}

impl QuotedPassage {
    fn line(&self) -> &str {
        match self.kind {
            PassageKind::Quote => &self.quote,
            PassageKind::Element => self.quote.split('\n').next().unwrap_or(""),
        }
    }
}

impl QuotedMessage {
    pub fn parse(message: &str) -> Option<Self> {
        let opening = message.split('\n').next().unwrap_or("");
        if PassageKind::opened_by(opening).is_none() && !escaped_open(opening) {
            return None;
        }
        let all: Vec<&str> = message.split('\n').collect();
        let mut passages = Vec::new();
        let mut at = 0;
        while let Some(kind) = all.get(at).and_then(|line| PassageKind::opened_by(line)) {
            let close = kind.close();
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
                while let Some(text) = all.get(line).filter(|text| **text != close) {
                    comment.push(if escaped(text, close) {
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
            if all.get(line) != Some(&close) {
                return None;
            }
            passages.push(QuotedPassage {
                kind,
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
        if passages.is_empty() && !escaped_open(first) {
            return None;
        }
        let text = match rest.split_first() {
            Some((first, after)) if escaped_open(first) => std::iter::once(&first[1..])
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
            Some(first) => Cow::Owned(first.line().to_owned()),
            None => Cow::Owned(String::new()),
        }
    }
}

#[cfg(test)]
#[path = "../../tests/quoted_message.rs"]
mod tests;
