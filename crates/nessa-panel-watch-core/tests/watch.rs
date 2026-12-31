use std::cell::{Cell, RefCell};
use std::collections::{HashSet, VecDeque};

use super::*;

fn drawn() -> Watch {
    let mut watch = Watch::default();
    assert_eq!(watch.begin().window, 1);
    watch.draw(1, 1, "a", 1, "one".into()).unwrap();
    watch
}

fn miss(watch: &mut Watch) -> bool {
    let ask = watch.ask().unwrap();
    watch.unanswered(ask)
}

fn hang(watch: &mut Watch) -> bool {
    !miss(watch) && !miss(watch) && miss(watch)
}

#[test]
fn spec_panelwatch_001_the_host_asks_only_while_a_page_is_on_screen() {
    let mut watch = Watch::default();
    watch.begin();
    assert_eq!(watch.ask(), None);
    watch.draw(1, 1, "a", 1, "one".into()).unwrap();
    assert!(watch.ask().is_some());
    watch.gone(1, 1, 1);
    assert_eq!(watch.ask(), None);
}

#[test]
fn spec_panelwatch_001_one_page_at_a_time_and_a_late_goodbye_changes_nothing() {
    let mut watch = drawn();
    watch.draw(1, 2, "b", 2, String::new()).unwrap();
    watch.gone(1, 1, 1);
    assert!(watch.ask().is_some());
    assert_eq!(
        watch.draw(1, 1, "a", 3, String::new()),
        Err(DrawRefusal::Replaced)
    );
}

#[test]
fn spec_panelwatch_002_the_new_window_gets_the_newest_copy_until_it_is_put_back() {
    let mut watch = drawn();
    watch.keep(1, 3, "three".into()).unwrap();
    watch.keep(1, 2, "two".into()).unwrap();
    assert!(hang(&mut watch));
    watch.keep(1, 4, "late".into()).unwrap();
    let given = watch.begin();
    assert_eq!(given.copy.as_deref(), Some("three"));
    assert_eq!(given.window, 2);
    watch.keep(1, 5, "older window".into()).unwrap();
    watch.put_back(1);
    let asked_again = watch.begin();
    assert_eq!(asked_again.copy.as_deref(), Some("three"));
    watch.put_back(3);
    assert_eq!(watch.begin().copy, None);
}

#[test]
fn spec_panelwatch_002_words_put_back_give_way_to_newer_ones() {
    let mut watch = drawn();
    assert!(hang(&mut watch));
    watch.begin();
    watch.draw(2, 1, "b", 1, "newer".into()).unwrap();
    watch.put_back(2);
    assert!(hang(&mut watch));
    assert_eq!(watch.begin().copy.as_deref(), Some("newer"));
}

#[test]
fn spec_panelwatch_002_words_from_before_a_page_left_do_not_come_back() {
    let mut watch = drawn();
    watch.gone(1, 1, 3);
    watch.keep(1, 3, "sent since".into()).unwrap();
    assert_eq!(watch.begin().copy, None);
    let mut watch = drawn();
    assert!(hang(&mut watch));
    watch.begin();
    watch.put_back(2);
    watch.keep(2, 2, "sent since".into()).unwrap();
    assert!(watch.draw(2, 1, "a", 1, String::new()).is_err());
    watch.gone(2, 1, 2);
    assert_eq!(watch.begin().copy, None);
}

#[test]
fn spec_panelwatch_003_a_stopped_page_waits_for_the_person_and_another_does_not() {
    let mut watch = drawn();
    assert!(hang(&mut watch));
    assert_eq!(watch.begin().stopped, ["a"]);
    assert_eq!(
        watch.draw(2, 1, "a", 1, String::new()),
        Err(DrawRefusal::Stopped)
    );
    watch.draw(2, 1, "b", 1, String::new()).unwrap();
    watch.gone(2, 1, 1);
    watch.try_again(1, "a");
    assert_eq!(
        watch.draw(2, 2, "a", 2, String::new()),
        Err(DrawRefusal::Stopped)
    );
    watch.try_again(2, "a");
    watch.draw(2, 2, "a", 2, String::new()).unwrap();
}

#[test]
fn spec_panelwatch_005_an_answer_starts_the_count_again() {
    let mut watch = drawn();
    let first = watch.ask().unwrap();
    assert!(!watch.unanswered(first));
    assert!(!miss(&mut watch));
    watch.answer(first);
    assert!(hang(&mut watch));
    assert!(watch.is_replacing());
}

#[test]
fn nothing_too_large_is_kept_or_drawn() {
    let mut watch = drawn();
    assert_eq!(
        watch.keep(1, 2, "x".repeat(MOST_COPY_BYTES + 1)),
        Err(DrawRefusal::TooLarge)
    );
    assert!(hang(&mut watch));
    assert_eq!(watch.begin().copy.as_deref(), Some("one"));
    for name in [String::new(), "n".repeat(MOST_PAGE_NAME_BYTES + 1)] {
        assert_eq!(
            watch.draw(2, 1, &name, 1, String::new()),
            Err(DrawRefusal::Invalid)
        );
    }
}

fn held(watch: &Watch) -> Option<u64> {
    watch.copy.as_ref().map(|copy| copy.text.parse().unwrap())
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
struct World {
    watch: String,
    page: Option<u64>,
    mounts: u64,
    is_open: bool,
    window: u64,
    typed: u64,
    sent: u64,
    owed: Option<u64>,
    said: Vec<(u8, u64, u64, u64, u64)>,
}

#[test]
fn spec_panelwatch_001_002_003_hold_in_every_order_of_events() {
    let mut watch = Watch::default();
    watch.begin();
    let start = World {
        watch: String::new(),
        page: None,
        mounts: 0,
        is_open: true,
        window: 1,
        typed: 0,
        sent: 0,
        owed: None,
        said: Vec::new(),
    };
    let mut waiting = VecDeque::from([(watch, start)]);
    let mut seen = HashSet::new();
    while let Some((watch, mut world)) = waiting.pop_front() {
        let mut shape = watch.clone();
        shape.answered = shape.asked - shape.answered;
        shape.asked = 0;
        world.watch = format!("{shape:?}");
        if !seen.insert(world.clone()) {
            continue;
        }
        if let Some(mount) = world.page {
            assert_eq!(
                watch.page.as_ref().map(|page| page.mount),
                Some(mount),
                "{world:?}"
            );
            assert!(watch.copy.is_some(), "{world:?}");
        }
        if let Some(owed) = world.owed {
            assert_eq!(held(&watch), Some(owed), "{world:?}");
        } else if world.is_open && world.page.is_none() && world.said.is_empty() {
            assert_eq!(held(&watch), None, "{world:?}");
        }
        if watch.replacing {
            assert!(watch.page.is_none() && watch.stopped.contains("page"));
        }
        let mut next = |watch: Watch, world: World| waiting.push_back((watch, world));
        if world.is_open {
            if world.typed < 1 + u64::from(world.window == 1) {
                let mut to = world.clone();
                to.typed += 1;
                if to.page.is_some() {
                    to.sent += 1;
                    to.said.push((1, to.window, 0, to.sent, to.typed));
                }
                next(watch.clone(), to);
            }
            if world.owed.is_none() && world.page.is_none() && world.mounts < 3 - world.window {
                let (mut watch, mut to) = (watch.clone(), world.clone());
                to.mounts += 1;
                to.sent += 1;
                let copy = format!("{}", to.typed);
                if watch
                    .draw(to.window, to.mounts, "page", to.sent, copy)
                    .is_ok()
                {
                    to.page = Some(to.mounts);
                    next(watch, to);
                }
            }
            if let Some(mount) = world.page {
                let mut to = world.clone();
                to.page = None;
                to.said.push((2, to.window, mount, to.sent, 0));
                next(watch.clone(), to);
                let (mut watch, mut to) = (watch.clone(), world.clone());
                let ask = watch.ask().unwrap();
                if watch.unanswered(ask) {
                    to.is_open = false;
                    to.page = None;
                }
                next(watch, to);
            }
            if let Some(owed) = world.owed {
                let mut to = world.clone();
                to.typed = to.typed.max(owed);
                to.owed = None;
                to.said.push((3, to.window, 0, 0, 0));
                next(watch.clone(), to);
            }
        }
        if world.window < 3 {
            let (mut watch, mut to) = (watch.clone(), world.clone());
            let before = held(&watch);
            let given = watch.begin();
            to.owed = given.copy.map(|copy| copy.parse().unwrap());
            assert_eq!(before, to.owed);
            to.window = given.window;
            to.is_open = true;
            to.page = None;
            (to.mounts, to.typed, to.sent) = (0, 0, 0);
            watch.try_again(to.window, "page");
            next(watch, to);
        }
        for at in 0..world.said.len() {
            let (mut watch, mut to) = (watch.clone(), world.clone());
            let (kind, window, mount, number, typed) = to.said.remove(at);
            match kind {
                1 => watch.keep(window, number, format!("{typed}")).unwrap(),
                2 => watch.gone(window, mount, number),
                _ => watch.put_back(window),
            }
            next(watch, to);
        }
    }
    assert!(seen.len() > 500, "{}", seen.len());
}

#[derive(Default)]
struct Steps(RefCell<Vec<&'static str>>);

impl Stage for Steps {
    fn open(&self) {
        self.0.borrow_mut().push("open");
    }
    fn put(&self, _: Place) {
        self.0.borrow_mut().push("put");
    }
    fn show(&self) {
        self.0.borrow_mut().push("show");
    }
    fn show_quietly(&self) {
        self.0.borrow_mut().push("show quietly");
    }
}

#[test]
fn spec_panelwatch_004_the_new_window_stands_as_the_person_last_asked() {
    let quiet = Standing {
        shown: true,
        focused: false,
        summoned: false,
        place: Some(Place {
            x: 1,
            y: 2,
            width: 3,
            height: 4,
        }),
    };
    let typing = Standing {
        focused: true,
        ..quiet
    };
    let hidden = Standing {
        shown: false,
        ..quiet
    };
    let cases = [
        (quiet, vec!["put", "show quietly"]),
        (typing, vec!["put", "show"]),
        (hidden, vec!["put"]),
        (typing.toggled(), vec!["put"]),
        (hidden.toggled(), vec!["open"]),
        (hidden.summoned(), vec!["open"]),
        (quiet.summoned().toggled(), vec!["put"]),
    ];
    for (standing, wanted) in cases {
        let steps = Steps::default();
        standing.take(&steps);
        assert_eq!(steps.0.into_inner(), wanted, "{standing:?}");
    }
}

struct Desk {
    watch: RefCell<Watch>,
    now: Cell<u64>,
    said: RefCell<Vec<(u64, Ask)>>,
    host_busy: u64,
    sleeps: u64,
    answers_at: fn(u64) -> u64,
}

impl Panel for Desk {
    fn tell(&self, ask: Ask) {
        let heard = self.now.get() + self.host_busy;
        self.now.set(heard);
        let answered = (self.answers_at)(heard) + self.sleeps;
        self.said.borrow_mut().push((answered, ask));
    }

    fn wait(&self) {
        self.now.set(self.now.get() + 2_000 + self.sleeps);
    }

    fn is_stuck(&self, ask: Ask) -> Option<bool> {
        let mut watch = self.watch.borrow_mut();
        for (at, said) in self.said.borrow().iter() {
            if *at <= self.now.get() {
                watch.answer(*said);
            }
        }
        Some(watch.unanswered(ask))
    }
}

fn asks_until_stuck(host_busy: u64, sleeps: u64, answers_at: fn(u64) -> u64) -> Option<usize> {
    let desk = Desk {
        watch: RefCell::new(drawn()),
        now: Cell::new(0),
        said: RefCell::default(),
        host_busy,
        sleeps,
        answers_at,
    };
    (1..=60).find(|_| {
        let ask = desk.watch.borrow_mut().ask().unwrap();
        ask_once(&desk, ask).unwrap()
    })
}

#[test]
fn spec_panelwatch_005_sleep_a_busy_host_and_a_slow_page_replace_nothing() {
    let at_once = |heard| heard + 5;
    assert_eq!(asks_until_stuck(0, 0, at_once), None);
    assert_eq!(asks_until_stuck(30_000, 0, at_once), None);
    assert_eq!(asks_until_stuck(0, 3_600_000, at_once), None);
    assert_eq!(asks_until_stuck(0, 0, |heard| heard + 1_900), None);
    assert_eq!(asks_until_stuck(0, 0, |heard| heard.max(3_000)), None);
}

#[test]
fn spec_panelwatch_005_a_page_that_hardly_ever_lets_go_is_stuck_too() {
    assert_eq!(asks_until_stuck(0, 0, |_| u64::MAX), Some(3));
    let breathes = |heard: u64| (heard / 5_000 + 1) * 5_000;
    let asks = asks_until_stuck(0, 0, breathes).unwrap();
    assert!((8..=20).contains(&asks), "{asks}");
}

#[test]
fn spec_panelwatch_003_a_page_on_screen_when_the_panel_loads_again_waits_too() {
    for tells_first in [true, false] {
        let mut watch = drawn();
        if tells_first {
            watch.reloading();
            assert_eq!(watch.ask(), None);
        }
        let given = watch.begin();
        assert_eq!(given.stopped, ["a"]);
        assert_eq!(given.copy.as_deref(), Some("one"));
    }
}
