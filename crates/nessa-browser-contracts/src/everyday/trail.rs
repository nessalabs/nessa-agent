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
struct Trip {
    sides: Sides,
    url: PageUrl,
    revisits: bool,
}

#[derive(Clone, Debug, Eq, PartialEq)]
enum Going {
    View { through: BTreeSet<u64>, to: u64 },
    Kept(Vec<Trip>),
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
struct Visits {
    newest: u64,
    noted: Option<(u64, PageUrl)>,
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
        let revisits = entries.get(at) == page;
        let (before, after) = if revisits {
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
            going: page.map(|page| {
                Going::Kept(vec![Trip {
                    sides: sides.clone(),
                    url: page.clone(),
                    revisits,
                }])
            }),
            sides,
            visits: Visits::default(),
        }
    }

    /// Take in what the view did since the last look.
    pub fn settle(&mut self, view: &ViewHistory) {
        let Some(shown) = view.entries.get(view.at) else {
            return;
        };
        match self.going.take() {
            Some(Going::Kept(trips)) => self.land(trips, view),
            Some(Going::View { through, to })
                if view.loading && to != shown.id && through.contains(&shown.id) =>
            {
                self.going = Some(Going::View { through, to });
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
            let mut through = match self.going.take() {
                Some(Going::View { mut through, to }) => {
                    through.insert(to);
                    through
                }
                _ => BTreeSet::new(),
            };
            through.insert(view.entries.get(view.at)?.id);
            self.going = Some(Going::View { through, to: id });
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
                let mut trips = match self.going.take() {
                    Some(Going::Kept(trips)) => trips,
                    _ => Vec::new(),
                };
                trips.push(Trip {
                    sides,
                    url: page.url.clone(),
                    revisits: true,
                });
                self.going = Some(Going::Kept(trips));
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

    /// Whether one step is the view's own to take: the first page is the entry
    /// beside the one shown, every entry is a live one, and no page is on its
    /// way.
    pub fn is_views_step(&self, view: &ViewHistory, way: SwipeWay) -> bool {
        let beside = match way {
            SwipeWay::Back => view.at.checked_sub(1),
            SwipeWay::Forward => view.at.checked_add(1),
        };
        self.going.is_none()
            && self.sides.dead.is_empty()
            && beside
                .and_then(|at| view.entries.get(at))
                .is_some_and(|entry| entry.url.is_some())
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

    fn land(&mut self, mut trips: Vec<Trip>, view: &ViewHistory) {
        while !trips.is_empty() {
            let came = view.entries.iter().position(|entry| {
                trips
                    .iter()
                    .all(|trip| !trip.sides.dead.contains(&entry.id))
            });
            let Some(came) = came else {
                if view.loading {
                    self.going = Some(Going::Kept(trips));
                }
                return;
            };
            let entry = &view.entries[came];
            let landed = match &entry.asked {
                Some(asked) => trips.iter().rposition(|trip| trip.url == *asked),
                None => Some(trips.len() - 1),
            };
            let Some(landed) = landed else {
                return;
            };
            let mut later = trips.split_off(landed + 1);
            let Some(trip) = trips.pop() else {
                return;
            };
            if trip.revisits {
                self.visits.revisited = Some(entry.id);
            }
            self.sides = Sides {
                dead: view.entries[..came].iter().map(|entry| entry.id).collect(),
                ..trip.sides
            };
            for trip in &mut later {
                trip.sides.dead.insert(entry.id);
            }
            trips = later;
        }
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

    fn trip(&self) -> Option<&Trip> {
        match &self.going {
            Some(Going::Kept(trips)) => trips.last(),
            _ => None,
        }
    }

    fn line(&self, view: &ViewHistory) -> (Vec<PageUrl>, usize) {
        if let Some(Trip { sides, url, .. }) = self.trip() {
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
            Some(Going::Kept(_)) => Vec::new(),
            going => {
                let from = match going {
                    Some(Going::View { to, .. }) => view
                        .entries
                        .iter()
                        .position(|entry| entry.id == *to)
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
        let kept = match (self.trip(), way) {
            (Some(trip), SwipeWay::Back) => &trip.sides.before,
            (Some(trip), SwipeWay::Forward) => &trip.sides.after[..],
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
