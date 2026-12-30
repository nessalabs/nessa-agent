use std::ops::Range;

pub const MOST_READ: usize = 8 * 1024;
#[cfg(any(target_os = "macos", test))]
pub const MOST_NAME: usize = 200;
const FEW_LETTERS: usize = 8;

#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lines {
    One,
    Several,
    Terminal,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Look {
    pub text: String,
    pub selected: Range<usize>,
    pub lines: Lines,
}

#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cannot {
    NotAllowed,
    NoField,
    OtherField,
    Changed,
    ReadFirst,
    KeysHeld,
    Private,
    LineBreak,
    ControlCharacters,
    Empty,
    AlreadyThere,
    NotFound,
    FoundTwice,
    NotSelected,
    AppStuck,
    AppSilent,
    TooLong,
    ClipboardNotAllowed,
    ClipboardNotKept,
    Busy,
    Over,
    NothingThere,
    OtherName,
    OtherApp,
    Moved,
    NoMoreClicks,
    Stopped,
    NotAnswered,
    NotShown,
}

impl Cannot {
    pub fn code(self) -> &'static str {
        match self {
            Self::NotAllowed => "not_allowed",
            Self::NoField => "no_field",
            Self::OtherField => "other_field",
            Self::Changed => "changed",
            Self::ReadFirst => "read_first",
            Self::KeysHeld => "keys_held",
            Self::Private => "private",
            Self::LineBreak => "line_break",
            Self::ControlCharacters => "control_characters",
            Self::Empty => "empty",
            Self::AlreadyThere => "already_there",
            Self::NotFound => "not_found",
            Self::FoundTwice => "found_twice",
            Self::NotSelected => "not_selected",
            Self::AppStuck => "app_stuck",
            Self::AppSilent => "app_silent",
            Self::TooLong => "too_long",
            Self::ClipboardNotAllowed => "clipboard_not_allowed",
            Self::ClipboardNotKept => "clipboard_not_kept",
            Self::Busy => "busy",
            Self::Over => "over",
            Self::NothingThere => "nothing_there",
            Self::OtherName => "other_name",
            Self::OtherApp => "other_app",
            Self::Moved => "moved",
            Self::NoMoreClicks => "no_more_clicks",
            Self::Stopped => "stopped",
            Self::NotAnswered => "not_answered",
            Self::NotShown => "not_shown",
        }
    }
}

fn breaks_line(each: char) -> bool {
    matches!(
        each,
        '\n' | '\r' | '\u{b}' | '\u{c}' | '\u{85}' | '\u{2028}' | '\u{2029}'
    )
}

pub fn words(asked: &str, lines: Lines) -> Result<String, Cannot> {
    let asked = asked.replace("\r\n", "\n");
    let asked = asked.strip_suffix('\n').unwrap_or(&asked);
    if asked.is_empty() {
        return Err(Cannot::Empty);
    }
    let several = lines == Lines::Several;
    for each in asked.chars() {
        if breaks_line(each) {
            if !several || each != '\n' {
                return Err(Cannot::LineBreak);
            }
        } else if each.is_control() && !(several && each == '\t') {
            return Err(Cannot::ControlCharacters);
        }
    }
    Ok(asked.to_owned())
}

pub fn spot(look: &Look, words: &str, replace: Option<&str>) -> Result<Range<usize>, Cannot> {
    let Some(wanted) = replace else {
        return Ok(look.selected.clone());
    };
    if wanted == words {
        return Err(Cannot::AlreadyThere);
    }
    let first = look.text.find(wanted).ok_or(Cannot::NotFound)?;
    let step = wanted.chars().next().ok_or(Cannot::NotFound)?.len_utf8();
    if look.text[first + step..].contains(wanted) {
        return Err(Cannot::FoundTwice);
    }
    Ok(first..first + wanted.len())
}

fn between<'a>(before: &Look, spot: &Range<usize>, now: &'a str) -> Option<&'a str> {
    now.strip_prefix(&before.text[..spot.start])?
        .strip_suffix(&before.text[spot.end..])
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shown {
    Words,
    WordsAndMore,
    Reshaped,
    NotYet,
}

fn bare(text: &str) -> String {
    text.chars().filter(|each| each.is_alphanumeric()).collect()
}

fn times(text: &str, part: &str) -> usize {
    text.matches(part).count()
}

pub fn shown(before: &Look, spot: &Range<usize>, words: &str, now: &str) -> Shown {
    if now == before.text {
        return Shown::NotYet;
    }
    let rest = |text: &str| {
        let mut rest = text[..spot.start].to_owned();
        rest.push_str(&text[spot.end..]);
        rest
    };
    let exact = [&before.text[..spot.start], words, &before.text[spot.end..]].concat();
    if now == exact {
        return Shown::Words;
    }
    let (letters, left, is) = (bare(words), bare(&rest(&before.text)), bare(now));
    if letters.is_empty() {
        return if times(now, words) > times(&rest(&before.text), words) {
            Shown::WordsAndMore
        } else {
            Shown::NotYet
        };
    }
    if is == bare(&exact) && is != bare(&before.text) {
        return Shown::Words;
    }
    if times(&is, &letters) > times(&bare(&before.text), &letters) {
        return Shown::WordsAndMore;
    }
    if between(before, spot, now)
        .is_some_and(|put| put != &before.text[spot.clone()] && bare(put) == letters)
    {
        return Shown::Words;
    }
    let added = is.chars().count().saturating_sub(left.chars().count());
    if added >= FEW_LETTERS && added * 2 >= letters.chars().count() {
        return Shown::Reshaped;
    }
    Shown::NotYet
}

#[derive(Debug, PartialEq, Eq)]
pub struct Around<'a> {
    pub before: &'a str,
    pub selected: &'a str,
    pub after: &'a str,
    pub is_cut: bool,
}

fn head(text: &str, most: usize) -> &str {
    let mut end = most.min(text.len());
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    &text[..end]
}

fn tail(text: &str, most: usize) -> &str {
    let mut start = text.len().saturating_sub(most);
    while !text.is_char_boundary(start) {
        start += 1;
    }
    &text[start..]
}

pub fn around(look: &Look, most: usize) -> Around<'_> {
    let (before, after) = (
        &look.text[..look.selected.start],
        &look.text[look.selected.end..],
    );
    let selected = head(&look.text[look.selected.clone()], most);
    let room = most - selected.len();
    let after_room = room - before.len().min(room / 2);
    let after = head(after, after_room);
    let before = tail(before, room - after.len());
    Around {
        is_cut: before.len() + selected.len() + after.len() < look.text.len(),
        before,
        selected,
        after,
    }
}
