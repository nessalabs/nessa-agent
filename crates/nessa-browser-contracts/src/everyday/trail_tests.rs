use std::collections::{BTreeSet, VecDeque};

use super::trail::{SwipeWay, Trail, TrailPlace, ViewEntry, ViewHistory};
use super::History;
use crate::page::PageUrl;

const NAMES: [&str; 3] = ["a", "b", "c"];

fn page(name: &str) -> PageUrl {
    PageUrl::parse(&format!("https://{name}.test/")).expect("page")
}

#[derive(Clone, Debug, Default)]
struct Tab {
    trail: Trail,
    view: ViewHistory,
    minted: u64,
    pages: Vec<PageUrl>,
    at: usize,
    trip: Option<Trip>,
    failed: Option<Trip>,
    reloaded: bool,
    path: Vec<Act>,
}

#[derive(Clone, Debug)]
struct Trip {
    place: TrailPlace,
    url: PageUrl,
    to: usize,
    pages: Vec<PageUrl>,
    earlier: Option<Box<Trip>>,
}

impl Trip {
    fn asked(&self, url: &PageUrl) -> bool {
        self.url == *url || self.earlier.as_ref().is_some_and(|trip| trip.asked(url))
    }
}

fn one_of_each(pages: &[PageUrl], at: usize) -> (Vec<PageUrl>, usize) {
    let mut kept: Vec<PageUrl> = Vec::new();
    let mut to = 0;
    for (each, page) in pages.iter().enumerate() {
        if kept.last() != Some(page) {
            kept.push(page.clone());
        }
        if each == at {
            to = kept.len() - 1;
        }
    }
    (kept, to)
}

#[derive(Clone, Copy, Debug)]
enum Act {
    Look,
    Link(usize),
    Replace(usize),
    Step(SwipeWay, usize),
    Arrive,
    Pass,
    Skip,
    Loaded,
    Redirect(usize),
    Fail,
    Clear,
    Restart,
}

impl Tab {
    fn opened(names: &[&str], at: usize) -> Self {
        let pages: Vec<PageUrl> = names.iter().map(|name| page(name)).collect();
        let mut tab = Self {
            pages,
            at,
            ..Self::default()
        };
        tab.reopen();
        tab
    }

    fn reopen(&mut self) {
        let kept = History::restore(self.pages.clone(), Some(self.at), 0).stack();
        let shown = self.pages[self.at].clone();
        self.trail = Trail::open(&kept, Some(&shown));
        self.view = ViewHistory::default();
        self.reloaded = false;
        self.push(shown.clone(), shown);
    }

    fn push(&mut self, asked: PageUrl, url: PageUrl) {
        self.minted += 1;
        let keep = (self.view.at + 1).min(self.view.entries.len());
        self.view.entries.truncate(keep);
        self.view.entries.push(ViewEntry {
            id: self.minted,
            url: Some(url),
            asked: Some(asked),
            title: String::new(),
        });
        self.view.at = self.view.entries.len() - 1;
    }

    fn heading(&self) -> (&[PageUrl], usize) {
        match &self.trip {
            Some(trip) => (&trip.pages, trip.to),
            None => (&self.pages, self.at),
        }
    }

    fn views_own_step(&self) -> bool {
        let forward = self.trail.is_views_step(&self.view, SwipeWay::Forward);
        self.trail.is_views_step(&self.view, SwipeWay::Back) || forward
    }

    fn act(&self, act: Act) -> Option<Self> {
        let mut next = self.clone();
        match act {
            Act::Look => {
                next.trail.settle(&next.view);
                next.failed = None;
            }
            Act::Link(name) => {
                let trips = [&self.trip, &self.failed];
                let again = trips
                    .into_iter()
                    .flatten()
                    .any(|trip| trip.asked(&page(NAMES[name])));
                let same = self.pages[self.at] == page(NAMES[name]);
                if self.pages.len() > 4 || again || same {
                    return None;
                }
                next.trip = None;
                next.view.loading = true;
                next.push(page(NAMES[name]), page(NAMES[name]));
                next.pages.truncate(self.at + 1);
                next.pages.push(page(NAMES[name]));
                next.at += 1;
            }
            Act::Replace(name) => {
                if self.trip.is_some() {
                    return None;
                }
                next.view.entries[self.view.at].url = Some(page(NAMES[name]));
                next.pages[self.at] = page(NAMES[name]);
            }
            Act::Step(way, steps) => {
                let (pages, from) = self.heading();
                next.trail.settle(&next.view);
                next.failed = None;
                let to = match way {
                    SwipeWay::Back => from.checked_sub(steps),
                    SwipeWay::Forward => Some(from + steps).filter(|to| *to < pages.len()),
                };
                let went = next.trail.step(&next.view, way, steps);
                assert_eq!(went.is_some(), to.is_some(), "{self:?} {act:?}");
                let (page, to) = went.zip(to)?;
                assert_eq!(page.url, pages[to], "{self:?} {act:?}");
                let here = page.place == TrailPlace::View(self.view.entries[self.view.at].id);
                let on_kept = matches!(&self.trip, Some(trip) if trip.place == TrailPlace::Kept);
                let kept = page.place == TrailPlace::Kept || here && (on_kept || to != self.at);
                let (pages, to) = if kept {
                    one_of_each(pages, to)
                } else {
                    (pages.to_vec(), to)
                };
                if here {
                    next.reloaded |= kept;
                    next.pages = pages;
                    next.at = to;
                    next.trip = None;
                    next.view.loading = false;
                    return Some(next);
                }
                next.view.loading = true;
                next.trip = Some(Trip {
                    place: page.place,
                    url: page.url,
                    to,
                    pages,
                    earlier: self
                        .trip
                        .clone()
                        .filter(|trip| trip.place == TrailPlace::Kept)
                        .map(Box::new),
                });
            }
            Act::Arrive | Act::Redirect(_) => {
                let trip = next.trip.take()?;
                next.view.loading = true;
                next.at = trip.to;
                next.pages = trip.pages;
                assert!(
                    trip.place != TrailPlace::Kept || trip.url != self.pages[self.at],
                    "{self:?}"
                );
                let url = match act {
                    Act::Redirect(name) => page(NAMES[name]),
                    _ => trip.url.clone(),
                };
                match trip.place {
                    TrailPlace::View(id) => {
                        let at = self.view.entries.iter().position(|entry| entry.id == id);
                        next.view.at = at.expect("the entry is there");
                        next.view.entries[next.view.at].url = Some(url.clone());
                    }
                    TrailPlace::Kept => {
                        next.reloaded = true;
                        next.push(trip.url, url.clone());
                    }
                }
                next.pages[trip.to] = url;
            }
            Act::Pass => {
                let trip = next.trip.as_mut()?.earlier.take()?;
                let repeats = next.trip.as_ref().is_some_and(|trip| {
                    trip.url
                        == self
                            .trip
                            .as_ref()
                            .expect("a trip")
                            .earlier
                            .as_ref()
                            .expect("an earlier one")
                            .url
                });
                if repeats || trip.url == self.pages[self.at] {
                    return None;
                }
                next.push(trip.url.clone(), trip.url);
                (next.pages, next.at) = (trip.pages, trip.to);
                next.reloaded = true;
            }
            Act::Skip => {
                let trip = next.trip.take()?;
                let TrailPlace::View(id) = trip.place else {
                    return None;
                };
                let to = self.view.entries.iter().position(|entry| entry.id == id)?;
                if self.reloaded || to == 0 || to > self.view.at {
                    return None;
                }
                next.view.at = to - 1;
                next.at = trip.to - 1;
            }
            Act::Loaded => {
                if self.trip.is_some() || !self.view.loading {
                    return None;
                }
                next.view.loading = false;
            }
            Act::Fail => {
                next.failed = Some(next.trip.take()?);
                next.view.loading = false;
            }
            Act::Clear => {
                if self.trip.is_some() {
                    return None;
                }
                next.trail.settle(&next.view);
                next.failed = None;
                next.trail.clear(&next.view);
                next.reloaded = true;
                next.pages = vec![self.pages[self.at].clone()];
                next.at = 0;
            }
            Act::Restart => {
                if self.trip.is_some() {
                    return None;
                }
                next.trail.settle(&next.view);
                next.failed = None;
                let kept = next.trail.whole(&next.view).expect("a page is shown");
                assert_eq!(kept, one_of_each(&self.pages, self.at), "{self:?}");
                (next.pages, next.at) = kept;
                next.reopen();
            }
        }
        Some(next)
    }

    fn check(&self) {
        let mut trail = self.trail.clone();
        trail.settle(&self.view);
        let (pages, from) = self.heading();
        let urls = |way| -> Vec<PageUrl> {
            trail
                .pages(&self.view, way)
                .into_iter()
                .map(|page| page.url)
                .collect()
        };
        let mut back = pages[..from].to_vec();
        back.reverse();
        assert_eq!(urls(SwipeWay::Back), back, "{self:?}");
        assert_eq!(urls(SwipeWay::Forward), pages[from + 1..], "{self:?}");
        assert_eq!(
            trail.whole(&self.view),
            Some(one_of_each(&self.pages, self.at)),
            "{self:?}"
        );
    }

    fn key(&self) -> String {
        let first = self.view.entries.first().map_or(0, |entry| entry.id);
        let mut plain = self.clone();
        plain.minted -= first;
        plain.path.clear();
        format!("{plain:?}")
    }
}

#[test]
fn spec_pageswipe_007_every_order_of_steps_links_and_failures_keeps_the_tabs_pages() {
    use SwipeWay::{Back, Forward};
    let acts = [
        Act::Look,
        Act::Link(0),
        Act::Link(1),
        Act::Replace(2),
        Act::Step(Back, 1),
        Act::Step(Back, 2),
        Act::Step(Forward, 1),
        Act::Step(Forward, 2),
        Act::Arrive,
        Act::Pass,
        Act::Skip,
        Act::Loaded,
        Act::Redirect(1),
        Act::Fail,
        Act::Clear,
        Act::Restart,
    ];
    let starts = [
        Tab::opened(&["a"], 0),
        Tab::opened(&["a", "b", "c"], 2),
        Tab::opened(&["a", "b", "a", "c"], 1),
    ];
    let mut seen: BTreeSet<String> = starts.iter().map(Tab::key).collect();
    let mut queue: VecDeque<(usize, Tab)> = starts.into_iter().map(|tab| (0, tab)).collect();
    while let Some((depth, tab)) = queue.pop_front() {
        tab.check();
        if depth == 6 {
            continue;
        }
        for act in acts {
            if let Some(mut next) = tab.act(act) {
                next.path.push(act);
                if seen.insert(next.key()) {
                    queue.push_back((depth + 1, next));
                }
            }
        }
    }
    assert!(seen.len() > 10_000, "only {} orders", seen.len());
}

#[test]
fn spec_pageswipe_007_a_view_outside_a_tab_has_its_own_history() {
    let mut tab = Tab::opened(&["a"], 0);
    tab.trail = Trail::default();
    let tab = tab.act(Act::Link(1)).expect("a link");
    tab.check();
}

#[test]
fn spec_pageswipe_007_a_page_a_script_went_back_to_is_followed() {
    let tab = Tab::opened(&["a", "b", "c"], 2);
    let mut tab = tab
        .act(Act::Step(SwipeWay::Back, 1))
        .and_then(|tab| tab.act(Act::Arrive))
        .expect("back on b");
    tab.trail.settle(&tab.view);
    tab.view.at = 0;
    tab.trail.settle(&tab.view);
    let back = tab.trail.pages(&tab.view, SwipeWay::Back);
    assert_eq!(
        back.into_iter().map(|page| page.url).collect::<Vec<_>>(),
        [page("b"), page("a")]
    );
}

#[test]
fn spec_pageswipe_007_a_blocked_page_is_not_kept() {
    let mut tab = Tab::opened(&["a", "b"], 1);
    tab.push(page("c"), page("c"));
    tab.view.entries[1].url = None;
    let whole = tab.trail.whole(&tab.view).expect("whole");
    assert_eq!(whole, (vec![page("a"), page("b")], 1));
}

fn urls(tab: &Tab, way: SwipeWay) -> Vec<PageUrl> {
    tab.trail
        .pages(&tab.view, way)
        .into_iter()
        .map(|page| page.url)
        .collect()
}

#[test]
fn spec_pageswipe_007_a_page_that_came_just_before_the_next_step_keeps_its_place() {
    let mut tab = Tab::opened(&["a", "b", "c"], 2);
    tab.trail.settle(&tab.view);
    tab.view.loading = true;
    assert!(tab.trail.step(&tab.view, SwipeWay::Back, 1).is_some());
    assert!(tab.trail.step(&tab.view, SwipeWay::Back, 1).is_some());
    tab.push(page("b"), page("b"));
    tab.trail.settle(&tab.view);
    tab.push(page("a"), page("a"));
    tab.view.loading = false;
    tab.trail.settle(&tab.view);
    assert_eq!(urls(&tab, SwipeWay::Back), []);
    assert_eq!(urls(&tab, SwipeWay::Forward), [page("b"), page("c")]);
}

#[test]
fn spec_pageswipe_007_a_kept_page_that_is_now_blocked_keeps_its_place() {
    let mut tab = Tab::opened(&["a", "b", "c"], 2);
    tab.trail.settle(&tab.view);
    assert!(tab.trail.step(&tab.view, SwipeWay::Back, 1).is_some());
    tab.push(page("b"), page("b"));
    let blocked = tab.view.entries.last_mut().expect("blocked");
    (blocked.url, blocked.asked) = (None, None);
    tab.trail.settle(&tab.view);
    assert_eq!(urls(&tab, SwipeWay::Back), [page("a")]);
    assert_eq!(urls(&tab, SwipeWay::Forward), [page("c")]);
}

#[test]
fn spec_pageswipe_007_only_a_view_with_no_kept_step_takes_its_own_step() {
    let tab = Tab::opened(&["a", "b"], 1);
    let tab = tab.act(Act::Look).and_then(|tab| tab.act(Act::Link(2)));
    let tab = tab.expect("c after b");
    assert!(tab.trail.is_views_step(&tab.view, SwipeWay::Back));
    let going = tab.act(Act::Step(SwipeWay::Back, 1)).expect("back to b");
    assert!(!going.trail.is_views_step(&going.view, SwipeWay::Back));
    let kept = tab.act(Act::Step(SwipeWay::Back, 2)).expect("back to a");
    let kept = kept.act(Act::Arrive).and_then(|tab| tab.act(Act::Look));
    assert!(!kept.expect("on a").views_own_step());
}

#[test]
fn spec_pageswipe_007_only_a_new_page_is_a_visit() {
    let mut tab = Tab::opened(&["a", "b"], 1);
    let mut visited = |act: Option<Act>| {
        if let Some(act) = act {
            tab = tab.act(act).expect("allowed");
        }
        tab.trail.settle(&tab.view);
        tab.trail.visited(&tab.view)
    };
    assert!(!visited(None), "a restart is no visit");
    assert!(visited(Some(Act::Link(2))));
    assert!(!visited(None), "the same page again is no visit");
    visited(Some(Act::Step(SwipeWay::Back, 1)));
    assert!(!visited(Some(Act::Arrive)), "going back is no visit");
    visited(Some(Act::Step(SwipeWay::Back, 1)));
    assert!(!visited(Some(Act::Arrive)), "nor to a kept page");
    assert!(visited(Some(Act::Replace(2))), "a new address is one");
    let mut new = Tab::opened(&["a"], 0);
    new.trail = Trail::open(&History::default().stack(), Some(&page("a")));
    new.trail.settle(&new.view);
    assert!(new.trail.visited(&new.view), "a new tab's page is one");
}

#[test]
fn spec_pageswipe_007_a_blocked_page_beside_the_one_shown_is_stepped_over() {
    let mut tab = Tab::opened(&["a"], 0);
    tab.push(page("b"), page("b"));
    let blocked = tab.view.entries.last_mut().expect("blocked");
    (blocked.url, blocked.asked) = (None, None);
    tab.push(page("c"), page("c"));
    tab.trail.settle(&tab.view);
    assert!(!tab.views_own_step());
    assert_eq!(urls(&tab, SwipeWay::Back), [page("a")]);
}
