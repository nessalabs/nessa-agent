use serde::Serialize;
use serde_json::{json, Value};

/// The most visits a journal keeps; the oldest leave first.
pub const MAX_VISITS: usize = 2_000;

/// The most rows one listing answers.
pub const PAGE: usize = 200;

#[derive(Clone, Debug, Eq, PartialEq)]
struct Visit {
    id: u64,
    url: String,
    title: String,
    at: u64,
}

/// The pages a person visited, oldest first.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct Journal {
    visits: Vec<Visit>,
    next: u64,
}

/// A visited page offered for an address being typed.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VisitWire {
    /// The page's address.
    pub url: String,
    /// The page's title, or empty.
    pub title: String,
}

/// One visit as the history page lists it.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VisitRowWire {
    /// Names this visit when it is forgotten.
    pub id: String,
    /// The page's address.
    pub url: String,
    /// The page's title, or empty.
    pub title: String,
    /// When it was visited.
    pub at: u64,
}

/// What a search answers.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Found {
    /// The newest pages found.
    pub visits: Vec<VisitWire>,
    /// How many more pages matched.
    pub omitted: usize,
}

/// One page of a listing.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Listed {
    /// The rows, newest first.
    pub rows: Vec<VisitRowWire>,
    /// Whether older rows matched too.
    pub more: bool,
}

impl Journal {
    /// Adds a visit, or refreshes the newest one when it is the same page.
    pub fn visit(&mut self, url: &str, title: &str, at: u64) {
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

    /// Gives the newest visit to `url` its title. True when that changed it.
    pub fn retitle(&mut self, url: &str, title: &str) -> bool {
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

    /// The title last known for `url`.
    pub fn title(&self, url: &str) -> Option<&str> {
        self.visits
            .iter()
            .rev()
            .find(|visit| visit.url == url)
            .map(|visit| visit.title.as_str())
    }

    /// The newest distinct pages that match `query`, at most `limit`. O(visits × distinct pages).
    pub fn search(&self, query: &str, limit: usize) -> Found {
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

    /// Up to [`PAGE`] visits that match `query`, newest first, older than `before`. O(visits).
    pub fn list(&self, query: &str, before: Option<u64>) -> Listed {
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

    /// Removes one visit. True when it was there.
    pub fn forget(&mut self, id: u64) -> bool {
        let before = self.visits.len();
        self.visits.retain(|visit| visit.id != id);
        self.visits.len() != before
    }

    /// Removes every visit.
    pub fn clear(&mut self) {
        self.visits.clear();
    }

    /// The journal as saved.
    pub fn export(&self) -> Value {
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

    /// Reads a saved journal back, leaving out rows that are not valid.
    pub fn restore(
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
}

fn matches(visit: &Visit, needle: &str) -> bool {
    visit.url.to_lowercase().contains(needle) || visit.title.to_lowercase().contains(needle)
}
