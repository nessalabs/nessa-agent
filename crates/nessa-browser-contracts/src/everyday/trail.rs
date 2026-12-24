//! A tab's pages one way, nearest first.
//!
//! ```text
//! kept before ─┐                                      ┌─ kept after
//!              └─▶ [ the view's live entries ] ◀──────┘
//! ```
//!
//! The view's own history is the truth for every page this view opened. What
//! the tab kept from before the view stands on each side of it. Loading a kept
//! page puts a new entry at the end of the view's history, so the entries there
//! until then are dead: their pages move to the kept side they now stand on.
//! There, neighbours with one address are one page, since loading an address
//! over itself goes nowhere.
//! Pages are never matched by address.

use std::collections::BTreeSet;

use super::HistoryStack;
use crate::page::PageUrl;

/// Which way through a tab's pages a sideways gesture goes.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SwipeWay {
    /// Toward the page before.
    Back,
    /// Toward the page after.
    Forward,
}

/// One entry of a view's own history.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ViewEntry {
    /// The entry's own number. No other entry of the view ever has it.
    pub id: u64,
    /// Its address, or nothing when it is not a page a tab keeps.
    pub url: Option<PageUrl>,
    /// The address first asked for, before any redirect.
    pub asked: Option<PageUrl>,
    /// Its title, or nothing when it had none.
    pub title: String,
}

/// A view's own history, oldest first.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct ViewHistory {
    /// Every entry, before and after the one shown.
    pub entries: Vec<ViewEntry>,
    /// The one shown.
    pub at: usize,
    /// Whether another page is on its way.
    pub loading: bool,
}

/// Where a page of the trail is.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum TrailPlace {
    /// The view's own entry with this number.
    View(u64),
    /// Only in the tab's kept history. Going there loads it.
    Kept,
}

/// One page a tab can go straight to.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct TrailPage {
    /// Its address.
    pub url: PageUrl,
    /// Its title, or nothing when it had none.
    pub title: String,
    /// Where it is.
    pub place: TrailPlace,
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
struct Sides {
    before: Vec<PageUrl>,
    after: Vec<PageUrl>,
    dead: BTreeSet<u64>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
enum Going {
    View(u64),
    Kept(Sides, PageUrl),
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
struct Visits {
    newest: u64,
    noted: Option<(u64, PageUrl)>,
    revisiting: bool,
    revisited: Option<u64>,
}

/// One view's place in its tab's pages, and the page it is on its way to.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct Trail {
    sides: Sides,
    going: Option<Going>,
    visits: Visits,
}

impl Trail {
    /// The trail of a view that opens `page` in a tab that kept `kept`.
    pub fn open(kept: &HistoryStack, page: Option<&PageUrl>) -> Self {
        let entries = kept.entries();
        let Some(at) = kept.index().map(|index| index as usize) else {
            return Self::default();
        };
        let revisiting = entries.get(at) == page;
        let (before, after) = if revisiting {
            (&entries[..at], &entries[at + 1..])
        } else {
            (&entries[..=at], &entries[..0])
        };
        let sides = Sides {
            before: before.to_vec(),
            after: after.to_vec(),
            dead: BTreeSet::new(),
        };
        Self {
            going: page.map(|page| Going::Kept(sides.clone(), page.clone())),
            sides,
            visits: Visits {
                revisiting,
                ..Visits::default()
            },
        }
    }

    /// Take in what the view did since the last look.
    pub fn settle(&mut self, view: &ViewHistory) {
        let Some(shown) = view.entries.get(view.at) else {
            return;
        };
        match self.going.take() {
            Some(Going::Kept(sides, url)) => {
                let came = view.entries.iter().find(|entry| {
                    !sides.dead.contains(&entry.id)
                        && entry.asked.as_ref().is_none_or(|asked| *asked == url)
                });
                if let Some(came) = came {
                    if std::mem::take(&mut self.visits.revisiting) {
                        self.visits.revisited = Some(came.id);
                    }
                    self.sides = Sides {
                        dead: view
                            .entries
                            .iter()
                            .map(|entry| entry.id)
                            .take_while(|id| *id != came.id)
                            .collect(),
                        ..sides
                    };
                } else if view.loading {
                    self.going = Some(Going::Kept(sides, url));
                }
            }
            Some(Going::View(id)) if id != shown.id && view.loading => {
                self.going = Some(Going::View(id));
            }
            _ => {}
        }
        if self.sides.dead.contains(&shown.id) {
            let mut before = std::mem::take(&mut self.sides.before);
            before.extend(self.live(view).filter_map(|(_, entry)| entry.url.clone()));
            before.dedup();
            if before.last() == shown.url.as_ref() {
                before.pop();
            }
            self.sides = Sides {
                before,
                after: Vec::new(),
                dead: view
                    .entries
                    .iter()
                    .map(|entry| entry.id)
                    .filter(|id| *id != shown.id)
                    .collect(),
            };
        }
    }

    /// The pages one way, nearest first, from the page the view is going to.
    pub fn pages(&self, view: &ViewHistory, way: SwipeWay) -> Vec<TrailPage> {
        self.rows(view, way)
            .into_iter()
            .map(|row| row.page)
            .collect()
    }

    /// Take `steps` of them. Returns the page to go to. Loading the address
    /// already shown makes no new entry, so such a page is the one shown.
    pub fn step(&mut self, view: &ViewHistory, way: SwipeWay, steps: usize) -> Option<TrailPage> {
        let Row { mut page, kept } = steps
            .checked_sub(1)
            .and_then(|at| self.rows(view, way).into_iter().nth(at))?;
        if let TrailPlace::View(id) = page.place {
            self.going = Some(Going::View(id));
            return Some(page);
        }
        let (pages, from) = self.line(view);
        let to = match way {
            SwipeWay::Back => kept,
            SwipeWay::Forward => from + kept,
        };
        let (mut before, mut after) = (pages[..to].to_vec(), pages[to + 1..].to_vec());
        before.push(page.url.clone());
        before.dedup();
        before.pop();
        after.insert(0, page.url.clone());
        after.dedup();
        after.remove(0);
        let mut sides = Sides {
            before,
            after,
            dead: view.entries.iter().map(|entry| entry.id).collect(),
        };
        let shown = view.entries.get(view.at);
        match shown.filter(|shown| shown.url.as_ref() == Some(&page.url)) {
            Some(shown) => {
                sides.dead.remove(&shown.id);
                self.sides = sides;
                self.going = None;
                page.place = TrailPlace::View(shown.id);
            }
            None => {
                self.visits.revisiting = true;
                self.going = Some(Going::Kept(sides, page.url.clone()));
            }
        }
        Some(page)
    }

    /// The tab's pages, oldest first, and the one shown, as a restart restores
    /// them.
    pub fn whole(&self, view: &ViewHistory) -> Option<(Vec<PageUrl>, usize)> {
        view.entries.get(view.at)?;
        let behind = |at: usize| {
            self.live(view)
                .take_while(|(each, _)| *each <= at)
                .filter(|(_, entry)| entry.url.is_some())
                .count()
        };
        let at = (self.sides.before.len() + behind(view.at)).checked_sub(1)?;
        let pages = self.standing(view);
        let same = |to: usize| {
            pages[..=to]
                .windows(2)
                .filter(|two| two[0] == two[1])
                .count()
        };
        let at = at - same(at);
        let mut pages = pages;
        pages.dedup();
        Some((pages, at))
    }

    /// Whether every entry of the view is a live one and no page is on its way.
    /// The view's own step back or forward can only then go nowhere else.
    pub fn is_views(&self) -> bool {
        self.going.is_none() && self.sides.dead.is_empty()
    }

    /// Whether the page shown is a new visit since the last call. A page gone
    /// back to is not one, and neither is one a restart restored.
    pub fn visited(&mut self, view: &ViewHistory) -> bool {
        let shown = view.entries.get(view.at);
        let Some((id, url)) = shown.and_then(|shown| Some((shown.id, shown.url.clone()?))) else {
            return false;
        };
        let was = self.visits.noted.replace((id, url.clone()));
        if id > self.visits.newest {
            self.visits.newest = id;
            return self.visits.revisited != Some(id);
        }
        was.is_some_and(|(noted, address)| noted == id && address != url)
    }

    /// Forget every page but the one shown.
    pub fn clear(&mut self, view: &ViewHistory) {
        let shown = view.entries.get(view.at).map(|entry| entry.id);
        self.going = None;
        self.sides = Sides {
            dead: view
                .entries
                .iter()
                .map(|entry| entry.id)
                .filter(|id| Some(*id) != shown)
                .collect(),
            ..Sides::default()
        };
    }

    fn live<'a>(&'a self, view: &'a ViewHistory) -> impl Iterator<Item = (usize, &'a ViewEntry)> {
        view.entries
            .iter()
            .enumerate()
            .filter(|(_, entry)| !self.sides.dead.contains(&entry.id))
    }

    fn after(&self, view: &ViewHistory) -> &[PageUrl] {
        if self.live(view).count() > 1 {
            &[]
        } else {
            &self.sides.after
        }
    }

    fn standing(&self, view: &ViewHistory) -> Vec<PageUrl> {
        let live = self.live(view).filter_map(|(_, entry)| entry.url.clone());
        self.sides
            .before
            .iter()
            .cloned()
            .chain(live)
            .chain(self.after(view).iter().cloned())
            .collect()
    }

    fn line(&self, view: &ViewHistory) -> (Vec<PageUrl>, usize) {
        if let Some(Going::Kept(sides, url)) = &self.going {
            let mut pages = sides.before.clone();
            pages.push(url.clone());
            pages.extend(sides.after.iter().cloned());
            return (pages, sides.before.len() + 1);
        }
        let pages = self.standing(view);
        let from = pages.len() - self.after(view).len();
        (pages, from)
    }

    fn rows(&self, view: &ViewHistory, way: SwipeWay) -> Vec<Row> {
        let own = match &self.going {
            Some(Going::Kept(..)) => Vec::new(),
            going => {
                let from = match going {
                    Some(Going::View(id)) => view
                        .entries
                        .iter()
                        .position(|entry| entry.id == *id)
                        .unwrap_or(view.at),
                    _ => view.at,
                };
                let mut own: Vec<Row> = self
                    .live(view)
                    .filter(|(at, _)| match way {
                        SwipeWay::Back => *at < from,
                        SwipeWay::Forward => *at > from,
                    })
                    .filter_map(|(_, entry)| {
                        Some(Row {
                            page: TrailPage {
                                url: entry.url.clone()?,
                                title: entry.title.clone(),
                                place: TrailPlace::View(entry.id),
                            },
                            kept: 0,
                        })
                    })
                    .collect();
                if way == SwipeWay::Back {
                    own.reverse();
                }
                own
            }
        };
        let kept = match (&self.going, way) {
            (Some(Going::Kept(sides, _)), SwipeWay::Back) => &sides.before,
            (Some(Going::Kept(sides, _)), SwipeWay::Forward) => &sides.after[..],
            (_, SwipeWay::Back) => &self.sides.before,
            (_, SwipeWay::Forward) => self.after(view),
        };
        let mut kept: Vec<Row> = kept
            .iter()
            .enumerate()
            .map(|(kept, url)| Row {
                page: TrailPage {
                    url: url.clone(),
                    title: String::new(),
                    place: TrailPlace::Kept,
                },
                kept,
            })
            .collect();
        if way == SwipeWay::Back {
            kept.reverse();
        }
        own.into_iter().chain(kept).collect()
    }
}

struct Row {
    page: TrailPage,
    kept: usize,
}
