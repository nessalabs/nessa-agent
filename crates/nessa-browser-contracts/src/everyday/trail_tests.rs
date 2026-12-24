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
    failed: Option<PageUrl>,
}

#[derive(Clone, Debug)]
struct Trip {
    place: TrailPlace,
    url: PageUrl,
    to: usize,
}

#[derive(Clone, Copy, Debug)]
enum Act {
    Look,
    Link(usize),
    Replace(usize),
    Step(SwipeWay, usize),
    Arrive,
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

    fn act(&self, act: Act) -> Option<Self> {
        let mut next = self.clone();
        match act {
            Act::Look => {
                next.trail.settle(&next.view);
                next.failed = None;
            }
            Act::Link(name) => {
                let again = self.failed.as_ref() == Some(&page(NAMES[name]));
                if self.trip.is_some() || self.pages.len() > 4 || again {
                    return None;
                }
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
                let from = self.trip.as_ref().map_or(self.at, |trip| trip.to);
                next.trail.settle(&next.view);
                next.failed = None;
                let to = match way {
                    SwipeWay::Back => from.checked_sub(steps),
                    SwipeWay::Forward => Some(from + steps).filter(|to| *to < self.pages.len()),
                };
                let went = next.trail.step(&next.view, way, steps);
                assert_eq!(went.is_some(), to.is_some(), "{self:?} {act:?}");
                let (page, to) = went.zip(to)?;
                assert_eq!(page.url, self.pages[to], "{self:?} {act:?}");
                if page.place == TrailPlace::View(self.view.entries[self.view.at].id) {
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
                });
            }
            Act::Arrive | Act::Redirect(_) => {
                let trip = next.trip.take()?;
                next.view.loading = false;
                next.at = trip.to;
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
                    TrailPlace::Kept => next.push(trip.url, url.clone()),
                }
                next.pages[trip.to] = url;
            }
            Act::Fail => {
                next.failed = Some(next.trip.take()?.url);
                next.view.loading = false;
            }
            Act::Clear => {
                if self.trip.is_some() {
                    return None;
                }
                next.trail.settle(&next.view);
                next.failed = None;
                next.trail.clear(&next.view);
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
                assert_eq!(kept, (self.pages.clone(), self.at), "{self:?}");
                next.reopen();
            }
        }
        Some(next)
    }

    fn check(&self) {
        let mut trail = self.trail.clone();
        trail.settle(&self.view);
        let from = self.trip.as_ref().map_or(self.at, |trip| trip.to);
        let urls = |way| -> Vec<PageUrl> {
            trail
                .pages(&self.view, way)
                .into_iter()
                .map(|page| page.url)
                .collect()
        };
        let mut back = self.pages[..from].to_vec();
        back.reverse();
        assert_eq!(urls(SwipeWay::Back), back, "{self:?}");
        assert_eq!(urls(SwipeWay::Forward), self.pages[from + 1..], "{self:?}");
        assert_eq!(
            trail.whole(&self.view),
            Some((self.pages.clone(), self.at)),
            "{self:?}"
        );
    }

    fn key(&self) -> String {
        let first = self.view.entries.first().map_or(0, |entry| entry.id);
        let mut plain = self.clone();
        plain.minted -= first;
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
            if let Some(next) = tab.act(act) {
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
