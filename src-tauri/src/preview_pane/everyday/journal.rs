//! The profile's browsing history: every page it opened, newest last, with
//! the time it was opened. The History tab lists and searches it, and the
//! address field searches it as the person types. A tab's back and forward
//! list is a separate thing, kept per tab in the store.
//!
//! The journal is the only owner of history. The time of a visit is given by
//! the caller, read from the one wall clock, so the journal itself is pure.

use serde::Serialize;
use serde_json::{json, Value};

/// The newest visits kept. Older ones are dropped as new ones come.
pub(in crate::preview_pane) const MAX_VISITS: usize = 2_000;

/// The most visits one list answer carries; the History tab asks for more.
pub(in crate::preview_pane) const PAGE: usize = 200;

#[derive(Clone, Debug, Eq, PartialEq)]
struct Visit {
    id: u64,
    url: String,
    title: String,
    at: u64,
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub(in crate::preview_pane) struct Journal {
    visits: Vec<Visit>,
    next: u64,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VisitWire {
    pub url: String,
    pub title: String,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VisitRowWire {
    pub id: String,
    pub url: String,
    pub title: String,
    /// Milliseconds since the Unix epoch.
    pub at: u64,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(in crate::preview_pane) struct Found {
    pub visits: Vec<VisitWire>,
    pub omitted: usize,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(in crate::preview_pane) struct Listed {
    pub rows: Vec<VisitRowWire>,
    /// Older matching visits remain past the last row.
    pub more: bool,
}

impl Journal {
    /// A page was opened. The same page as the newest visit again (another
    /// tab opening it, say) moves that visit's time instead of adding a row.
    pub(in crate::preview_pane) fn visit(&mut self, url: &str, title: &str, at: u64) {
        if let Some(last) = self.visits.last_mut() {
            if last.url == url {
                last.at = last.at.max(at);
                if !title.is_empty() {
                    last.title = title.to_owned();
                }
                return;
            }
        }
        self.next = self.next.saturating_add(1);
        self.visits.push(Visit {
            id: self.next,
            url: url.to_owned(),
            title: title.to_owned(),
            at,
        });
        if self.visits.len() > MAX_VISITS {
            let drop = self.visits.len() - MAX_VISITS;
            self.visits.drain(0..drop);
        }
    }

    /// A page learnt its title after it was opened. Returns whether a row changed.
    pub(in crate::preview_pane) fn retitle(&mut self, url: &str, title: &str) -> bool {
        if title.is_empty() {
            return false;
        }
        match self.visits.iter_mut().rev().find(|visit| visit.url == url) {
            Some(visit) if visit.title != title => {
                visit.title = title.to_owned();
                true
            }
            _ => false,
        }
    }

    /// The address field's suggestions: the newest pages matching `query`,
    /// each page once, at most `limit`, and how many more pages matched.
    pub(in crate::preview_pane) fn search(&self, query: &str, limit: usize) -> Found {
        let needle = query.trim().to_lowercase();
        let mut seen: Vec<&str> = Vec::new();
        let mut visits = Vec::new();
        let mut omitted = 0;
        if needle.is_empty() {
            return Found { visits, omitted };
        }
        for visit in self.visits.iter().rev() {
            if seen.contains(&visit.url.as_str()) || !matches(visit, &needle) {
                continue;
            }
            seen.push(&visit.url);
            if visits.len() < limit {
                visits.push(VisitWire {
                    url: visit.url.clone(),
                    title: visit.title.clone(),
                });
            } else {
                omitted += 1;
            }
        }
        Found { visits, omitted }
    }

    /// The History tab's rows: visits matching `query` (every visit when it is
    /// empty), newest first, older than the visit `before` when given.
    pub(in crate::preview_pane) fn list(&self, query: &str, before: Option<u64>) -> Listed {
        let needle = query.trim().to_lowercase();
        let mut rows = Vec::new();
        let mut more = false;
        for visit in self.visits.iter().rev() {
            if before.is_some_and(|before| visit.id >= before) {
                continue;
            }
            if !needle.is_empty() && !matches(visit, &needle) {
                continue;
            }
            if rows.len() == PAGE {
                more = true;
                break;
            }
            rows.push(VisitRowWire {
                id: visit.id.to_string(),
                url: visit.url.clone(),
                title: visit.title.clone(),
                at: visit.at,
            });
        }
        Listed { rows, more }
    }

    /// Removes one visit. Returns whether it was there.
    pub(in crate::preview_pane) fn forget(&mut self, id: u64) -> bool {
        let before = self.visits.len();
        self.visits.retain(|visit| visit.id != id);
        self.visits.len() != before
    }

    pub(in crate::preview_pane) fn clear(&mut self) {
        self.visits.clear();
    }

    pub(in crate::preview_pane) fn export(&self) -> Value {
        json!({
            "next": self.next,
            "visits": self.visits.iter().map(|visit| json!({
                "id": visit.id,
                "url": visit.url,
                "title": visit.title,
                "at": visit.at,
            })).collect::<Vec<_>>(),
        })
    }

    /// Reads a saved journal; rows that do not parse, repeat an id, or break
    /// the oldest-first order are dropped.
    pub(in crate::preview_pane) fn restore(
        value: &Value,
        valid_url: impl Fn(&str) -> bool,
        clean_title: impl Fn(&str) -> String,
    ) -> Self {
        let mut journal = Self::default();
        let Some(rows) = value.get("visits").and_then(Value::as_array) else {
            return journal;
        };
        for row in rows {
            let (Some(id), Some(url), Some(at)) = (
                row.get("id").and_then(Value::as_u64),
                row.get("url").and_then(Value::as_str),
                row.get("at").and_then(Value::as_u64),
            ) else {
                continue;
            };
            if !valid_url(url) {
                continue;
            }
            let title = clean_title(row.get("title").and_then(Value::as_str).unwrap_or(""));
            if journal.visits.last().is_some_and(|last| last.id >= id) {
                continue;
            }
            journal.visits.push(Visit {
                id,
                url: url.to_owned(),
                title,
                at,
            });
        }
        if journal.visits.len() > MAX_VISITS {
            let drop = journal.visits.len() - MAX_VISITS;
            journal.visits.drain(0..drop);
        }
        let saved = value.get("next").and_then(Value::as_u64).unwrap_or(0);
        let newest = journal.visits.last().map_or(0, |visit| visit.id);
        journal.next = saved.max(newest);
        journal
    }

    #[cfg(test)]
    pub(in crate::preview_pane) fn len(&self) -> usize {
        self.visits.len()
    }
}

fn matches(visit: &Visit, needle: &str) -> bool {
    visit.url.to_lowercase().contains(needle) || visit.title.to_lowercase().contains(needle)
}
