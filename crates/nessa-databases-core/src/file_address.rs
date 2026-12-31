use crate::env_file::{learn, Known};
use std::iter::once;
use std::ops::Range;

pub const SQLITE_START: &[u8; 16] = b"SQLite format 3\0";
const SQLITE_ENDINGS: [&str; 4] = ["db", "sqlite", "sqlite3", "db3"];
pub const BESIDE_SQLITE: [&str; 3] = ["-wal", "-shm", "-journal"];
const MOST_IN_A_LINE: usize = 64;
const UNKNOWN: char = '\0';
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
    mut known: Known,
    elsewhere: impl Fn(&str) -> Option<String>,
) -> Option<String> {
    let mut out = String::with_capacity(text.len());
    for line in text.split_inclusive('\n') {
        let mut line = line.to_owned();
        if !line.trim_start().starts_with('#') {
            let mut left = MOST_IN_A_LINE;
            while let Some(found) = found_in(&line, &known, &elsewhere) {
                line = put(&line, found)?;
                left = left.checked_sub(1)?;
            }
        }
        learn(&line, &mut known);
        out.push_str(&line);
    }
    Some(out)
}

struct Letter {
    is: char,
    written: Range<usize>,
}

struct Found {
    written: Range<usize>,
    now: String,
}

fn is_before_a_path(letter: char) -> bool {
    letter.is_whitespace()
        || matches!(
            letter,
            '=' | ':' | ',' | '"' | '\'' | '`' | '|' | '(' | '[' | '{' | '<' | '>' | '@'
        )
}

fn spelled_out(line: &str, known: &Known) -> Vec<Letter> {
    let mut letters: Vec<Letter> = Vec::with_capacity(line.len());
    let mut at = 0;
    while let Some(is) = line[at..].chars().next() {
        let rest = &line[at..];
        let is_before = |last: &Letter| is_before_a_path(last.is);
        let named = match is {
            '$' => name_in(&rest[1..]).map(|(name, length)| (known.get(name), 1 + length)),
            '~' if rest[1..].starts_with('/') && letters.last().is_none_or(is_before) => {
                known.get("HOME").map(|home| (Some(home), 1))
            }
            _ => None,
        };
        let (value, length) = match named {
            Some((Some(value), length)) => (value.as_str(), length),
            Some((None, length)) => ("\0", length),
            None => (&rest[..is.len_utf8()], is.len_utf8()),
        };
        let written = at..at + length;
        letters.extend(value.chars().map(|is| Letter {
            is,
            written: written.clone(),
        }));
        at += length;
    }
    letters
}

fn name_in(rest: &str) -> Option<(&str, usize)> {
    let is_name = |name: &str| {
        let is_right = |letter: char| letter.is_ascii_alphanumeric() || letter == '_';
        !name.is_empty() && name.chars().all(is_right)
    };
    if let Some(inside) = rest.strip_prefix('{') {
        let (name, _) = inside.split_once('}')?;
        return is_name(name).then_some((name, name.len() + 2));
    }
    let ends = rest.find(|letter: char| !letter.is_ascii_alphanumeric() && letter != '_');
    let name = &rest[..ends.unwrap_or(rest.len())];
    is_name(name).then_some((name, name.len()))
}

fn found_in(
    line: &str,
    known: &Known,
    elsewhere: &impl Fn(&str) -> Option<String>,
) -> Option<Found> {
    let letters = spelled_out(line, known);
    let begins = |at: usize| {
        let next = letters.get(at + 1).map(|next| next.is);
        letters[at].is == '/'
            && next != Some('/')
            && letters[..at]
                .iter()
                .rev()
                .find(|before| before.is != '/')
                .is_none_or(|before| is_before_a_path(before.is))
    };
    let begins: Vec<_> = (0..letters.len()).filter(|at| begins(*at)).collect();
    let ends = begins.iter().skip(1).copied().chain(once(letters.len()));
    begins.iter().zip(ends).find_map(|(from, most)| {
        let mut path = String::new();
        for at in *from..most {
            let letter = letters[at].is;
            if matches!(letter, UNKNOWN | '\n' | '\r') {
                return None;
            }
            path.push(letter);
            let goes_on = letters.get(at + 1).is_some_and(|next| {
                next.is.is_alphanumeric() || matches!(next.is, '_' | '.' | '/' | '-')
            });
            if goes_on {
                continue;
            }
            if let Some(now) = moved(&path, elsewhere) {
                return Some(replaced(&letters, *from..at + 1, &now));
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
    let (first, last) = (&letters[path.start].written, &letters[path.end - 1].written);
    let of = |part: &[Letter], written: &Range<usize>| -> String {
        let same = part.iter().filter(|letter| letter.written == *written);
        same.map(|letter| letter.is).collect()
    };
    let before = of(&letters[..path.start], first);
    let after = of(&letters[path.end..], last);
    Found {
        written: first.start..last.end,
        now: format!("{before}{now}{after}"),
    }
}

fn put(line: &str, Found { written, now }: Found) -> Option<String> {
    let whole = |line: &str, now: &str| {
        let (before, after) = (&line[..written.start], &line[written.end..]);
        format!("{before}{now}{after}")
    };
    if now.contains(ENDS_A_VALUE) {
        return None;
    }
    let is_plain = !now.contains(|letter: char| letter.is_whitespace() || letter == '#');
    let begins = match line.split_once('=') {
        Some((name, value)) if name.len() < written.start => {
            line.len() - value.trim_start_matches([' ', '\t']).len()
        }
        _ => return Some(whole(line, &now)),
    };
    if is_plain || line[begins..].starts_with(['"', '\'', '`']) {
        return Some(whole(line, &now));
    }
    let after = &line[written.end..];
    let ends = [" #", "\t#"].iter().filter_map(|mark| after.find(mark));
    let ends = written.end + ends.min().unwrap_or(after.len());
    let ends = begins + line[begins..ends].trim_end().len();
    let (before, rest) = (&line[begins..written.start], &line[written.end..ends]);
    let value = format!("{before}{now}{rest}");
    (!value.contains('"')).then(|| format!("{}\"{value}\"{}", &line[..begins], &line[ends..]))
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
