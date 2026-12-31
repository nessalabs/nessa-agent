use std::collections::BTreeMap;
use std::ops::Range;

pub(crate) const UNKNOWN: char = '\0';

pub type Known = BTreeMap<String, String>;

pub(crate) struct Entry<'a> {
    pub(crate) before: &'a str,
    pub(crate) name: Option<&'a str>,
    pub(crate) quote: Option<char>,
    pub(crate) value: &'a str,
    pub(crate) after: &'a str,
}

pub(crate) fn entries(text: &str) -> impl Iterator<Item = Entry<'_>> {
    let mut rest = text;
    std::iter::from_fn(move || {
        if rest.is_empty() {
            return None;
        }
        let (entry, left) = first_entry(rest);
        rest = left;
        Some(entry)
    })
}

fn first_entry(text: &str) -> (Entry<'_>, &str) {
    let line = text.split_inclusive('\n').next().unwrap_or(text);
    let bare = line.trim_end_matches(['\n', '\r']);
    let entry = |name, quote, value: Range<usize>, ends: usize| Entry {
        before: &text[..value.start],
        name,
        quote,
        value: &text[value.clone()],
        after: &text[value.end..ends],
    };
    if bare.trim_start().starts_with('#') {
        let none = bare.len()..bare.len();
        return (entry(None, None, none, line.len()), &text[line.len()..]);
    }
    let Some(name) = name_of(bare) else {
        let whole = entry(None, None, 0..bare.len(), line.len());
        return (whole, &text[line.len()..]);
    };
    let equals = bare.find('=').map_or(bare.len(), |at| at + 1);
    let begins = equals + spaces(&bare[equals..]);
    let quote = bare[begins..].chars().next();
    if let Some(quote) = quote.filter(|first| matches!(first, '"' | '\'' | '`')) {
        let begins = begins + 1;
        if let Some(length) = until(&text[begins..], quote) {
            let value = begins..begins + length;
            let rest = &text[value.end..];
            let ends = value.end + rest.find('\n').map_or(rest.len(), |at| at + 1);
            return (entry(Some(name), Some(quote), value, ends), &text[ends..]);
        }
    }
    let comment = [" #", "\t#"];
    let comment = comment.iter().filter_map(|mark| bare[equals..].find(mark));
    let ends = equals + comment.min().unwrap_or(bare.len() - equals);
    let ends = begins.max(bare[..ends].trim_end().len());
    let value = entry(Some(name), None, begins..ends, line.len());
    (value, &text[line.len()..])
}

fn spaces(text: &str) -> usize {
    text.len() - text.trim_start_matches([' ', '\t']).len()
}

fn name_of(line: &str) -> Option<&str> {
    let (name, _) = line.split_once('=')?;
    let name = name.trim();
    let name = name.strip_prefix("export ").unwrap_or(name).trim();
    is_name(name).then_some(name)
}

fn is_name(name: &str) -> bool {
    let is_right = |letter: char| letter.is_ascii_alphanumeric() || letter == '_';
    !name.is_empty() && name.chars().all(is_right)
}

fn until(text: &str, quote: char) -> Option<usize> {
    let mut is_escaped = false;
    text.char_indices().find_map(|(at, letter)| {
        let ends = letter == quote && !is_escaped;
        is_escaped = letter == '\\' && quote == '"' && !is_escaped;
        ends.then_some(at)
    })
}

pub fn learn(text: &str, known: &mut Known) {
    for entry in entries(text) {
        learn_one(&entry, entry.value, known);
    }
}

pub(crate) fn learn_one(entry: &Entry<'_>, value: &str, known: &mut Known) {
    if let Some(name) = entry.name {
        let value = spelled_out(value, known);
        let value = value.into_iter().map(|letter| letter.is).collect();
        known.insert(name.to_owned(), value);
    }
}

pub(crate) struct Letter {
    pub(crate) is: char,
    pub(crate) written: Range<usize>,
}

pub(crate) fn is_before_a_path(letter: char) -> bool {
    letter.is_whitespace()
        || matches!(
            letter,
            '=' | ':'
                | ','
                | ';'
                | '-'
                | '"'
                | '\''
                | '`'
                | '|'
                | '('
                | '['
                | '{'
                | '<'
                | '>'
                | '@'
        )
}

pub(crate) fn spelled_out(text: &str, known: &Known) -> Vec<Letter> {
    let mut letters: Vec<Letter> = Vec::with_capacity(text.len());
    let mut at = 0;
    while let Some(is) = text[at..].chars().next() {
        let rest = &text[at..];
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
    if let Some(inside) = rest.strip_prefix('{') {
        let (name, _) = inside.split_once('}')?;
        return is_name(name).then_some((name, name.len() + 2));
    }
    let ends = rest.find(|letter: char| !letter.is_ascii_alphanumeric() && letter != '_');
    let name = &rest[..ends.unwrap_or(rest.len())];
    is_name(name).then_some((name, name.len()))
}
