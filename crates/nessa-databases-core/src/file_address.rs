use crate::env_entries::{
    entries, is_before_a_path, is_of_a_server, name_in, spelled_out, Known, Letter, Unset, Work,
    UNKNOWN, WORK_OF_A_LETTER,
};
use std::cell::Cell;
use std::iter::once;
use std::ops::Range;

pub const SQLITE_START: &[u8; 16] = b"SQLite format 3\0";
const SQLITE_ENDINGS: [&str; 4] = ["db", "sqlite", "sqlite3", "db3"];
pub const BESIDE_SQLITE: [&str; 3] = ["-wal", "-shm", "-journal"];
const MOST_BYTES_OF_A_PATH: usize = 3 * 4096;
const WORK_OF_A_LOOK: usize = 2048;
const MOST_IN_A_VALUE: usize = 64;
const ENDS_A_VALUE: [char; 5] = ['"', '\'', '`', '$', '\\'];

pub fn is_named_as_sqlite(path: &str) -> bool {
    path.rsplit_once('.')
        .is_some_and(|(_, ending)| SQLITE_ENDINGS.contains(&ending))
}

pub fn database_it_is_beside(path: &str) -> Option<&str> {
    let mut endings = BESIDE_SQLITE.iter();
    let database = endings.find_map(|ending| path.strip_suffix(ending))?;
    is_named_as_sqlite(database).then_some(database)
}

pub fn with_files_elsewhere(
    text: &str,
    known: &Known,
    elsewhere: impl Fn(&str) -> Option<String>,
) -> Option<String> {
    let mut known = known.clone();
    let mut work = Work::default();
    for entry in entries(text) {
        known.goes_by(&entry, &mut work)?;
    }
    let mut out = String::with_capacity(text.len());
    for entry in entries(text) {
        let mut value = entry.value.to_owned();
        let mut quote = entry.quote;
        let mut left = MOST_IN_A_VALUE;
        while let Some(Found { written, now }) = found(&value, &known, &elsewhere, &mut work)? {
            let needs_quotes = |letter: char| letter.is_whitespace() || letter == '#';
            if now.contains(ENDS_A_VALUE) {
                return None;
            }
            if entry.name.is_some() && quote.is_none() && now.contains(needs_quotes) {
                quote = Some('"');
            }
            value.replace_range(written, &now);
            left = left.checked_sub(1)?;
        }
        known.goes_by(&entry, &mut work)?;
        if open_braces(&value) != open_braces(entry.value) {
            return None;
        }
        let new = quote.filter(|_| entry.quote.is_none()).map(String::from);
        if new.is_some() && value.contains('"') {
            return None;
        }
        let new = new.unwrap_or_default();
        out.extend([entry.before, &new, &value, &new, entry.after]);
    }
    Some(out)
}

fn found(
    value: &str,
    known: &Known,
    elsewhere: &impl Fn(&str) -> Option<String>,
    work: &mut Work,
) -> Option<Option<Found>> {
    if is_of_a_server(value) {
        return Some(None);
    }
    for picked in known.readings(value, None, work)? {
        let is_named_there = |written: &Range<usize>| {
            let named = value[written.clone()].strip_prefix('$').and_then(name_in);
            named.is_some_and(|named| !known.is_fixed(named.name))
        };
        let letters = spelled_out(value, &picked, Unset::Unknown)?;
        work.takes(letters.len() * WORK_OF_A_LETTER)?;
        let looks = Cell::new(0);
        let elsewhere = |path: &str| {
            looks.set(looks.get() + WORK_OF_A_LOOK);
            elsewhere(path)
        };
        let found = found_in(&letters, &is_named_there, &elsewhere);
        work.takes(looks.get())?;
        if found.is_some() {
            return Some(found);
        }
    }
    Some(None)
}

struct Found {
    written: Range<usize>,
    now: String,
}

fn slash_at(letters: &[Letter]) -> usize {
    let is = |at: usize| letters.get(at).map(|letter| letter.is);
    match (is(0), is(1), is(2)) {
        (Some('/'), _, _) => 1,
        (Some('%'), Some('2'), Some('F' | 'f')) => 3,
        _ => 0,
    }
}

fn without_a_slash(letters: &[Letter]) -> Option<&[Letter]> {
    let ends = [1, 3].into_iter().filter_map(|length| {
        let at = letters.len().checked_sub(length)?;
        (slash_at(&letters[at..]) == length).then(|| &letters[..at])
    });
    ends.into_iter().next()
}

fn begins_a_path(letters: &[Letter], at: usize) -> bool {
    let length = slash_at(&letters[at..]);
    if length == 0 || slash_at(&letters[at + length..]) > 0 {
        return false;
    }
    let mut before = &letters[..at];
    while let Some(shorter) = without_a_slash(before) {
        before = shorter;
    }
    let ends_with = |text: &str| {
        let length = text.chars().count();
        let last = before.len().checked_sub(length).map(|from| &before[from..]);
        last.is_some_and(|last| last.iter().map(|letter| letter.is).eq(text.chars()))
    };
    before.last().is_none_or(|last| is_before_a_path(last.is)) || ends_with("file://localhost")
}

fn found_in(
    letters: &[Letter],
    is_named_there: &impl Fn(&Range<usize>) -> bool,
    elsewhere: &impl Fn(&str) -> Option<String>,
) -> Option<Found> {
    let begins = (0..letters.len()).filter(|at| begins_a_path(letters, *at));
    let begins: Vec<_> = begins.collect();
    let ends = begins.iter().skip(1).copied().chain(once(letters.len()));
    begins.iter().zip(ends).find_map(|(from, most)| {
        let mut path = String::new();
        for at in *from..most {
            let letter = letters[at].is;
            if matches!(letter, UNKNOWN | '\n' | '\r') {
                return None;
            }
            path.push(letter);
            if path.len() > MOST_BYTES_OF_A_PATH {
                return None;
            }
            let goes_on = letters.get(at + 1).is_some_and(|next| {
                next.is.is_alphanumeric() || matches!(next.is, '_' | '.' | '/' | '-')
            });
            if goes_on {
                continue;
            }
            if let Some(now) = moved(&path, elsewhere) {
                let path = &letters[*from..=at];
                let is_of_one = path.iter().all(|letter| letter.written == path[0].written);
                if is_of_one && is_named_there(&path[0].written) {
                    return None;
                }
                return Some(replaced(letters, *from..at + 1, &now));
            }
        }
        None
    })
}

fn moved(path: &str, elsewhere: &impl Fn(&str) -> Option<String>) -> Option<String> {
    elsewhere(path).or_else(|| {
        let plain = without_codes(path).filter(|plain| plain != path)?;
        elsewhere(&plain).map(|to| with_codes(&to))
    })
}

fn replaced(letters: &[Letter], path: Range<usize>, now: &str) -> Found {
    let same_ending = letters[path.clone()].iter().rev().zip(now.chars().rev());
    let same_ending = same_ending.take_while(|(letter, now)| letter.is == *now);
    let stays = |length: &usize| {
        let at = path.end - length;
        at == letters.len() || at > 0 && letters[at].written != letters[at - 1].written
    };
    let most = same_ending.count().min(path.len() - 1);
    let stays = (0..=most).rev().find(stays).unwrap_or(0);
    let path = path.start..path.end - stays;
    let changes = now.chars().count() - stays;
    let now: String = now.chars().take(changes).collect();

    let changed = &letters[path.clone()];
    let mut written = changed[0].written.start..changed[changed.len() - 1].written.end;
    let crossed = |written: &Range<usize>| {
        let mut around = changed.iter().flat_map(|letter| &letter.within);
        let is_cut = |one: &&Range<usize>| {
            let holds = one.start <= written.start && written.end <= one.end;
            let is_held = written.start <= one.start && one.end <= written.end;
            !holds && !is_held
        };
        around.find(is_cut).cloned()
    };
    while let Some(one) = crossed(&written) {
        written = written.start.min(one.start)..written.end.max(one.end);
    }
    let text = |letters: &mut dyn Iterator<Item = &Letter>| -> String {
        letters.map(|letter| letter.is).collect()
    };
    let is_within = |letter: &&Letter| {
        written.start <= letter.written.start && letter.written.end <= written.end
    };
    let before = text(&mut letters[..path.start].iter().filter(is_within));
    let after = text(&mut letters[path.end..].iter().filter(is_within));
    Found {
        now: format!("{before}{now}{after}"),
        written,
    }
}

fn open_braces(value: &str) -> usize {
    value
        .matches("${")
        .count()
        .abs_diff(value.matches('}').count())
}

fn without_codes(path: &str) -> Option<String> {
    let mut out = Vec::with_capacity(path.len());
    let mut rest = path.as_bytes();
    while let Some((first, after)) = rest.split_first() {
        let code = match (first, after) {
            (b'%', [high, low, ..]) => {
                let digit = |byte: &u8| char::from(*byte).to_digit(16);
                digit(high)
                    .zip(digit(low))
                    .and_then(|(high, low)| u8::try_from(high * 16 + low).ok())
            }
            _ => None,
        };
        out.push(code.unwrap_or(*first));
        rest = if code.is_some() { &after[2..] } else { after };
    }
    String::from_utf8(out).ok()
}

fn with_codes(path: &str) -> String {
    let mut out = String::with_capacity(path.len());
    for byte in path.bytes() {
        if byte.is_ascii_alphanumeric() || b"/-_.~".contains(&byte) {
            out.push(byte.into());
        } else {
            out.push_str(&format!("%{byte:02X}"));
        }
    }
    out
}
