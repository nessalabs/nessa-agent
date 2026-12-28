use super::quoted_message::QuotedMessage;
use crate::view::{DecisionActor, OwnerAsk, OwnerDecisionOutcome, Settlement};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ConversationTitle(String);
impl ConversationTitle {
    pub const MAX_CHARS: usize = 48;
    const IMAGE: &'static str = "Image";

    pub fn new(value: &str) -> Result<Self, &'static str> {
        if value.is_empty() || one_line(value) != value || value.chars().count() > Self::MAX_CHARS {
            return Err("invalid conversation title");
        }
        Ok(Self(value.to_owned()))
    }
    pub fn for_message(text: &str, first_file_name: Option<&str>) -> Self {
        let plain = opening(&QuotedMessage::line(text));
        let first_line = plain.lines().map(one_line).find(|line| !line.is_empty());
        let title = first_line
            .into_iter()
            .chain(first_file_name.map(one_line))
            .find(|line| !line.is_empty())
            .map(|line| match line.char_indices().nth(Self::MAX_CHARS) {
                Some((end, _)) => line[..end].trim_end().to_owned(),
                None => line,
            });
        title.map_or_else(|| Self(Self::IMAGE.to_owned()), Self)
    }
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ConversationPreview(String);
impl ConversationPreview {
    pub const MAX_BYTES: usize = 512;
    const ATTACHMENT: &'static str = "Attachment";

    pub fn new(value: &str) -> Result<Self, &'static str> {
        if value.is_empty() || one_line(value) != value || value.len() > Self::MAX_BYTES {
            return Err("invalid conversation preview");
        }
        Ok(Self(value.to_owned()))
    }
    pub fn from_text(text: &str) -> Option<Self> {
        let plain = opening(&QuotedMessage::line(text));
        let line = one_line(&plain);
        let preview = clip(&line, Self::MAX_BYTES).trim_end();
        (!preview.is_empty()).then(|| Self(preview.to_owned()))
    }
    pub fn attachment() -> Self {
        Self(Self::ATTACHMENT.to_owned())
    }
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ConversationSummary {
    title: Option<ConversationTitle>,
    preview: Option<ConversationPreview>,
    updated_at_ms: u64,
    archived: bool,
    ask: Option<OwnerAsk>,
    settled: Option<SettledAsk>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SettledAsk {
    pub ask: OwnerAsk,
    pub outcome: OwnerDecisionOutcome,
}
pub const LATEST_TIME_MS: u64 = 9_007_199_254_740_991;

impl ConversationSummary {
    pub fn new(
        title: Option<ConversationTitle>,
        preview: Option<ConversationPreview>,
        updated_at_ms: u64,
        archived: bool,
    ) -> Result<Self, &'static str> {
        if updated_at_ms > LATEST_TIME_MS {
            return Err("conversation summary time out of range");
        }
        Ok(Self {
            title,
            preview,
            updated_at_ms,
            archived,
            ask: None,
            settled: None,
        })
    }
    #[must_use]
    pub fn with_ask(self, ask: Option<OwnerAsk>) -> Self {
        Self {
            ask,
            settled: None,
            ..self
        }
    }
    pub fn after_message(
        previous: Option<&Self>,
        text: &str,
        first_file_name: Option<&str>,
        at_ms: u64,
    ) -> Self {
        Self {
            title: Some(
                previous
                    .and_then(|summary| summary.title.clone())
                    .unwrap_or_else(|| ConversationTitle::for_message(text, first_file_name)),
            ),
            preview: Some(
                ConversationPreview::from_text(text)
                    .unwrap_or_else(ConversationPreview::attachment),
            ),
            updated_at_ms: later(previous, at_ms),
            archived: false,
            ask: previous.and_then(|summary| summary.ask.clone()),
            settled: None,
        }
    }
    #[must_use]
    pub fn answering(
        mut self,
        ask_id: Option<&str>,
        text: &str,
        settlement: Settlement,
        at_ms: u64,
    ) -> Self {
        if ask_id.is_some() && self.ask.as_ref().map(|ask| ask.ask_id.as_str()) == ask_id {
            if let Some(ask) = self.ask.take() {
                self.updated_at_ms = self.updated_at_ms.max(at_ms);
                let mut outcome = OwnerDecisionOutcome::settled(&ask, text, at_ms, settlement);
                if let OwnerDecisionOutcome::Decided { choice, .. } = &mut outcome {
                    if settlement.by == DecisionActor::AutoPick {
                        *choice = Some(ask.recommended);
                    }
                }
                self.settled = Some(SettledAsk { ask, outcome });
            }
        }
        self
    }
    #[must_use]
    pub fn withdrawing(mut self, ask_id: &str, at_ms: u64) -> Self {
        if self.ask.as_ref().map(|ask| ask.ask_id.as_str()) == Some(ask_id) {
            if let Some(ask) = self.ask.take() {
                self.settled = Some(SettledAsk {
                    ask,
                    outcome: OwnerDecisionOutcome::Withdrawn { at_ms },
                });
            }
        }
        self
    }
    pub fn after_asking(previous: Option<&Self>, ask: OwnerAsk) -> Self {
        let settled = previous
            .and_then(|summary| summary.ask.clone())
            .filter(|earlier| earlier.ask_id != ask.ask_id)
            .map(|earlier| SettledAsk {
                ask: earlier,
                outcome: OwnerDecisionOutcome::Replaced {
                    by: ask.ask_id.clone(),
                    at_ms: ask.asked_at_ms,
                },
            });
        Self {
            title: previous.and_then(|summary| summary.title.clone()),
            preview: previous.and_then(|summary| summary.preview.clone()),
            updated_at_ms: later(previous, ask.asked_at_ms),
            archived: false,
            ask: Some(ask),
            settled,
        }
    }
    pub fn after_reply(previous: Option<&Self>, reply: &str, at_ms: u64) -> Option<Self> {
        Some(Self {
            title: previous.and_then(|summary| summary.title.clone()),
            preview: Some(ConversationPreview::from_text(reply)?),
            updated_at_ms: later(previous, at_ms),
            archived: previous.is_some_and(|summary| summary.archived),
            ask: previous.and_then(|summary| summary.ask.clone()),
            settled: None,
        })
    }
    pub fn after_archiving(&self, archived: bool) -> Self {
        Self {
            archived,
            settled: None,
            ..self.clone()
        }
    }
    pub fn after_renaming(&self, title: ConversationTitle) -> Self {
        Self {
            title: Some(title),
            settled: None,
            ..self.clone()
        }
    }
    pub fn after_forking(
        source: Option<&Self>,
        title: Option<ConversationTitle>,
        side: bool,
        at_ms: u64,
    ) -> Option<Self> {
        if source.is_none() && title.is_none() && !side {
            return None;
        }
        Some(Self {
            title: title.or_else(|| source?.title.clone()),
            preview: source
                .filter(|_| !side)
                .and_then(|source| source.preview.clone()),
            updated_at_ms: at_ms.min(LATEST_TIME_MS),
            archived: false,
            ask: None,
            settled: None,
        })
    }
    pub fn title(&self) -> Option<&ConversationTitle> {
        self.title.as_ref()
    }
    pub fn preview(&self) -> Option<&ConversationPreview> {
        self.preview.as_ref()
    }
    pub fn updated_at_ms(&self) -> u64 {
        self.updated_at_ms
    }
    pub fn archived(&self) -> bool {
        self.archived
    }
    pub fn ask(&self) -> Option<&OwnerAsk> {
        self.ask.as_ref()
    }
    pub fn settled(&self) -> Option<&SettledAsk> {
        self.settled.as_ref()
    }
}

fn later(previous: Option<&ConversationSummary>, at_ms: u64) -> u64 {
    previous
        .map_or(at_ms, |summary| {
            summary.updated_at_ms.saturating_add(1).max(at_ms)
        })
        .min(LATEST_TIME_MS)
}

const READ_BYTES: usize = 8192;

fn opening(text: &str) -> String {
    let mut read = 0;
    let mut at = 0;
    let mut fenced = false;
    for line in text.split_inclusive('\n') {
        let content = line.strip_suffix('\n').unwrap_or(line);
        let content = content.strip_suffix('\r').unwrap_or(content);
        let trimmed = content.trim_start();
        if trimmed.starts_with("```") || trimmed.starts_with("~~~") {
            fenced = !fenced;
            at += line.len();
            continue;
        }
        if fenced || is_table_row(trimmed) {
            at += line.len();
            continue;
        }
        let said = without_line_markers(content);
        if said.chars().any(|c| !(c.is_whitespace() || c.is_control())) {
            let start = at + (content.len() - said.len());
            if read >= READ_BYTES {
                return plain_text(clip(&text[start..], READ_BYTES));
            }
            let probe = clip(said, READ_BYTES);
            read += probe.len();
            if !one_line(&plain_text(probe)).is_empty() {
                return plain_text(clip(&text[start..], READ_BYTES));
            }
        }
        at += line.len();
    }
    String::new()
}

fn clip(value: &str, bytes: usize) -> &str {
    let mut end = value.len().min(bytes);
    while !value.is_char_boundary(end) {
        end -= 1;
    }
    &value[..end]
}

fn one_line(value: &str) -> String {
    value
        .split(|c: char| c.is_whitespace() || c.is_control())
        .filter(|word| !word.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

fn plain_text(text: &str) -> String {
    let mut plain = String::with_capacity(text.len());
    let mut fenced = false;
    for line in text.lines() {
        let trimmed = line.trim_start();
        if trimmed.starts_with("```") || trimmed.starts_with("~~~") {
            fenced = !fenced;
            continue;
        }
        if fenced || is_table_row(trimmed) {
            continue;
        }
        let chars: Vec<char> = without_line_markers(line).chars().collect();
        plain_inline(&chars, &mut plain);
        plain.push('\n');
    }
    plain
}

fn is_table_row(line: &str) -> bool {
    line.starts_with('|')
        || (line.contains('|')
            && line.contains('-')
            && line
                .chars()
                .all(|c| matches!(c, '|' | '-' | ':' | ' ' | '\t')))
}

fn without_line_markers(mut line: &str) -> &str {
    loop {
        let indented = line.trim_start_matches(' ');
        if line.len() - indented.len() > 3 {
            return line;
        }
        match after_line_marker(indented) {
            Some(rest) => line = rest,
            None => return line,
        }
    }
}

fn after_line_marker(line: &str) -> Option<&str> {
    let hashes = line.bytes().take_while(|byte| *byte == b'#').count();
    if (1..=6).contains(&hashes) {
        return line[hashes..].strip_prefix(' ');
    }
    for marker in ["> ", "- ", "* ", "+ "] {
        if let Some(rest) = line.strip_prefix(marker) {
            return Some(rest);
        }
    }
    let digits = line.bytes().take_while(u8::is_ascii_digit).count();
    if !(1..=9).contains(&digits) {
        return None;
    }
    let rest = &line[digits..];
    rest.strip_prefix(". ").or_else(|| rest.strip_prefix(") "))
}

fn plain_inline(chars: &[char], plain: &mut String) {
    let mut at = 0;
    while at < chars.len() {
        let current = chars[at];
        let bracket = if current == '!' { at + 1 } else { at };
        if chars.get(bracket) == Some(&'[') {
            if let Some((text_end, after)) = link(chars, bracket) {
                plain_inline(&chars[bracket + 1..text_end], plain);
                at = after;
                continue;
            }
        }
        if matches!(current, '*' | '_' | '~' | '`') {
            let run = run_length(chars, at);
            if let Some(close) = closing_delimiter(chars, at, run) {
                let inner = &chars[at + run..close];
                if current == '`' {
                    plain.extend(inner);
                } else {
                    plain_inline(inner, plain);
                }
                at = close + run;
            } else {
                plain.extend(&chars[at..at + run]);
                at += run;
            }
            continue;
        }
        plain.push(current);
        at += 1;
    }
}

fn link(chars: &[char], open: usize) -> Option<(usize, usize)> {
    let text_end = open + 1 + chars[open + 1..].iter().position(|c| *c == ']')?;
    if chars.get(text_end + 1) != Some(&'(') {
        return None;
    }
    let address_end = text_end + 2 + chars[text_end + 2..].iter().position(|c| *c == ')')?;
    Some((text_end, address_end + 1))
}

fn run_length(chars: &[char], at: usize) -> usize {
    chars[at..].iter().take_while(|c| **c == chars[at]).count()
}

fn closing_delimiter(chars: &[char], open: usize, run: usize) -> Option<usize> {
    let delimiter = chars[open];
    let is_mark = match delimiter {
        '*' | '_' => run <= 2,
        '~' => run == 2,
        _ => true,
    };
    let after_word = open
        .checked_sub(1)
        .is_some_and(|before| chars[before].is_alphanumeric());
    if !is_mark || after_word || chars.get(open + run).is_none_or(|c| c.is_whitespace()) {
        return None;
    }
    let mut at = open + run;
    while at < chars.len() {
        if chars[at] != delimiter {
            at += 1;
            continue;
        }
        let length = run_length(chars, at);
        if length == run
            && !chars[at - 1].is_whitespace()
            && !chars
                .get(at + length)
                .is_some_and(|next| next.is_alphanumeric())
        {
            return Some(at);
        }
        at += length;
    }
    None
}

#[cfg(test)]
#[path = "../../tests/summary.rs"]
mod tests;
