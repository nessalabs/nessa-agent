use std::sync::{Arc, Mutex};

use super::application::{
    Answer, Ask, By, Clicks, Count, End, Ending, Found, Keys, OnShow, Press, Said, Shows, Thing,
    Things, Turns, COUNT_MS, LATEST_MS, MOST_MS, OWN_KEY_MS, QUIET_MS, SHOWN_MS,
};
use super::domain::{is_named, kind_of, plain, shortened, Kind, Role, Seen};
use crate::card::domain::{Point, Rect};
use crate::typing::domain::Cannot;

const TICK: u64 = 40;

fn seen(name: &str, role: Role) -> Seen {
    Seen {
        name: name.into(),
        role,
        is_guarded: false,
        is_on: true,
        window: "Inbox".into(),
        frame: Rect {
            x: 10.0,
            y: 10.0,
            width: 80.0,
            height: 24.0,
        },
    }
}

#[test]
fn spec_onscreen_027_what_changes_things_waits_for_a_yes_whatever_the_agent_says() {
    use Role::{Button, Link, Tab};
    let kinds = [Kind::Asked, Kind::Unsure, Kind::Changes];
    for (name, role, waits) in [
        ("Send", Button, true),
        ("SEND NOW", Button, true),
        ("Delete…", Button, true),
        ("Buy with 1-Click", Button, true),
        ("Sign out", Button, true),
        ("Sign in", Button, true),
        ("OK", Button, true),
        ("Resend", Button, true),
        ("Check out", Button, true),
        ("Checks", Button, false),
        ("Delete my account and all data", Link, true),
        ("Check out our new spring colors", Link, true),
        ("Orders", Tab, false),
        ("Save", Tab, false),
        ("Next", Button, false),
        ("Click here to unsubscribe", Link, true),
        ("How to buy a house in the city", Link, false),
        ("Pricing", Link, false),
    ] {
        for kind in kinds {
            let wanted = if waits { Kind::Changes } else { kind };
            assert_eq!(kind_of(kind, &seen(name, role)), wanted, "{name}");
        }
    }
    for role in [Button, Link, Tab] {
        let guarded = Seen {
            is_guarded: true,
            ..seen("Next", role)
        };
        assert_eq!(kind_of(Kind::Asked, &guarded), Kind::Changes);
    }
}

#[test]
fn spec_onscreen_027_a_name_must_be_the_one_on_the_thing() {
    for (on_it, said, is_it) in [
        ("Send", "send", true),
        ("Add to cart ", "Add to  Cart", true),
        ("Delete…", "Delete...", true),
        ("Delete all", "Delete", false),
        ("Send", "Do not send", false),
        ("", "", false),
        ("×", "×", false),
        ("", "Next", false),
    ] {
        assert_eq!(is_named(on_it, said), is_it, "{on_it} {said}");
    }
    let long = "a word and ".repeat(20);
    assert!(is_named(&plain(&long), &long));
    assert_eq!(
        plain("Se\u{200b}nd\u{202e}\n  now\u{7}\u{2066}"),
        "Send now"
    );
    let short = shortened(&plain(&long));
    assert_eq!(short.chars().count(), 80);
    assert!(short.ends_with('…'));
    assert!(is_named(&plain(&long), &short));
    assert!(!is_named(&plain(&long), "a word and"));
    assert_eq!(shortened("Send"), "Send");
}

#[test]
fn spec_onscreen_027_a_long_name_is_judged_by_all_of_its_words() {
    let start = "a word and ".repeat(8);
    let risky = format!("{start}delete account");
    let bench = Bench::new(&risky);
    let (answer, found) = bench.asks(&shortened(&risky), Kind::Asked);
    assert_eq!(ended(answer), End::Refused(Cannot::NotShown));
    let found = found.unwrap();
    assert_eq!((found.name, found.kind), (shortened(&risky), Kind::Changes));
    assert_eq!(bench.pressed(), 0);

    let bench = Bench::new(&format!("{start}one"));
    let other = seen(&format!("{start}two"), Role::Button);
    bench.fake.with(|world| world.seen_next = Some(other));
    let moved = ended(bench.ask(&start, Kind::Asked));
    assert_eq!(moved, End::Refused(Cannot::Moved));

    let bench = Bench::new(&format!("{start}one"));
    let clicked = ended(bench.ask(&start, Kind::Asked));
    assert_eq!(clicked, End::Clicked(By::Nessa));
}

type Act = fn(&Bench);
type Change = fn(&mut World);

struct World {
    now: u64,
    slow: u64,
    presses: u32,
    keys_held: bool,
    can_take_keys: bool,
    keys: Vec<&'static str>,
    process: Option<i32>,
    front: i32,
    kind: Kind,
    is_shut: bool,
    seen: Seen,
    seen_next: Option<Seen>,
    press: Press,
    pressed: u32,
    on_show: Option<OnShow>,
    shows_next: Option<Option<OnShow>>,
    presses_next: u32,
    counts: Vec<Count>,
}

struct Fake(Mutex<World>);

impl Fake {
    fn with<T>(&self, act: impl FnOnce(&mut World) -> T) -> T {
        act(&mut self.0.lock().unwrap())
    }
}

struct FakeThing(Arc<Fake>);

impl Thing for FakeThing {
    fn now(&self) -> Result<Seen, Cannot> {
        Ok(self.0.with(|world| {
            world.now += world.slow;
            world.presses += std::mem::take(&mut world.presses_next);
            if let Some(next) = world.shows_next.take() {
                world.on_show = next;
            }
            let seen = world.seen.clone();
            if let Some(next) = world.seen_next.take() {
                world.seen = next;
            }
            seen
        }))
    }
    fn press(&self) -> Press {
        self.0.with(|world| {
            world.pressed += 1;
            world.press
        })
    }
}

struct Mac(Arc<Fake>);

impl Things for Mac {
    fn at(&self, _: i32, _: Point) -> Result<Arc<dyn Thing>, Cannot> {
        Ok(Arc::new(FakeThing(self.0.clone())))
    }
    fn keys_held(&self) -> bool {
        self.0.with(|world| world.keys_held)
    }
    fn presses(&self) -> u32 {
        self.0.with(|world| world.presses)
    }
    fn take_answer_keys(&self) -> bool {
        self.0.with(|world| {
            world.keys.push("taken");
            world.can_take_keys
        })
    }
    fn give_back_answer_keys(&self) {
        self.0.with(|world| world.keys.push("given back"));
    }
    fn now_ms(&self) -> u64 {
        self.0.with(|world| world.now)
    }
}

impl Turns for Fake {
    fn process_of(&self, _: &str) -> Option<i32> {
        self.with(|world| world.process)
    }
    fn is_in_front(&self, process: i32) -> bool {
        self.with(|world| world.front == process)
    }
    fn click_kind(&self, _: &str, kind: Kind) -> Result<Kind, Cannot> {
        self.with(|world| {
            if world.is_shut {
                return Err(Cannot::NoMoreClicks);
            }
            world.kind = world.kind.max(kind);
            Ok(world.kind)
        })
    }
    fn no_more_clicks(&self, _: &str) {
        self.with(|world| world.is_shut = true);
    }
}

impl Shows for Fake {
    fn on_show(&self) -> Option<OnShow> {
        self.with(|world| world.on_show)
    }
    fn count(&self, _: u64, count: Count) {
        self.with(|world| world.counts.push(count));
    }
}

struct Bench {
    fake: Arc<Fake>,
    clicks: Clicks,
}

impl Bench {
    fn new(name: &str) -> Self {
        let fake = Arc::new(Fake(Mutex::new(World {
            now: 1_000,
            slow: 0,
            presses: 7,
            keys_held: false,
            can_take_keys: true,
            keys: Vec::new(),
            process: Some(1),
            front: 1,
            kind: Kind::Asked,
            is_shut: false,
            seen: seen(name, Role::Button),
            seen_next: None,
            press: Press::Taken,
            pressed: 0,
            on_show: None,
            shows_next: None,
            presses_next: 0,
            counts: Vec::new(),
        })));
        let things = Arc::new(Mac(fake.clone()));
        let clicks = Clicks::new(things, fake.clone(), fake.clone());
        Self { fake, clicks }
    }

    fn ask(&self, name: &str, kind: Kind) -> Answer {
        self.asks(name, kind).0
    }

    fn asks(&self, name: &str, kind: Kind) -> (Answer, Option<Found>) {
        let ask = Ask {
            turn: "turn".into(),
            spot: Some(Point::default()),
            name: name.into(),
            kind,
        };
        self.clicks.ask(&ask)
    }

    fn waits(&self, name: &str, kind: Kind) -> Ending {
        let Answer::Waits { click, ending } = self.ask(name, kind) else {
            panic!("the click waits");
        };
        self.fake.with(|world| {
            world.on_show = Some(OnShow {
                click,
                is_attended: false,
            });
        });
        ending
    }

    fn run(&self, ms: u64) {
        for _ in 0..ms.div_ceil(TICK) {
            self.fake.with(|world| world.now += TICK);
            if self.clicks.tick() {
                self.clicks.press();
            }
        }
    }

    fn armed(&self, name: &str, kind: Kind) -> Ending {
        let ending = self.waits(name, kind);
        self.run(QUIET_MS + 2 * TICK);
        self.fake
            .with(|world| assert_eq!(world.keys, ["taken"], "the keys are taken"));
        ending
    }

    fn pressed(&self) -> u32 {
        self.fake.with(|world| world.pressed)
    }
}

fn ended(answer: Answer) -> End {
    match answer {
        Answer::Ended(end) => end,
        Answer::Waits { .. } => panic!("the click waits"),
    }
}

#[test]
fn spec_onscreen_028_what_was_asked_for_is_clicked_at_once_and_only_once() {
    let bench = Bench::new("Next");
    assert_eq!(
        ended(bench.ask("Next", Kind::Asked)),
        End::Clicked(By::Nessa)
    );
    assert_eq!(bench.pressed(), 1);
    let again = ended(bench.ask("Next", Kind::Asked));
    assert_eq!(again, End::Refused(Cannot::NoMoreClicks));
    assert_eq!(bench.pressed(), 1);
    bench.run(TICK);
    assert_eq!(bench.fake.with(|world| world.keys.len()), 0);
}

#[test]
fn spec_onscreen_028_an_unsure_click_counts_down_and_then_clicks() {
    let bench = Bench::new("Next");
    let mut ending = bench.armed("Next", Kind::Unsure);
    bench.run(COUNT_MS - 6 * TICK);
    assert_eq!(bench.pressed(), 0);
    bench.run(8 * TICK);
    assert_eq!(ending.try_recv(), Ok(End::Clicked(By::Time)));
    assert_eq!(bench.pressed(), 1);
    bench.run(TICK);
    let (keys, counts) = bench
        .fake
        .with(|world| (world.keys.clone(), world.counts.clone()));
    assert_eq!(keys, ["taken", "given back"]);
    let seconds: Vec<_> = counts.iter().filter_map(|count| count.seconds).collect();
    assert_eq!(seconds, [6, 5, 4, 3, 2, 1]);
}

#[test]
fn spec_onscreen_028_a_click_that_changes_things_never_happens_by_itself() {
    let bench = Bench::new("Send");
    let mut ending = bench.armed("Send", Kind::Asked);
    bench.run(MOST_MS);
    assert_eq!(ending.try_recv(), Ok(End::Refused(Cannot::NotAnswered)));
    assert_eq!(bench.pressed(), 0);
    let shown = bench.fake.with(|world| world.counts.clone());
    assert!(shown.iter().all(|count| count.seconds.is_none()));

    let bench = Bench::new("Send");
    let mut ending = bench.armed("Send", Kind::Asked);
    bench.fake.with(|world| world.presses += 1);
    bench.clicks.says(None, Said::Yes);
    bench.run(TICK);
    assert_eq!(ending.try_recv(), Ok(End::Clicked(By::Person)));
    assert_eq!(bench.pressed(), 1);
}

#[test]
fn spec_onscreen_028_escape_another_key_or_closing_the_card_stops_it_for_this_ask() {
    let ways: [(&str, Act); 4] = [
        ("escape", |bench| bench.clicks.says(None, Said::No)),
        ("both keys", |bench| {
            bench.clicks.says(None, Said::No);
            bench.clicks.says(None, Said::Yes);
        }),
        ("another key", |bench| {
            bench.fake.with(|world| world.presses += 1);
        }),
        ("closed", |bench| {
            bench.fake.with(|world| world.on_show = None);
        }),
    ];
    for kind in [Kind::Unsure, Kind::Changes] {
        for (way, stop) in ways {
            let bench = Bench::new("Next");
            let mut ending = bench.armed("Next", kind);
            stop(&bench);
            bench.run(OWN_KEY_MS + 2 * TICK);
            assert_eq!(
                ending.try_recv(),
                Ok(End::Refused(Cannot::Stopped)),
                "{way}"
            );
            bench.run(COUNT_MS + MOST_MS);
            assert_eq!(bench.pressed(), 0, "{way}");
            let again = ended(bench.ask("Next", Kind::Asked));
            assert_eq!(again, End::Refused(Cannot::NoMoreClicks), "{way}");
            let keys = bench.fake.with(|world| world.keys.clone());
            assert_eq!(keys, ["taken", "given back"], "{way}");
        }
    }
}

#[test]
fn spec_onscreen_028_a_no_counts_from_the_first_moment() {
    for kind in [Kind::Unsure, Kind::Changes] {
        let bench = Bench::new("Next");
        let mut ending = bench.waits("Next", kind);
        bench.run(TICK);
        bench.clicks.says(None, Said::No);
        bench.run(2 * TICK);
        assert_eq!(ending.try_recv(), Ok(End::Refused(Cannot::Stopped)));
        bench.run(COUNT_MS + QUIET_MS);
        assert_eq!(bench.pressed(), 0);
    }
}

#[test]
fn spec_onscreen_028_a_no_right_before_the_click_still_counts() {
    let changes: [Change; 3] = [
        |_| {},
        |world| world.seen.frame.y += 30.0,
        |world| world.front = 2,
    ];
    for change in changes {
        let bench = Bench::new("Send");
        let mut ending = bench.armed("Send", Kind::Changes);
        bench.clicks.says(None, Said::Yes);
        assert!(bench.clicks.tick(), "it is agreed to");
        bench.clicks.says(None, Said::No);
        bench.clicks.tick();
        bench.fake.with(change);
        bench.clicks.press();
        assert_eq!(ending.try_recv(), Ok(End::Refused(Cannot::Stopped)));
        assert_eq!(bench.pressed(), 0);
        assert!(bench.fake.with(|world| world.is_shut));
    }
}

#[test]
fn spec_onscreen_028_the_quiet_second_begins_when_the_card_shows() {
    let bench = Bench::new("Send");
    let Answer::Waits { click, mut ending } = bench.ask("Send", Kind::Changes) else {
        panic!("the click waits");
    };
    bench.run(2 * QUIET_MS);
    let is_attended = false;
    bench
        .fake
        .with(|world| world.on_show = Some(OnShow { click, is_attended }));
    bench.run(QUIET_MS - 2 * TICK);
    assert_eq!(bench.fake.with(|world| world.keys.len()), 0);
    bench.clicks.says(None, Said::Yes);
    bench.run(4 * TICK);
    assert_eq!(bench.fake.with(|world| world.keys.clone()), ["taken"]);
    assert!(ending.try_recv().is_err());
    assert_eq!(bench.pressed(), 0);
}

#[test]
fn spec_onscreen_028_what_the_agent_called_a_refused_click_still_counts() {
    let refusals: [(&str, Change); 4] = [
        ("another name", |world| world.seen.name = "Go".into()),
        ("off", |world| world.seen.is_on = false),
        ("another app", |world| world.front = 2),
        ("no turn", |world| world.process = None),
    ];
    for (why, refuse) in refusals {
        let bench = Bench::new("Send it");
        bench.fake.with(refuse);
        let refused = ended(bench.ask("Next", Kind::Changes));
        assert!(matches!(refused, End::Refused(_)), "{why}");
        bench.fake.with(|world| {
            world.seen = seen("Go", Role::Button);
            (world.front, world.process) = (1, Some(1));
        });
        let _ending = bench.waits("Go", Kind::Asked);
        bench.run(COUNT_MS + QUIET_MS + SHOWN_MS);
        assert_eq!(bench.pressed(), 0, "{why}");
    }
}

#[test]
fn spec_onscreen_029_the_gateway_waits_longer_than_the_host() {
    let gateway = include_str!(
        "../../../crates/nessa-conversation/src/application/service/tools/screen_use.rs"
    );
    let (_, after) = gateway
        .split_once("SCREEN_CLICK_TIMEOUT: Duration = Duration::from_secs(")
        .expect("the gateway says how long it waits");
    let (seconds, _) = after.split_once(')').unwrap();
    let seconds: u64 = seconds.parse().unwrap();
    assert!(seconds * 1_000 >= LATEST_MS + SHOWN_MS);
}

#[test]
fn spec_onscreen_028_a_card_that_goes_stops_the_click_until_it_is_made() {
    let gone: Act = |bench| bench.fake.with(|world| world.on_show = None);
    let another: Act = |bench| {
        bench.fake.with(|world| {
            world.on_show = Some(OnShow {
                click: 99,
                is_attended: false,
            });
        });
    };
    for goes in [gone, another] {
        for during_the_last_look in [false, true] {
            let bench = Bench::new("Send");
            let mut ending = bench.armed("Send", Kind::Changes);
            bench.clicks.says(None, Said::Yes);
            assert!(bench.clicks.tick());
            if during_the_last_look {
                let on_show = bench.fake.with(|world| world.on_show);
                goes(&bench);
                bench.fake.with(|world| {
                    let next = std::mem::replace(&mut world.on_show, on_show);
                    world.shows_next = Some(next);
                });
            } else {
                goes(&bench);
            }
            bench.fake.with(|world| {
                world.keys_held = true;
                world.seen = seen("Buy", Role::Button);
            });
            bench.clicks.press();
            assert_eq!(ending.try_recv(), Ok(End::Refused(Cannot::Stopped)));
            assert_eq!(bench.pressed(), 0);
        }
    }
}

#[test]
fn spec_onscreen_028_a_press_during_the_last_look_stops_the_click() {
    for (is_attended, end) in [
        (false, End::Refused(Cannot::Stopped)),
        (true, End::Clicked(By::Person)),
    ] {
        let bench = Bench::new("Send");
        let mut ending = bench.armed("Send", Kind::Changes);
        bench.fake.with(|world| world.presses += 1);
        bench.clicks.says(None, Said::Yes);
        assert!(bench.clicks.tick());
        bench.fake.with(|world| {
            world.presses_next = 1;
            let shown = world.on_show.unwrap();
            world.on_show = Some(OnShow {
                is_attended,
                ..shown
            });
        });
        bench.clicks.press();
        assert_eq!(ending.try_recv(), Ok(end));
        assert_eq!(bench.pressed(), u32::from(is_attended));
    }

    let bench = Bench::new("Next");
    bench.fake.with(|world| world.presses_next = 1);
    let busy = ended(bench.ask("Next", Kind::Asked));
    assert_eq!(busy, End::Refused(Cannot::KeysHeld));
    assert_eq!(bench.pressed(), 0);

    let bench = Bench::new("Next");
    let mut ending = bench.armed("Next", Kind::Unsure);
    bench.fake.with(|world| world.now += COUNT_MS);
    assert!(bench.clicks.tick());
    bench.fake.with(|world| world.presses_next = 1);
    bench.clicks.press();
    assert_eq!(ending.try_recv(), Ok(End::Refused(Cannot::Stopped)));
}

#[test]
fn spec_onscreen_028_escape_stops_an_agreed_click_with_the_mouse_on_the_card() {
    let bench = Bench::new("Send");
    let mut ending = bench.armed("Send", Kind::Changes);
    bench.fake.with(|world| {
        let shown = world.on_show.unwrap();
        world.on_show = Some(OnShow {
            is_attended: true,
            ..shown
        });
    });
    bench.clicks.says(None, Said::Yes);
    assert!(bench.clicks.tick());
    assert_eq!(bench.fake.with(|world| world.keys.clone()), ["taken"]);
    bench.fake.with(|world| world.presses += 1);
    bench.clicks.says(None, Said::No);
    bench.clicks.press();
    assert_eq!(ending.try_recv(), Ok(End::Refused(Cannot::Stopped)));
    assert_eq!(bench.pressed(), 0);
    bench.run(TICK);
    let keys = bench.fake.with(|world| world.keys.clone());
    assert_eq!(keys, ["taken", "given back"]);
}

#[test]
fn spec_onscreen_029_nothing_is_clicked_once_the_gateway_may_have_given_up() {
    let bench = Bench::new("Next");
    bench.fake.with(|world| world.slow = LATEST_MS / 2 + 1);
    let late = ended(bench.ask("Next", Kind::Asked));
    assert_eq!(late, End::Refused(Cannot::AppSilent));
    assert_eq!(bench.pressed(), 0);

    let bench = Bench::new("Send");
    let mut ending = bench.armed("Send", Kind::Changes);
    bench.fake.with(|world| world.slow = LATEST_MS);
    bench.clicks.says(None, Said::Yes);
    bench.run(TICK);
    assert_eq!(ending.try_recv(), Ok(End::Refused(Cannot::AppSilent)));
    assert_eq!(bench.pressed(), 0);

    let bench = Bench::new("Next");
    bench.fake.with(|world| world.slow = SHOWN_MS + 1);
    let mut ending = bench.armed("Next", Kind::Unsure);
    bench.run(COUNT_MS);
    assert_eq!(ending.try_recv(), Ok(End::Clicked(By::Time)));
}

#[test]
fn spec_onscreen_028_the_keys_mean_nothing_before_the_card_has_been_seen() {
    let bench = Bench::new("Send");
    let mut ending = bench.waits("Send", Kind::Changes);
    for _ in 0..5 {
        bench.fake.with(|world| world.presses += 1);
        bench.clicks.says(None, Said::Yes);
        bench.run(QUIET_MS / 2);
    }
    assert!(ending.try_recv().is_err());
    assert_eq!(bench.fake.with(|world| world.keys.len()), 0);
    bench.run(QUIET_MS);
    assert_eq!(bench.fake.with(|world| world.keys.clone()), ["taken"]);
    assert_eq!(bench.pressed(), 0);
}

#[test]
fn spec_onscreen_028_the_countdown_stands_still_under_the_mouse_and_with_keys_held() {
    let bench = Bench::new("Next");
    let mut ending = bench.armed("Next", Kind::Unsure);
    let attended = |is_attended| {
        bench.fake.with(|world| {
            if let Some(on_show) = &mut world.on_show {
                on_show.is_attended = is_attended;
            }
        });
    };
    attended(true);
    bench.fake.with(|world| world.presses += 3);
    bench.run(COUNT_MS + SHOWN_MS);
    attended(false);
    bench.fake.with(|world| world.keys_held = true);
    bench.run(COUNT_MS + SHOWN_MS);
    assert!(ending.try_recv().is_err());
    bench.fake.with(|world| world.keys_held = false);
    bench.run(COUNT_MS + TICK);
    assert_eq!(ending.try_recv(), Ok(End::Clicked(By::Time)));
}

#[test]
fn spec_onscreen_028_without_the_keys_nothing_counts_down() {
    let bench = Bench::new("Next");
    bench.fake.with(|world| world.can_take_keys = false);
    let mut ending = bench.armed("Next", Kind::Unsure);
    bench.run(COUNT_MS + SHOWN_MS);
    assert!(ending.try_recv().is_err());
    let count = bench.fake.with(|world| world.counts.clone());
    let none = Count {
        seconds: None,
        keys: Keys::None,
    };
    assert_eq!(count, [none]);
    let click = bench.fake.with(|world| world.on_show.unwrap().click);
    bench.clicks.says(Some(click + 1), Said::Yes);
    bench.run(TICK);
    assert!(ending.try_recv().is_err());
    bench.clicks.says(Some(click), Said::Yes);
    bench.run(TICK);
    assert_eq!(ending.try_recv(), Ok(End::Clicked(By::Person)));
}

#[test]
fn spec_onscreen_028_nothing_is_clicked_that_is_not_what_was_shown() {
    let ways: [(Cannot, Change); 7] = [
        (Cannot::Moved, |world| world.seen.name = "Send".into()),
        (Cannot::Moved, |world| world.seen.window = "Drafts".into()),
        (Cannot::Moved, |world| world.seen.frame.y += 30.0),
        (Cannot::Moved, |world| world.seen.is_guarded = true),
        (Cannot::Moved, |world| world.seen.is_on = false),
        (Cannot::OtherApp, |world| world.front = 2),
        (Cannot::Over, |world| world.process = None),
    ];
    for (cannot, change) in ways {
        let bench = Bench::new("Next");
        let mut ending = bench.armed("Next", Kind::Unsure);
        bench.fake.with(change);
        bench.clicks.says(None, Said::Yes);
        bench.run(2 * TICK);
        assert_eq!(ending.try_recv(), Ok(End::Refused(cannot)));
        assert_eq!(bench.pressed(), 0);
        assert!(!bench.fake.with(|world| world.is_shut));
    }
}

#[test]
fn spec_onscreen_028_a_later_click_is_never_held_to_less_than_an_earlier_one() {
    let bench = Bench::new("Next");
    let mut ending = bench.armed("Next", Kind::Changes);
    bench.fake.with(|world| world.front = 2);
    bench.run(TICK);
    assert_eq!(ending.try_recv(), Ok(End::Refused(Cannot::OtherApp)));
    bench.fake.with(|world| world.front = 1);
    let Answer::Waits { .. } = bench.ask("Next", Kind::Asked) else {
        panic!("it waits for a yes again");
    };
    assert_eq!(bench.pressed(), 0);
    let busy = ended(bench.ask("Next", Kind::Asked));
    assert_eq!(busy, End::Refused(Cannot::Busy));
    bench.fake.with(|world| world.on_show = None);
    bench.run(SHOWN_MS + 2 * TICK);
    assert!(!bench.fake.with(|world| world.is_shut));
}

#[test]
fn spec_onscreen_028_how_it_ended_is_told_as_it_is() {
    for (press, end, is_shut) in [
        (Press::Taken, End::Clicked(By::Nessa), true),
        (Press::Unsure, End::Unsure(By::Nessa), true),
        (Press::Refused, End::Refused(Cannot::AppSilent), false),
    ] {
        let bench = Bench::new("Next");
        bench.fake.with(|world| world.press = press);
        assert_eq!(ended(bench.ask("Next", Kind::Asked)), end);
        assert_eq!(bench.fake.with(|world| world.is_shut), is_shut);
    }
    let bench = Bench::new("Previous");
    let other = ended(bench.ask("Next", Kind::Asked));
    assert_eq!(other, End::Refused(Cannot::OtherName));
    bench.fake.with(|world| world.keys_held = true);
    let held = ended(bench.ask("Previous", Kind::Asked));
    assert_eq!(held, End::Refused(Cannot::KeysHeld));
    assert_eq!(bench.pressed(), 0);
}
