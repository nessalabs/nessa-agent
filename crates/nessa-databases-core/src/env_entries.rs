use std::collections::{BTreeMap, BTreeSet};
use std::ops::Range;

pub(crate) const UNKNOWN: char = '\0';

const MOST_VALUES: usize = 64;
const DEEPEST: usize = 8;
const MOST_READINGS: usize = 4096;
const MOST_LETTERS: usize = 64 * 1024;
const MOST_LETTERS_INSIDE: usize = 4096;
const MOST_STEPS: usize = 64;
const MOST_WORK: usize = 64 * 1024 * 1024;
pub(crate) const WORK_OF_A_LETTER: usize = 8;
const SERVERS: [&str; 13] = [
    "postgres",
    "postgresql",
    "mysql",
    "mysql2",
    "mariadb",
    "sqlserver",
    "mongodb",
    "redis",
    "rediss",
    "amqp",
    "amqps",
    "http",
    "https",
];

#[derive(Clone, Debug, Default)]
pub struct Known {
    values: BTreeMap<String, Vec<Value>>,
    in_force: BTreeMap<String, Value>,
    fixed: BTreeSet<String>,
    cut: BTreeSet<String>,
    is_cut_short: bool,
}

#[derive(Clone, Debug)]
pub(crate) struct Value {
    text: String,
    from: BTreeSet<usize>,
}

pub(crate) type Picked<'a> = BTreeMap<&'a str, Option<&'a Value>>;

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
            let home = Value::from(home.trim_end_matches('/').to_owned());
            known.values.insert("HOME".to_owned(), vec![home]);
        }
        known
    }

    pub fn learn_fixed(&mut self, texts: &[String]) {
        let names = texts.iter().flat_map(|text| entries(text));
        let names = names.filter_map(|entry| entry.name.map(str::to_owned));
        self.fixed.extend(names);
    }

    pub(crate) fn is_fixed(&self, name: &str) -> bool {
        self.fixed.contains(name)
    }

    pub fn learn(&mut self, texts: &[String]) {
        let entries = texts.iter().flat_map(|text| entries(text));
        let entries = entries.filter(|entry| !is_of_a_server(entry.value));
        let entries: Vec<_> = entries.collect();
        let mut work = Work::default();
        for _ in 0..MOST_STEPS {
            let mut is_new = false;
            for (at, entry) in entries.iter().enumerate() {
                let Some(name) = entry.name.filter(|name| !self.cut.contains(*name)) else {
                    continue;
                };
                let of_it = self.learn_one(name, entry.value, at, &mut work);
                is_new |= of_it.unwrap_or_else(|| self.cut.insert(name.to_owned()));
            }
            if !is_new {
                return;
            }
        }
        self.knows_not_all();
    }

    pub fn knows_not_all(&mut self) {
        self.is_cut_short = true;
    }

    fn learn_one(&mut self, name: &str, text: &str, at: usize, work: &mut Work) -> Option<bool> {
        let others: Vec<_> = self.values.get(name).cloned().unwrap_or_default();
        let mut values = others.clone();
        for picked in self.readings(text, Some(at), work)? {
            let value = in_letters(text, &picked)?;
            work.takes(value.len() * WORK_OF_A_LETTER)?;
            let used = picked.values().flatten().flat_map(|value| &value.from);
            let from: BTreeSet<_> = used.copied().chain([at]).collect();
            let is_known = |one: &Value| one.text == value && one.from.is_subset(&from);
            if values.iter().any(is_known) {
                continue;
            }
            if values.len() == MOST_VALUES || value.len() > MOST_LETTERS {
                return None;
            }
            values.push(Value { text: value, from });
        }
        let is_new = values.len() > others.len();
        self.values.insert(name.to_owned(), values);
        Some(is_new)
    }

    pub(crate) fn goes_by(&mut self, entry: &Entry<'_>) {
        let Some(name) = entry.name else { return };
        let picked = |(name, has_another)| (name, self.choices(name, has_another, None)[0]);
        let picked = names_in(entry.value).map(|names| names.into_iter().map(picked).collect());
        let value = picked.and_then(|picked| in_letters(entry.value, &picked));
        match value {
            Some(value) => self.in_force.insert(name.to_owned(), Value::from(value)),
            None => self.in_force.remove(name),
        };
    }

    pub(crate) fn readings<'a>(
        &'a self,
        text: &'a str,
        by: Option<usize>,
        work: &mut Work,
    ) -> Option<Vec<Picked<'a>>> {
        let names = names_in(text)?;
        let is_cut = |name: &&str| self.is_cut_short || self.cut.contains(*name);
        if names.keys().any(is_cut) {
            return None;
        }
        let choices = names
            .into_iter()
            .map(|(name, has_another)| (name, self.choices(name, has_another, by)));
        let choices: Vec<_> = choices.collect();
        let many = choices.iter().try_fold(1_usize, |many, (_, choices)| {
            Some(many * choices.len()).filter(|many| *many <= MOST_READINGS)
        })?;
        let closing = text.matches("${").count() * text.len().min(MOST_LETTERS_INSIDE);
        work.takes(many * (text.len() + closing + choices.len() * WORK_OF_A_LETTER))?;
        let mut readings = vec![Picked::new()];
        for (name, choices) in choices {
            let with = |choice: &Option<&'a Value>| {
                let picked = readings.iter().map(|picked: &Picked<'a>| {
                    let mut picked = picked.clone();
                    picked.insert(name, *choice);
                    picked
                });
                picked.collect::<Vec<_>>()
            };
            readings = choices.iter().flat_map(with).collect();
        }
        Some(readings)
    }

    fn choices(&self, name: &str, has_another: bool, by: Option<usize>) -> Vec<Option<&Value>> {
        let mut choices: Vec<&Value> = self.in_force.get(name).into_iter().collect();
        for one in self.values.get(name).into_iter().flatten() {
            let is_there = match by {
                Some(by) => one.from.contains(&by),
                None => choices.iter().any(|other| other.text == one.text),
            };
            if !is_there {
                choices.push(one);
            }
        }
        let mut choices: Vec<_> = choices.into_iter().map(Some).collect();
        if has_another || choices.is_empty() {
            choices.push(None);
        }
        choices
    }
}

impl From<String> for Value {
    fn from(text: String) -> Self {
        let from = BTreeSet::new();
        Self { text, from }
    }
}

pub(crate) struct Work(usize);

impl Default for Work {
    fn default() -> Self {
        Self(MOST_WORK)
    }
}

impl Work {
    pub(crate) fn takes(&mut self, more: usize) -> Option<()> {
        self.0 = self.0.checked_sub(more)?;
        Some(())
    }
}

pub(crate) fn is_of_a_server(value: &str) -> bool {
    let scheme = value.split_once("://").map(|(scheme, _)| scheme);
    let scheme = scheme.map(|scheme| scheme.strip_prefix("jdbc:").unwrap_or(scheme));
    let scheme = scheme.map(|scheme| scheme.split_once('+').map_or(scheme, |(first, _)| first));
    let is_one = !value.contains([' ', '\t', '\n', ',']);
    is_one && scheme.is_some_and(|scheme| SERVERS.contains(&scheme))
}

fn names_in(text: &str) -> Option<BTreeMap<&str, bool>> {
    let mut names: BTreeMap<&str, bool> = BTreeMap::new();
    for (at, _) in text.match_indices('$') {
        let rest = &text[at + 1..];
        match name_in(rest) {
            Some(named) => *names.entry(named.name).or_default() |= named.another.is_some(),
            None if rest.starts_with('{') && rest.len() > MOST_LETTERS_INSIDE => return None,
            None => {}
        }
    }
    if text.contains('~') {
        names.entry("HOME").or_default();
    }
    Some(names)
}

fn in_letters(text: &str, picked: &Picked<'_>) -> Option<String> {
    let letters = spelled_out(text, picked)?;
    Some(letters.into_iter().map(|letter| letter.is).collect())
}

pub(crate) struct Letter {
    pub(crate) is: char,
    pub(crate) written: Range<usize>,
    pub(crate) within: Vec<Range<usize>>,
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

pub(crate) fn spelled_out(text: &str, picked: &Picked<'_>) -> Option<Vec<Letter>> {
    let mut letters = Vec::with_capacity(text.len());
    spell_out(text, 0, &[], picked, &mut letters).then_some(letters)
}

fn spell_out(
    text: &str,
    from: usize,
    within: &[Range<usize>],
    picked: &Picked<'_>,
    letters: &mut Vec<Letter>,
) -> bool {
    if within.len() > DEEPEST {
        return false;
    }
    let value = |name: &str| {
        let value = picked.get(name).copied().flatten();
        value.map(|value| value.text.as_str())
    };
    let mut at = 0;
    while let Some(is) = text[at..].chars().next() {
        let rest = &text[at..];
        let is_before = |last: &Letter| is_before_a_path(last.is);
        let named = if is == '$' { name_in(&rest[1..]) } else { None };
        if let Some(Named {
            name,
            length,
            another:
                Some(Another {
                    when_set,
                    empty_is_set,
                    text,
                }),
        }) = &named
        {
            let is_set = value(name).is_some_and(|value| *empty_is_set || !value.is_empty());
            if !is_set || *when_set {
                let mut within = within.to_vec();
                within.push(from + at..from + at + 1 + length);
                let begins = from + at + 1 + text.start;
                let another = &rest[1..][text.clone()];
                if is_set == *when_set && !spell_out(another, begins, &within, picked, letters) {
                    return false;
                }
                at += 1 + length;
                continue;
            }
        }
        let named = match named {
            Some(named) => Some((value(named.name), 1 + named.length)),
            None if is == '~' && (rest.len() == 1 || rest[1..].starts_with('/')) => {
                let home = value("HOME").filter(|_| letters.last().is_none_or(is_before));
                home.map(|home| (Some(home), 1))
            }
            None => None,
        };
        let (value, length) = match named {
            Some((Some(value), length)) => (value, length),
            Some((None, length)) => ("\0", length),
            None => (&rest[..is.len_utf8()], is.len_utf8()),
        };
        let written = from + at..from + at + length;
        letters.extend(value.chars().map(|is| Letter {
            is,
            written: written.clone(),
            within: within.to_vec(),
        }));
        at += length;
        if letters.len() > MOST_LETTERS {
            return false;
        }
    }
    true
}

struct Another {
    when_set: bool,
    empty_is_set: bool,
    text: Range<usize>,
}

pub(crate) struct Named<'a> {
    pub(crate) name: &'a str,
    length: usize,
    another: Option<Another>,
}

pub(crate) fn name_in(rest: &str) -> Option<Named<'_>> {
    let is_braced = rest.starts_with('{');
    let inside = if is_braced { &rest[1..] } else { rest };
    let ends = inside.find(|letter: char| !letter.is_ascii_alphanumeric() && letter != '_');
    let (name, after) = inside.split_at(ends.unwrap_or(inside.len()));
    if !is_name(name) {
        return None;
    }
    let (length, another) = if !is_braced {
        (name.len(), None)
    } else if after.starts_with('}') {
        (name.len() + 2, None)
    } else {
        let sign = after.strip_prefix(':').unwrap_or(after);
        let kind = sign.chars().next()?;
        if !matches!(kind, '-' | '=' | '+' | '?') {
            return None;
        }
        let begins = 1 + name.len() + after.len() - sign.len() + 1;
        let ends = begins + closes(&rest[begins..])?;
        let another = Another {
            when_set: kind == '+',
            empty_is_set: !after.starts_with(':'),
            text: begins..ends,
        };
        (ends + 1, (kind != '?').then_some(another))
    };
    Some(Named {
        name,
        length,
        another,
    })
}

fn closes(text: &str) -> Option<usize> {
    let mut open = 0;
    let mut letters = text.char_indices().take(MOST_LETTERS_INSIDE);
    letters.find_map(|(at, letter)| {
        match letter {
            '}' if open == 0 => return Some(at),
            '}' => open -= 1,
            '{' if text[..at].ends_with('$') => open += 1,
            _ => {}
        }
        None
    })
}
