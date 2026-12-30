use crate::card::domain::Rect;
use crate::screen_limits::MAX_CLICK_NAME_CHARS;

const MOVED: f64 = 8.0;
const SHORT_LINK: usize = 4;

const CHANGES: [&str; 67] = [
    "accept",
    "agree",
    "allow",
    "apply",
    "approve",
    "archive",
    "authorize",
    "block",
    "book",
    "buy",
    "cancel",
    "check out",
    "checkout",
    "clear",
    "confirm",
    "connect",
    "continue",
    "create",
    "decline",
    "delete",
    "deploy",
    "disable",
    "discard",
    "donate",
    "empty",
    "enable",
    "erase",
    "follow",
    "forward",
    "install",
    "invite",
    "join",
    "leave",
    "log in",
    "log out",
    "merge",
    "move",
    "ok",
    "order",
    "overwrite",
    "pay",
    "post",
    "publish",
    "purchase",
    "reject",
    "remove",
    "rename",
    "reply",
    "repost",
    "resend",
    "reset",
    "save",
    "send",
    "share",
    "sign in",
    "sign out",
    "sign up",
    "submit",
    "subscribe",
    "transfer",
    "trash",
    "unfollow",
    "unsubscribe",
    "update",
    "upgrade",
    "upload",
    "yes",
];

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Kind {
    Asked,
    Unsure,
    Changes,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub enum Role {
    Button,
    Link,
    Tab,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Seen {
    pub name: String,
    pub role: Role,
    pub is_guarded: bool,
    pub is_on: bool,
    pub window: String,
    pub frame: Rect,
}

impl Seen {
    pub fn is_as(&self, before: &Self) -> bool {
        let near = |now: f64, then: f64| (now - then).abs() <= MOVED;
        self.is_on
            && self.name == before.name
            && self.role == before.role
            && self.is_guarded == before.is_guarded
            && self.window == before.window
            && near(self.frame.x, before.frame.x)
            && near(self.frame.y, before.frame.y)
    }
}

fn is_hidden(each: char) -> bool {
    each.is_control()
        || matches!(each, '\u{ad}' | '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}')
        || matches!(each, '\u{2060}'..='\u{2069}' | '\u{feff}')
}

pub fn plain(name: &str) -> String {
    let spaced: String = name
        .chars()
        .map(|each| if each.is_whitespace() { ' ' } else { each })
        .filter(|each| !is_hidden(*each))
        .collect();
    let words: Vec<&str> = spaced.split_whitespace().collect();
    words.join(" ")
}

pub fn fits(name: &str) -> bool {
    name.chars().count() <= MAX_CLICK_NAME_CHARS
}

pub fn shortened(name: &str) -> String {
    if fits(name) {
        return name.into();
    }
    let kept = name.chars().take(MAX_CLICK_NAME_CHARS - 1);
    kept.chain(['…']).collect()
}

fn words(name: &str) -> Vec<String> {
    name.to_lowercase()
        .split(|each: char| !each.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .map(Into::into)
        .collect()
}

pub fn is_named(seen: &str, said: &str) -> bool {
    let (whole, said) = (words(seen).join(" "), words(&plain(said)).join(" "));
    let is_most = said.chars().count() >= MAX_CLICK_NAME_CHARS / 2;
    !said.is_empty() && (whole == said || !fits(seen) && is_most && whole.starts_with(&said))
}

fn is_change(words_from_here: &[String]) -> bool {
    CHANGES
        .iter()
        .any(|change| words_from_here.starts_with(&words(change)))
}

pub fn kind_of(asked: Kind, seen: &Seen) -> Kind {
    let name = words(&seen.name);
    let says_change = match seen.role {
        Role::Tab => false,
        Role::Link if name.len() > SHORT_LINK => is_change(&name),
        Role::Link | Role::Button => (0..name.len()).any(|from| is_change(&name[from..])),
    };
    if seen.is_guarded || says_change {
        Kind::Changes
    } else {
        asked
    }
}
