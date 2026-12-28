use super::{TerminalError, TerminalHub, TerminalLink, TerminalOwner, TerminalSignal};
use serde::Deserialize;
use std::collections::VecDeque;
use std::time::Duration;

pub const MAX_READ_LINES: usize = 500;
const MAX_READ_BYTES: usize = 48 * 1024;
const PAGE: u16 = 60;
const ASK_AGAIN_AFTER: Duration = Duration::from_millis(500);
const ANSWER_WITHIN: Duration = Duration::from_secs(5);
const VIEW: &str = "read";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TerminalText {
    pub start: u64,
    pub lines: Vec<String>,
    pub total: u64,
}

#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "lowercase")]
enum Shown {
    Frame {
        total: u64,
    },
    History(Page),
    Error {},
    #[serde(other)]
    Other,
}

#[derive(Deserialize)]
struct Page {
    start: u64,
    rows: Vec<ShownRow>,
    total: u64,
}

#[derive(Deserialize)]
struct ShownRow {
    cells: Vec<(String, u8, u32)>,
}

impl ShownRow {
    fn text(self) -> String {
        let mut text = String::new();
        for (cell, width, _) in self.cells {
            if cell.is_empty() && width > 0 {
                text.push(' ');
            } else {
                text.push_str(&cell);
            }
        }
        text.truncate(text.trim_end().len());
        while encoded(&text) > MAX_READ_BYTES {
            let mut end = text.len() / 2;
            while !text.is_char_boundary(end) {
                end -= 1;
            }
            text.truncate(end);
        }
        text
    }
}

struct Reading {
    link: TerminalLink,
    signals: super::TerminalSignals,
    id: String,
}

impl Reading {
    async fn shown(&mut self) -> Result<Shown, TerminalError> {
        loop {
            let Some(signal) = self.signals.recv().await else {
                return Err(TerminalError::Unavailable);
            };
            let TerminalSignal::Output { message, .. } = signal else {
                continue;
            };
            match serde_json::from_str(&message) {
                Ok(Shown::Other) => {}
                Ok(Shown::Error {}) | Err(_) => return Err(TerminalError::Unavailable),
                Ok(shown) => return Ok(shown),
            }
        }
    }

    async fn total(&mut self) -> Result<u64, TerminalError> {
        loop {
            if let Shown::Frame { total } = self.shown().await? {
                return Ok(total);
            }
        }
    }

    async fn page(&mut self, start: u64, count: u16) -> Result<Page, TerminalError> {
        loop {
            self.link.history(&self.id, VIEW, start, count)?;
            let answer = nessa_timer::clock::timeout(ASK_AGAIN_AFTER, async {
                loop {
                    if let Shown::History(page) = self.shown().await? {
                        if page.start == start || page.total <= start {
                            return Ok(page);
                        }
                    }
                }
            });
            if let Ok(page) = answer.await {
                return page;
            }
        }
    }

    async fn between(&mut self, start: u64, end: u64) -> Result<Vec<String>, TerminalError> {
        let mut lines = Vec::new();
        let mut at = start;
        while at < end {
            let count = u16::try_from(end - at).unwrap_or(PAGE).min(PAGE);
            let page = self.page(at, count).await?;
            if page.rows.is_empty() {
                return Err(TerminalError::Unavailable);
            }
            at = page.start + page.rows.len() as u64;
            lines.extend(page.rows.into_iter().map(ShownRow::text));
        }
        Ok(lines)
    }

    async fn from(&mut self, start: u64, count: usize) -> Result<TerminalText, TerminalError> {
        let total = self.total().await?;
        let start = start.min(total);
        let end = total.min(start.saturating_add(count as u64));
        let mut lines = self.between(start, end).await?;
        let mut held = 0;
        let fits = lines
            .iter()
            .take_while(|line| {
                held += encoded(line);
                held <= MAX_READ_BYTES
            })
            .count();
        lines.truncate(fits);
        Ok(TerminalText {
            start,
            lines,
            total,
        })
    }

    async fn newest(&mut self, count: usize) -> Result<TerminalText, TerminalError> {
        let total = self.total().await?;
        let mut lines: VecDeque<String> = VecDeque::new();
        let mut start = total;
        while start > 0 && lines.len() < count {
            let from = start.saturating_sub(u64::from(PAGE));
            for line in self.between(from, start).await?.into_iter().rev() {
                if !(lines.is_empty() && line.is_empty()) {
                    lines.push_front(line);
                }
            }
            start = from;
        }
        let mut held = 0;
        let fits = lines
            .iter()
            .rev()
            .take(count)
            .take_while(|line| {
                held += encoded(line);
                held <= MAX_READ_BYTES
            })
            .count();
        let skipped = lines.len() - fits;
        Ok(TerminalText {
            start: start + skipped as u64,
            lines: lines.into_iter().skip(skipped).collect(),
            total,
        })
    }
}

fn encoded(line: &str) -> usize {
    serde_json::to_string(line).map_or(usize::MAX, |text| text.len() + 1)
}

pub async fn read(
    hub: &TerminalHub,
    owner: TerminalOwner,
    id: &str,
    start: Option<u64>,
    count: usize,
) -> Result<TerminalText, TerminalError> {
    let (link, signals) = hub.connect_as(owner.clone(), owner);
    link.look(id, VIEW)?;
    let mut reading = Reading {
        link,
        signals,
        id: id.to_owned(),
    };
    let count = count.min(MAX_READ_LINES);
    nessa_timer::clock::timeout(ANSWER_WITHIN, async {
        match start {
            Some(start) => reading.from(start, count).await,
            None => reading.newest(count).await,
        }
    })
    .await
    .unwrap_or(Err(TerminalError::Unavailable))
}
