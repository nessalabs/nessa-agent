use std::collections::VecDeque;
use std::ops::Range;
use std::sync::{Arc, Mutex, MutexGuard};

use super::application::{
    Copied, Field, Fields, Front, Mac, Now, Reading, Request, Typed, LATE_MS, SHOW_MS,
};
use super::domain::{around, shown, words, Cannot, Lines, Look, Shown};
use crate::card::domain::Sight;
use crate::clicking::application::Turns;
use crate::clicking::domain::Kind;
use crate::screen_limits::{MAX_CLICK_NAME_CHARS, MAX_FIELD_NAME_CHARS, MAX_READ_CHARS};

const TICK_MS: u64 = 40;
const APP: i32 = 7;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Event {
    Writes,
    WritesUnseen,
    Selects,
    MovesAway,
    HoldsKeys,
    Copies,
    CopiesFromCard,
    TurnEnds,
    AppHangs,
    AppHangsForLong,
    IgnoresSelecting,
}

const EVENTS: [Event; 11] = [
    Event::CopiesFromCard,
    Event::Writes,
    Event::WritesUnseen,
    Event::Selects,
    Event::MovesAway,
    Event::HoldsKeys,
    Event::Copies,
    Event::TurnEnds,
    Event::AppHangs,
    Event::AppHangsForLong,
    Event::IgnoresSelecting,
];

#[derive(Clone, Copy)]
enum Input {
    Letter,
    Paste,
}

struct World {
    text: String,
    selected: Range<usize>,
    lines: Lines,
    has_keyboard: bool,
    keys_held: bool,
    secret: bool,
    clipboard: String,
    copies: u64,
    unkept: Option<Cannot>,
    asks_for_ms: u64,
    queue: VecDeque<Input>,
    hangs_until: u64,
    hangs_on_paste: bool,
    ignores_selecting: bool,
    runs: bool,
    front: Option<i32>,
    allowed: bool,
    reshapes: Option<&'static str>,
    presses: u32,
    ms: u64,
    calls: usize,
    script: Vec<(usize, Event)>,
    ended: bool,
    copies_card: bool,
    refuses_copies: bool,
    pastes: u32,
    taken: Vec<String>,
    wrong: Vec<&'static str>,
    newest_copy: String,
    stuck_since: Option<u32>,
    clicked_while_found: bool,
    sits_on_paste: bool,
}

impl World {
    fn new(text: &str, selected: Range<usize>) -> Self {
        Self {
            text: text.into(),
            selected,
            lines: Lines::Several,
            has_keyboard: true,
            keys_held: false,
            secret: false,
            clipboard: "mine".into(),
            copies: 1,
            unkept: None,
            asks_for_ms: 0,
            queue: VecDeque::new(),
            hangs_until: 0,
            hangs_on_paste: false,
            ignores_selecting: false,
            runs: true,
            front: Some(APP),
            allowed: true,
            reshapes: None,
            clicked_while_found: false,
            sits_on_paste: false,
            presses: 0,
            ms: 0,
            calls: 0,
            script: Vec::new(),
            ended: false,
            copies_card: false,
            refuses_copies: false,
            pastes: 0,
            taken: Vec::new(),
            wrong: Vec::new(),
            newest_copy: "mine".into(),
            stuck_since: None,
        }
    }

    fn put(&mut self, words: &str) {
        self.text.replace_range(self.selected.clone(), words);
        let end = self.selected.start + words.len();
        self.selected = end..end;
    }

    fn happens(&mut self, event: Event) {
        match event {
            Event::Writes => {
                self.presses += 1;
                self.queue.push_back(Input::Letter);
                while !self.queue.is_empty() && self.ms >= self.hangs_until {
                    self.run_app();
                }
            }
            Event::WritesUnseen => {
                self.presses += 1;
                self.queue.push_back(Input::Letter);
            }
            Event::Selects => self.selected = 0..1,
            Event::MovesAway => self.has_keyboard = false,
            Event::HoldsKeys => self.keys_held = true,
            Event::Copies => {
                self.clipboard = "new".into();
                self.newest_copy = "new".into();
                self.copies_card = false;
                self.copies += 1;
            }
            Event::TurnEnds => self.ended = true,
            Event::CopiesFromCard => {
                self.newest_copy = "card".into();
                self.copies_card = true;
            }
            Event::AppHangs => self.hangs_until = self.ms + 1_000,
            Event::AppHangsForLong => self.hangs_until = self.ms + SHOW_MS + 3_000,
            Event::IgnoresSelecting => self.ignores_selecting = true,
        }
    }

    fn run_app(&mut self) {
        let is_paste = matches!(self.queue.front(), Some(Input::Paste));
        if self.ms < self.hangs_until || (self.sits_on_paste && is_paste) {
            return;
        }
        if let Some(input) = self.queue.pop_front() {
            match input {
                Input::Letter => self.put("x"),
                Input::Paste => {
                    let taken = self.clipboard.clone();
                    let lands = self.reshapes.unwrap_or(&taken).to_owned();
                    self.taken.push(taken);
                    self.put(&lands);
                }
            }
        }
    }

    fn call(&mut self) {
        let at = self.calls;
        self.calls += 1;
        let now: Vec<_> = self
            .script
            .iter()
            .filter(|each| each.0 == at)
            .copied()
            .collect();
        for (_, event) in now {
            self.happens(event);
        }
    }

    fn look(&self) -> Look {
        Look {
            text: self.text.clone(),
            selected: self.selected.clone(),
            lines: self.lines,
        }
    }
}

struct Pretend {
    world: Mutex<World>,
    fields: Mutex<Option<std::sync::Weak<Fields>>>,
    wanted: Mutex<Option<Look>>,
}

impl Pretend {
    fn world(&self) -> MutexGuard<'_, World> {
        self.world.lock().unwrap()
    }

    fn called(&self) -> MutexGuard<'_, World> {
        let mut world = self.world();
        world.call();
        let (ended, copies) = (world.ended, world.copies_card);
        (world.ended, world.copies_card) = (false, false);
        if ended || copies {
            drop(world);
            let fields = self
                .fields
                .lock()
                .unwrap()
                .clone()
                .and_then(|each| each.upgrade());
            if let Some(fields) = fields {
                if ended {
                    fields.over("turn");
                }
                if copies {
                    fields.person_copies("card");
                }
            }
            world = self.world();
        }
        world
    }
}

struct TheField(std::sync::Weak<Pretend>);

impl Field for TheField {
    fn now(&self) -> Result<Now, Cannot> {
        let mac = self.0.upgrade().unwrap();
        let world = mac.called();
        if world.ms < world.hangs_until {
            return Err(Cannot::AppSilent);
        }
        Ok(Now {
            look: world.look(),
            has_keyboard: world.has_keyboard,
            keys_held: world.keys_held,
            reads_secret: world.secret,
            copies: world.copies,
        })
    }

    fn select(&self, look: &Look, spot: Range<usize>) {
        let mac = self.0.upgrade().unwrap();
        if spot != look.selected && mac.world().look() != *look {
            let wrong = "the person had selected something else";
            mac.world().wrong.push(wrong);
        }
        let mut world = mac.called();
        if !world.ignores_selecting && spot.end <= world.text.len() {
            world.selected = spot;
        }
    }
}

struct Handle(Arc<Pretend>);

impl Mac for Handle {
    fn front(&self) -> Option<Front> {
        let mut world = self.0.called();
        if std::mem::take(&mut world.clicked_while_found) {
            world.presses += 1;
        }
        let field: Result<Arc<dyn Field>, _> = if !world.allowed {
            Err(Cannot::NotAllowed)
        } else if world.has_keyboard {
            Ok(Arc::new(TheField(Arc::downgrade(&self.0))))
        } else {
            Err(Cannot::NoField)
        };
        Some(Front {
            app: "Mail".into(),
            process: APP,
            field,
        })
    }
    fn seen_app(&self) -> Option<String> {
        self.0.world().front.map(|process| format!("App {process}"))
    }
    fn sight(&self) -> Sight {
        Sight {
            menus_of: self.0.world().front,
            shows_panel: true,
            ..Sight::default()
        }
    }
    fn front_process(&self) -> Option<i32> {
        self.0.called().front
    }
    fn runs(&self, _: i32) -> bool {
        self.0.called().runs
    }
    fn presses(&self) -> u32 {
        self.0.called().presses
    }
    fn copies(&self) -> u64 {
        self.0.world().copies
    }
    fn copied(&self) -> Result<Copied, Cannot> {
        let mut world = self.0.called();
        world.ms += world.asks_for_ms;
        let copied = vec![vec![("text".into(), world.clipboard.clone().into_bytes())]];
        world.unkept.map_or(Ok(copied), Err)
    }
    fn copy(&self, words: &str) -> u64 {
        let mut world = self.0.world();
        world.clipboard = words.into();
        world.copies += 1;
        world.copies
    }
    fn put_back(&self, copied: Copied) {
        let mut world = self.0.world();
        world.clipboard = String::from_utf8(copied[0][0].1.clone()).unwrap();
        world.copies += 1;
    }
    fn copy_for_person(&self, words: &str) -> bool {
        let mut world = self.0.world();
        if world.refuses_copies {
            return false;
        }
        world.clipboard = words.to_owned();
        world.copies += 1;
        true
    }
    fn paste(&self) -> bool {
        let mut world = self.0.world();
        let wanted = self.0.wanted.lock().unwrap().clone().unwrap();
        if !world.has_keyboard {
            world.wrong.push("another field had the keyboard");
        }
        if world.keys_held {
            world.wrong.push("keys were held");
        }
        if world.secret {
            world.wrong.push("something secret was being typed");
        }
        if world.text != wanted.text || world.selected != wanted.selected {
            world.wrong.push("not the place the agent saw");
        }
        if world.stuck_since.is_some() {
            world.wrong.push("an earlier paste may still land");
        }
        world.pastes += 1;
        world.presses += 1;
        world.queue.push_back(Input::Paste);
        if world.sits_on_paste {
            world.put("x");
        }
        if world.hangs_on_paste {
            world.hangs_until = world.ms + SHOW_MS + 3_000;
        }
        true
    }
    fn tick(&self) {
        let mut world = self.0.called();
        world.ms += TICK_MS;
        world.run_app();
    }
    fn now_ms(&self) -> u64 {
        self.0.world().ms
    }
}

struct Desk {
    mac: Arc<Pretend>,
    fields: Arc<Fields>,
}

fn desk(world: World) -> Desk {
    let mac = Arc::new(Pretend {
        world: Mutex::new(world),
        fields: Mutex::default(),
        wanted: Mutex::default(),
    });
    let fields = Arc::new(Fields::new(Arc::new(Handle(mac.clone()))));
    *mac.fields.lock().unwrap() = Some(Arc::downgrade(&fields));
    fields.find(1, fields.presses(), &|| true);
    fields.begin(1, "turn");
    Desk { mac, fields }
}

impl Desk {
    fn read(&self) -> Reading {
        self.fields.read("turn").unwrap()
    }

    fn types(&self, reading: &Reading, text: &str, replace: Option<&str>) -> Typed {
        let selected = match replace {
            Some(wanted) => {
                let at = reading.look.text.find(wanted).unwrap_or(0);
                at..at + wanted.len()
            }
            None => reading.look.selected.clone(),
        };
        *self.mac.wanted.lock().unwrap() = Some(Look {
            selected,
            ..reading.look.clone()
        });
        self.fields.type_in(
            "turn",
            &Request {
                text: text.into(),
                reading: reading.number,
                replace: replace.map(Into::into),
            },
        )
    }
}

const WORDS: &str = "at five then";

fn plays_out(script: &[(usize, Event)], replace: Option<&str>) -> usize {
    let at = desk(World::new("see you soon", 8..8));
    let reading = at.read();
    {
        let mut world = at.mac.world();
        world.calls = 0;
        world.script = script.to_vec();
    }
    let said = at.types(&reading, WORDS, replace);
    let mut world = at.mac.world();
    let calls = world.calls;
    let clipboard = world.clipboard.clone();
    assert_eq!(
        clipboard, world.newest_copy,
        "{script:?}: the clipboard is the person's"
    );
    let pasted_in_time = world.taken.clone();
    world.script.clear();
    let is_waiting = world.pastes == 1 && world.taken.is_empty();
    assert_eq!(world.wrong, Vec::<&str>::new(), "{script:?}");
    assert!(world.pastes <= 1, "{script:?}: typed once");
    assert!(
        pasted_in_time
            .iter()
            .all(|taken| [WORDS, "new", "card"].contains(&taken.as_str())),
        "{script:?}: the app took {pasted_in_time:?}"
    );
    match &said {
        Typed::Done(now) => {
            assert_eq!(pasted_in_time, [WORDS], "{script:?}");
            assert!(now.look.text.contains(WORDS), "{script:?}");
        }
        Typed::Refused(_) => {
            assert_eq!(world.pastes, 0, "{script:?}: refused typed nothing");
            let letters: String = world.text.chars().filter(|each| *each != 'x').collect();
            let selected = script.iter().any(|each| each.1 == Event::Selects);
            assert!(
                letters == "see you soon" || selected,
                "{script:?}: {}",
                world.text
            );
        }
        Typed::Unsure => {}
    }
    if is_waiting {
        assert_eq!(said, Typed::Unsure, "{script:?}");
        world.stuck_since = Some(world.presses);
        world.hangs_until = 0;
    }
    drop(world);
    if !matches!(said, Typed::Done(_)) || is_waiting {
        if said == Typed::Unsure {
            let again = at.types(&reading, WORDS, replace);
            let refused = [Cannot::ReadFirst, Cannot::Over].map(Typed::Refused);
            assert!(refused.contains(&again), "{script:?}: {again:?}");
        }
        at.fields.find(2, at.fields.presses(), &|| true);
        at.fields.begin(2, "turn");
        if let Ok(fresh) = at.fields.read("turn") {
            at.types(&fresh, "once more", None);
            assert_eq!(
                at.mac.world().wrong,
                Vec::<&str>::new(),
                "{script:?}, asked again"
            );
        }
    }
    calls
}

#[test]
fn spec_onscreen_005_every_order_of_two_events_keeps_the_rules_of_typing() {
    for replace in [None, Some("you")] {
        let quiet = plays_out(&[], replace);
        let last = quiet + 4;
        for first in 0..last {
            for one in EVENTS {
                plays_out(&[(first, one)], replace);
                for second in first..last {
                    for two in EVENTS {
                        plays_out(&[(first, one), (second, two)], replace);
                    }
                }
            }
        }
    }
}

#[test]
fn spec_onscreen_014_typing_is_one_paste_and_the_clipboard_comes_back() {
    let at = desk(World::new("see you soon", 8..8));
    let reading = at.read();
    let Typed::Done(now) = at.types(&reading, "at five", Some("soon")) else {
        panic!("it types");
    };
    assert_eq!(now.look.text, "see you at five");
    let world = at.mac.world();
    assert_eq!((world.pastes, world.clipboard.as_str()), (1, "mine"));
}

#[test]
fn spec_onscreen_010_words_copied_from_a_card_say_whether_the_clipboard_took_them() {
    let desk = desk(World::new("Hello", 5..5));
    assert!(desk.fields.person_copies("card"));
    assert_eq!(desk.mac.world().clipboard, "card");
    desk.mac.world().refuses_copies = true;
    assert!(!desk.fields.person_copies("again"));
}

#[test]
fn spec_onscreen_003_text_the_app_reshapes_is_unsure_and_never_marks_the_app() {
    let at = desk(World::new("", 0..0));
    at.mac.world().reshapes = Some("Our plan for the launch");
    let reading = at.read();
    let link = "[Our plan for the launch](https://example.com/plan)";
    assert_eq!(at.types(&reading, link, None), Typed::Unsure);
    at.mac.world().reshapes = None;
    let reading = at.read();
    assert!(matches!(
        at.types(&reading, " and more", None),
        Typed::Done(_)
    ));
}

fn stuck() -> Desk {
    let at = desk(World::new("see you ", 8..8));
    let reading = at.read();
    at.mac.world().hangs_on_paste = true;
    assert_eq!(at.types(&reading, WORDS, None), Typed::Unsure);
    let mut world = at.mac.world();
    world.hangs_on_paste = false;
    world.hangs_until = 0;
    assert_eq!((world.queue.len(), world.clipboard.as_str()), (1, "mine"));
    drop(world);
    let fresh = at.read();
    let again = at.types(&fresh, WORDS, None);
    assert_eq!(again, Typed::Refused(Cannot::AppStuck));
    at
}

#[test]
fn spec_onscreen_002_an_app_that_never_showed_the_words_gets_more_once_it_moves_on() {
    let at = stuck();
    at.mac.world().happens(Event::Writes);
    let fresh = at.read();
    assert!(matches!(at.types(&fresh, WORDS, None), Typed::Done(_)));
}

#[test]
fn spec_onscreen_002_an_app_that_was_quit_is_no_longer_stuck() {
    let at = stuck();
    at.mac.world().runs = false;
    at.mac.world().queue.clear();
    let fresh = at.read();
    assert!(matches!(at.types(&fresh, WORDS, None), Typed::Done(_)));
}

#[test]
fn spec_onscreen_006_private_fields_and_unsafe_text_are_refused() {
    let at = desk(World::new("", 0..0));
    let reading = at.read();
    at.mac.world().secret = true;
    assert_eq!(at.fields.read("turn"), Err(Cannot::Private));
    assert_eq!(
        at.types(&reading, "hi", None),
        Typed::Refused(Cannot::Private)
    );

    assert_eq!(
        words("one\ntwo\n", Lines::Several).as_deref(),
        Ok("one\ntwo")
    );
    assert_eq!(words("ls\r\n", Lines::Terminal).as_deref(), Ok("ls"));
    for lines in [Lines::One, Lines::Terminal] {
        assert_eq!(words("rm\nls", lines), Err(Cannot::LineBreak));
        assert_eq!(words("rm\tls", lines), Err(Cannot::ControlCharacters));
    }
    for odd in ["a\rb", "a\u{2028}b"] {
        assert_eq!(words(odd, Lines::Several), Err(Cannot::LineBreak));
    }
    assert_eq!(
        words("a\u{1b}[31m", Lines::Several),
        Err(Cannot::ControlCharacters)
    );
    assert_eq!(words("\n", Lines::Several), Err(Cannot::Empty));
}

#[test]
fn spec_onscreen_004_a_clipboard_nessa_may_not_read_or_keep_is_left_alone() {
    let at = desk(World::new("", 0..0));
    let reading = at.read();
    for cannot in [Cannot::ClipboardNotAllowed, Cannot::ClipboardNotKept] {
        at.mac.world().unkept = Some(cannot);
        assert_eq!(at.types(&reading, "hi", None), Typed::Refused(cannot));
    }
    at.mac.world().unkept = None;
    at.mac.world().asks_for_ms = LATE_MS + 1;
    let late = at.types(&reading, "hi", None);
    assert_eq!(late, Typed::Refused(Cannot::ClipboardNotAllowed));
    assert_eq!(at.mac.world().copies, 1);
}

#[test]
fn spec_onscreen_002_text_to_replace_must_be_there_once() {
    let at = desk(World::new("aXa", 0..0));
    let reading = at.read();
    let refused = |text, replace| at.types(&reading, text, replace);
    assert_eq!(refused("b", Some("a")), Typed::Refused(Cannot::FoundTwice));
    assert_eq!(refused("b", Some("q")), Typed::Refused(Cannot::NotFound));
    assert_eq!(
        refused("X", Some("X")),
        Typed::Refused(Cannot::AlreadyThere)
    );
    assert!(matches!(refused("é", Some("X")), Typed::Done(_)));
}

#[test]
fn a_field_found_while_the_keys_are_held_counts_only_if_nothing_else_happened() {
    let mut world = World::new("", 0..0);
    world.has_keyboard = false;
    let at = desk(world);
    let ticks = Mutex::new(0);
    let shows_late = || {
        let mut ticks = ticks.lock().unwrap();
        *ticks += 1;
        if *ticks == 3 {
            at.mac.world().has_keyboard = true;
        }
        true
    };
    at.fields.find(5, at.fields.presses(), &shows_late);
    assert_eq!(at.fields.of(5), Some("Mail".into()));
    at.fields.begin(5, "late");
    assert!(at.fields.read("late").is_ok());

    at.mac.world().has_keyboard = false;
    let clicks = || {
        let mut world = at.mac.world();
        world.presses += 1;
        world.has_keyboard = true;
        true
    };
    at.fields.find(6, at.fields.presses(), &clicks);
    at.fields.begin(6, "clicked");
    assert_eq!(at.fields.read("clicked"), Err(Cannot::NoField));

    at.mac.world().clicked_while_found = true;
    at.fields.find(8, at.fields.presses(), &|| true);
    at.fields.begin(8, "clicked at once");
    assert_eq!(at.fields.read("clicked at once"), Err(Cannot::NoField));

    let held_at = at.fields.presses();
    at.mac.world().presses += 1;
    at.fields.find(10, held_at, &|| true);
    at.fields.begin(10, "clicked before the look");
    assert_eq!(
        at.fields.read("clicked before the look"),
        Err(Cannot::NoField)
    );

    at.fields.find(9, at.fields.presses(), &|| true);
    at.fields.forget(9);
    assert_eq!(at.fields.of(9), None);
    at.fields.begin(9, "not sent");
    assert_eq!(at.fields.read("not sent"), Err(Cannot::Over));

    at.mac.world().allowed = false;
    at.fields.find(7, at.fields.presses(), &|| false);
    at.fields.begin(7, "no");
    assert_eq!(at.fields.read("no"), Err(Cannot::NotAllowed));
}

#[test]
fn the_words_are_found_by_their_letters() {
    let before = Look {
        text: "Hi Mia, ".into(),
        selected: 8..8,
        lines: Lines::Several,
    };
    let says = |words, now| shown(&before, &(8..8), words, now);
    assert_eq!(says("- one\n- two", "Hi Mia, • one\n• two\n"), Shown::Words);
    assert_eq!(says("one two", "Hi Mia, x"), Shown::NotYet);
    assert_eq!(says("one two", "Hi Mia, xone two"), Shown::WordsAndMore);
    assert_eq!(says("!!", "Hi Mia, !!"), Shown::Words);
    assert_eq!(says("!!", "Hi Mia, x"), Shown::NotYet);
    let its = Look {
        text: "its ok".into(),
        selected: 0..3,
        lines: Lines::Several,
    };
    assert_eq!(shown(&its, &(0..3), "it's", "it\u{2019}s ok"), Shown::Words);
    assert_eq!(shown(&its, &(0..3), "it's", "its okx"), Shown::NotYet);
}

#[test]
fn a_long_text_is_cut_around_the_caret_and_says_so() {
    let look = |text: &str, selected: Range<usize>| Look {
        text: text.into(),
        selected,
        lines: Lines::Several,
    };
    let sizes = |look: &Look| {
        let near = around(look, 9);
        let sizes = (near.before.len(), near.selected.len(), near.after.len());
        (sizes, near.is_cut)
    };
    let text = "é".repeat(20);
    assert_eq!(sizes(&look("one two", 4..7)), ((4, 3, 0), false));
    assert_eq!(sizes(&look(&text, 20..20)), ((4, 0, 4), true));
    assert_eq!(sizes(&look(&text, 40..40)), ((8, 0, 0), true));
    assert_eq!(sizes(&look(&text, 0..40)), ((0, 8, 0), true));
}

#[test]
fn spec_onscreen_009_the_host_and_the_gateway_know_the_same_refusals() {
    let all = [
        Cannot::NotAllowed,
        Cannot::NoField,
        Cannot::OtherField,
        Cannot::Changed,
        Cannot::ReadFirst,
        Cannot::KeysHeld,
        Cannot::Private,
        Cannot::LineBreak,
        Cannot::ControlCharacters,
        Cannot::Empty,
        Cannot::AlreadyThere,
        Cannot::NotFound,
        Cannot::FoundTwice,
        Cannot::NotSelected,
        Cannot::AppStuck,
        Cannot::AppSilent,
        Cannot::TooLong,
        Cannot::ClipboardNotAllowed,
        Cannot::ClipboardNotKept,
        Cannot::Busy,
        Cannot::Over,
        Cannot::NothingThere,
        Cannot::OtherName,
        Cannot::OtherApp,
        Cannot::Moved,
        Cannot::NoMoreClicks,
        Cannot::Stopped,
        Cannot::NotAnswered,
        Cannot::NotShown,
    ];
    let schema = include_str!("../../../protocol/product/areas/desk/schema.json");
    let schema: serde_json::Value = serde_json::from_str(schema).unwrap();
    let said_by_the_page = ["look_first", "not_pictured", "on_panel"];
    let codes = all.iter().map(|cannot| cannot.code());
    let codes: Vec<_> = codes.chain(said_by_the_page).collect();
    let defs = &schema["$defs"];
    assert_eq!(defs["ScreenRefusal"]["enum"], serde_json::json!(codes));
    let thing = &defs["ScreenClicked"]["properties"]["name"];
    assert_eq!(thing["maxLength"], MAX_CLICK_NAME_CHARS);
    let field = &defs["ScreenField"]["properties"];
    assert_eq!(field["app"]["maxLength"], MAX_FIELD_NAME_CHARS);
    for part in ["before", "selected", "after"] {
        assert_eq!(field[part]["maxLength"], MAX_READ_CHARS);
    }
    let sent = include_str!("../../../protocol/product/areas/sessions/schema.json");
    let sent: serde_json::Value = serde_json::from_str(sent).unwrap();
    let app = &sent["$defs"]["SessionScreen"]["properties"]["app"];
    assert_eq!(app["maxLength"], MAX_FIELD_NAME_CHARS);
}

#[test]
fn a_page_that_loads_again_ends_every_turn() {
    let at = desk(World::new("", 0..0));
    let reading = at.read();
    at.fields.all_over();
    assert_eq!(at.fields.read("turn"), Err(Cannot::Over));
    assert_eq!(at.types(&reading, "hi", None), Typed::Refused(Cannot::Over));
}

#[test]
fn spec_onscreen_002_a_letter_from_before_the_paste_and_a_press_elsewhere_do_not_free_an_app() {
    let at = desk(World::new("see you ", 8..8));
    let reading = at.read();
    at.mac.world().sits_on_paste = true;
    assert_eq!(at.types(&reading, WORDS, None), Typed::Unsure);
    at.mac.world().presses += 1;
    let fresh = at.read();
    assert_eq!(fresh.look.text, "see you x");
    let again = at.types(&fresh, WORDS, None);
    assert_eq!(again, Typed::Refused(Cannot::AppStuck));
}

#[test]
fn spec_onscreen_012_an_answer_gets_the_field_of_the_turn_that_asked() {
    let at = desk(World::new("see you ", 8..8));
    let reading = at.read();
    at.fields.carry("somebody else's", "answer");
    assert_eq!(at.fields.read("answer"), Err(Cannot::Over));
    at.fields.carry("turn", "answer");
    assert_eq!(at.fields.read("turn"), Err(Cannot::Over));
    let request = Request {
        text: "soon".into(),
        reading: reading.number,
        replace: None,
    };
    assert_eq!(
        at.fields.type_in("answer", &request),
        Typed::Refused(Cannot::ReadFirst)
    );
    assert!(at.fields.read("answer").is_ok());
    at.fields.carry("answer", "answer");
    at.fields.carry("answer", "turn");
    assert!(at.fields.read("turn").is_ok());
}

#[test]
fn spec_onscreen_028_a_click_counts_for_the_whole_ask() {
    let at = desk(World::new("", 0..0));
    let turns: &dyn Turns = at.fields.as_ref();
    assert_eq!(turns.click_kind("turn", Kind::Asked), Ok(Kind::Asked));
    assert_eq!(turns.click_kind("turn", Kind::Unsure), Ok(Kind::Unsure));
    assert_eq!(turns.click_kind("turn", Kind::Changes), Ok(Kind::Changes));
    assert_eq!(turns.click_kind("turn", Kind::Asked), Ok(Kind::Changes));
    at.fields.carry("turn", "answer");
    assert_eq!(turns.click_kind("turn", Kind::Asked), Err(Cannot::Over));
    assert_eq!(turns.click_kind("answer", Kind::Asked), Ok(Kind::Changes));
    turns.no_more_clicks("answer");
    at.fields.carry("answer", "turn");
    let refused = turns.click_kind("turn", Kind::Asked);
    assert_eq!(refused, Err(Cannot::NoMoreClicks));
}

#[test]
fn spec_onscreen_032_a_message_from_the_panel_opens_the_screen_without_a_field() {
    let at = desk(World::new("see you soon", 8..8));
    assert_eq!(at.fields.open("panel"), Some("App 7".into()));
    assert_eq!(at.fields.pictured("panel"), []);
    assert_eq!(at.fields.process_of("panel"), None);
    assert_eq!(at.fields.read("panel"), Err(Cannot::Over));
    let request = Request {
        text: WORDS.into(),
        reading: 1,
        replace: None,
    };
    let refused = at.fields.type_in("panel", &request);
    assert_eq!(refused, Typed::Refused(Cannot::Over));
    assert_eq!(at.mac.world().pastes, 0);
    at.mac.world().front = None;
    assert_eq!(at.fields.open("nothing in front"), None);
}

#[test]
fn spec_onscreen_033_a_picture_keeps_what_was_on_the_screen_until_the_next_one() {
    let at = desk(World::new("see you soon", 8..8));
    let of = |front| Sight {
        menus_of: Some(front),
        shows_panel: true,
        ..Sight::default()
    };
    let held = Sight {
        shows_panel: false,
        ..of(APP)
    };
    assert_eq!(at.fields.pictured("turn"), [held]);
    at.fields.open("panel");
    let before = at.fields.looks("panel").unwrap();
    assert_eq!(at.fields.pictured("panel"), []);
    at.mac.world().front = Some(9);
    let after = at.fields.looks("panel").unwrap();
    at.fields.saw("panel", before, after);
    assert_eq!(at.fields.pictured("panel"), [of(APP), of(9)]);
    at.fields.saw("panel", of(9), of(9));
    assert_eq!(at.fields.pictured("panel"), [of(9), of(9)]);
    at.fields.over("panel");
    assert_eq!(at.fields.looks("panel"), Err(Cannot::Over));
    at.fields.saw("panel", of(9), of(9));
    assert_eq!(at.fields.pictured("panel"), []);
}
