use std::collections::BTreeMap;
use std::ops::Range;

pub(crate) const UNKNOWN: char = '\0';

const MOST_VALUES: usize = 8;
const MOST_STEPS: usize = 8;
const MOST_BYTES_OF_A_VALUE: usize = 4096;

#[derive(Clone, Debug, Default)]
pub struct Known(BTreeMap<String, Vec<String>>);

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

impl Known {
    pub fn home(home: Option<&str>) -> Self {
        let mut known = Self::default();
        if let Some(home) = home {
            known.adds("HOME", home.trim_end_matches('/').to_owned());
        }
        known
    }

    pub fn learn(&mut self, texts: &[String]) {
        let entries: Vec<_> = texts.iter().flat_map(|text| entries(text)).collect();
        for _ in 0..MOST_STEPS {
            let mut is_new = false;
            for entry in &entries {
                let Some(name) = entry.name else { continue };
                for one in 0..self.most() {
                    let value = spelled_out(entry.value, self, one);
                    let value = value.into_iter().map(|letter| letter.is).collect();
                    is_new |= self.adds(name, value);
                }
            }
            if !is_new {
                return;
            }
        }
    }

    pub(crate) fn most(&self) -> usize {
        1 + self.0.values().map(Vec::len).max().unwrap_or(0)
    }

    fn adds(&mut self, name: &str, value: String) -> bool {
        let values = self.0.entry(name.to_owned()).or_default();
        let is_new = values.len() < MOST_VALUES
            && value.len() <= MOST_BYTES_OF_A_VALUE
            && !value.contains('$')
            && !values.contains(&value);
        if is_new {
            values.push(value);
        }
        is_new
    }

    fn value(&self, name: &str, one: usize, or_none: bool) -> Option<&str> {
        let values = self.0.get(name)?;
        let choices = values.len() + usize::from(or_none);
        values.get(one % choices.max(1)).map(String::as_str)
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

pub(crate) fn spelled_out(text: &str, known: &Known, one: usize) -> Vec<Letter> {
    let mut letters: Vec<Letter> = Vec::with_capacity(text.len());
    let mut at = 0;
    while let Some(is) = text[at..].chars().next() {
        let rest = &text[at..];
        let is_before = |last: &Letter| is_before_a_path(last.is);
        let named = match is {
            '$' => name_in(&rest[1..]).and_then(|named| {
                let value = known.value(named.name, one, named.has_another);
                let is_told = value.is_some() || !named.has_another;
                is_told.then_some((value, 1 + named.length))
            }),
            '~' if rest[1..].starts_with('/') && letters.last().is_none_or(is_before) => {
                known.value("HOME", one, false).map(|home| (Some(home), 1))
            }
            _ => None,
        };
        let (value, length) = match named {
            Some((Some(value), length)) => (value, length),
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

struct Named<'a> {
    name: &'a str,
    length: usize,
    has_another: bool,
}

fn name_in(rest: &str) -> Option<Named<'_>> {
    let is_braced = rest.starts_with('{');
    let inside = if is_braced { &rest[1..] } else { rest };
    let ends = inside.find(|letter: char| !letter.is_ascii_alphanumeric() && letter != '_');
    let (name, after) = inside.split_at(ends.unwrap_or(inside.len()));
    let (length, has_another) = match is_braced {
        false => (name.len(), false),
        true if after.starts_with('}') => (name.len() + 2, false),
        true if after.starts_with([':', '-']) => (name.len() + after.find('}')? + 2, true),
        true => return None,
    };
    is_name(name).then_some(Named {
        name,
        length,
        has_another,
    })
}
