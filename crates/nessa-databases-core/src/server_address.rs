use crate::env_entries::{
    entries, name_in, spelled_out, Entry, Known, Letter, Picked, Unset, Work, UNKNOWN,
};
use crate::{Address, Place};
use std::collections::BTreeMap;
use std::fmt;
use std::ops::Range;

const SCHEMES: [&str; 2] = ["postgres", "postgresql"];
const JDBC: &str = "jdbc:";
const USUAL_PORT: &str = "5432";
pub const MOST_BYTES_OF_A_NAME: usize = 63;

#[derive(Clone, PartialEq, Eq)]
pub struct ServerDatabase {
    pub variable: String,
    pub host: String,
    pub port: String,
    pub name: String,
    pub is_here: bool,
    pub address: Option<String>,
}

impl fmt::Debug for ServerDatabase {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        out.debug_struct("ServerDatabase")
            .field("variable", &self.variable)
            .field("host", &self.host)
            .field("port", &self.port)
            .field("name", &self.name)
            .field("is_here", &self.is_here)
            .finish_non_exhaustive()
    }
}

const ENDS_A_COPY: &str = "_nessa_";
const ENDS_ONE_BEING_MADE: &str = "_nessa-";
pub const LETTERS_OF_A_WORKTREE: usize = 10;

pub fn ending_of(worktree: &str) -> Option<String> {
    let is_one = worktree.len() == LETTERS_OF_A_WORKTREE
        && worktree
            .bytes()
            .all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'));
    is_one.then(|| format!("{ENDS_A_COPY}{worktree}"))
}

pub fn name_while_made(copy: &str) -> Option<(&str, String)> {
    let (theirs, worktree) = copy.rsplit_once(ENDS_A_COPY)?;
    ending_of(worktree)?;
    let is_one = !theirs.is_empty() && copy.len() <= MOST_BYTES_OF_A_NAME;
    is_one.then(|| (theirs, format!("{theirs}{ENDS_ONE_BEING_MADE}{worktree}")))
}

struct Parts {
    host: Range<usize>,
    port: Range<usize>,
    name: Range<usize>,
    is_unclear: bool,
}

pub fn server_databases(text: &str, known: &Known) -> Option<Vec<ServerDatabase>> {
    Some(with_own_server_databases(text, known, "")?.1)
}

pub fn addresses(text: &str, known: &Known) -> BTreeMap<String, Address> {
    let mut known = known.clone();
    let mut work = Work::default();
    let mut found = BTreeMap::new();
    if entries(text).any(|entry| known.goes_by(&entry, &mut work).is_none()) {
        return found;
    }
    for entry in entries(text) {
        if let Some(name) = entry.name {
            let mut read = || {
                let mut all = readings_of(&entry, &known, &mut work)?;
                let shown = all.swap_remove(likely(&all)?);
                let letters = shown.letters.into_iter().map(|letter| letter.is);
                let text: String = letters.filter(|letter| *letter != UNKNOWN).collect();
                Address::read(without_jdbc(&text))
            };
            match read() {
                Some(address) => found.insert(name.to_owned(), address),
                None => found.remove(name),
            };
        }
        if known.goes_by(&entry, &mut work).is_none() {
            break;
        }
    }
    found
}

pub fn with_own_server_databases(
    text: &str,
    known: &Known,
    ending: &str,
) -> Option<(String, Vec<ServerDatabase>)> {
    let mut known = known.clone();
    let mut work = Work::default();
    for entry in entries(text) {
        known.goes_by(&entry, &mut work)?;
    }
    let mut out = String::with_capacity(text.len());
    let mut all = Vec::new();
    for entry in entries(text) {
        let mut value = entry.value.to_owned();
        let named = match entry.name {
            Some(variable) => named_in(&entry, variable, &known, &mut work)?,
            None => None,
        };
        if let Some(Named {
            database,
            longest,
            ends,
        }) = named
        {
            if database.is_here && !ending.is_empty() {
                let is_too_long = longest + ending.len() > MOST_BYTES_OF_A_NAME;
                let last = ends.filter(|_| !is_too_long)?;
                let written = &value[last.clone()];
                let now = match written.strip_prefix('$') {
                    Some(name) if !name.is_empty() && !name.starts_with('{') => {
                        format!("${{{name}}}{ending}")
                    }
                    _ => format!("{written}{ending}"),
                };
                value.replace_range(last, &now);
            }
            all.push(database);
        }
        known.goes_by(&entry, &mut work)?;
        out.extend([entry.before, &value, entry.after]);
    }
    Some((out, all))
}

struct Named {
    database: ServerDatabase,
    longest: usize,
    ends: Option<Range<usize>>,
}

#[derive(Clone, PartialEq)]
enum Ends {
    At(Range<usize>),
    WithItsVariable,
}

struct Reading {
    letters: Vec<Letter>,
    parts: Parts,
    is_likely: bool,
    ends: Option<Ends>,
}

fn said(letters: &[Letter]) -> String {
    let shown = letters.iter().map(|letter| match letter.is {
        UNKNOWN => '?',
        is => is,
    });
    without_codes(&shown.collect::<String>())
}

fn place_of(letters: &[Letter], parts: &Parts) -> Option<Place> {
    Place::of(&said(&letters[parts.host.clone()]))
}

impl Reading {
    fn said(&self, part: &Range<usize>) -> String {
        said(&self.letters[part.clone()])
    }

    fn place(&self) -> Option<Place> {
        place_of(&self.letters, &self.parts)
    }

    fn at(&self) -> (String, String, String) {
        let host = self.place().map(|place| place.host());
        let port = self.said(&self.parts.port);
        (
            host.unwrap_or_else(|| self.said(&self.parts.host)),
            Some(port)
                .filter(|port| !port.is_empty())
                .unwrap_or_else(|| USUAL_PORT.into()),
            self.said(&self.parts.name),
        )
    }
}

fn ends_of(
    (letters, parts): (&[Letter], &Parts),
    value: &str,
    picked: &Picked<'_>,
    known: &Known,
) -> Option<Ends> {
    let names_it_itself = |letter: &Letter| {
        let named = name_in(value[letter.written.clone()].strip_prefix('$')?)?;
        let its = (*picked.get(named.name)?)?;
        let whole = as_written(&its.text);
        let parts = parts_of(&whole).filter(|parts| !parts.name.is_empty())?;
        let is_here = place_of(&whole, &parts).is_some_and(|place| place.is_here());
        (is_here && !known.is_fixed(named.name)).then(|| letter.written.clone())
    };
    let mut named: Vec<_> = letters[parts.name.clone()]
        .iter()
        .map(names_it_itself)
        .collect();
    named.dedup();
    match &named[..] {
        [Some(_)] => return Some(Ends::WithItsVariable),
        [None] => {}
        _ => return None,
    }
    let whole = |letter: &Letter| letter.within.first().unwrap_or(&letter.written).clone();
    let last = whole(&letters[parts.name.end - 1]);
    let next = letters.get(parts.name.end);
    next.is_none_or(|next| whole(next) != last)
        .then_some(Ends::At(last))
}

fn as_written(text: &str) -> Vec<Letter> {
    let letter = |(at, is): (usize, char)| Letter {
        is,
        written: at..at + is.len_utf8(),
        within: Vec::new(),
    };
    text.char_indices().map(letter).collect()
}

fn readings_of(entry: &Entry<'_>, known: &Known, work: &mut Work) -> Option<Vec<Reading>> {
    let value = entry.value;
    let unset = match entry.quote {
        Some('\'') => Unset::AsWritten,
        _ => Unset::AsWrittenWithoutBraces,
    };
    let mut all = Vec::new();
    for picked in known.readings(value, None, work)? {
        let letters = spelled_out(value, &picked, unset)?;
        if let Some(parts) = parts_of(&letters) {
            all.push(Reading {
                ends: match parts.is_unclear {
                    true => None,
                    false => ends_of((&letters, &parts), value, &picked, known),
                },
                letters,
                parts,
                is_likely: known.is_in_force(&picked),
            });
        }
    }
    Some(all)
}

fn likely(all: &[Reading]) -> Option<usize> {
    let first = (!all.is_empty()).then_some(0);
    all.iter().position(|one| one.is_likely).or(first)
}

fn named_in(
    entry: &Entry<'_>,
    variable: &str,
    known: &Known,
    work: &mut Work,
) -> Option<Option<Named>> {
    let value = entry.value;
    if !value.contains(':') && !value.contains('$') {
        return Some(None);
    }
    let all = readings_of(entry, known, work)?;
    let Some(shown) = likely(&all).map(|at| &all[at]) else {
        return Some(None);
    };
    if all.iter().any(|one| one.parts.is_unclear) {
        return None;
    }
    let is_here = |one: &&Reading| one.place().is_some_and(|place| place.is_here());
    let names = all.iter().filter(is_here).map(|one| one.at().2.len());
    let longest = names.max().unwrap_or_default();
    let mut here = all.iter().filter(is_here).map(|one| &one.ends);
    let first = here.next();
    let ends = match first {
        Some(first) => first.clone().filter(|_| here.all(|other| other == first)),
        None => shown.ends.clone(),
    };
    if ends == Some(Ends::WithItsVariable) {
        return Some(None);
    }
    let (host, port, name) = shown.at();
    let database = ServerDatabase {
        variable: variable.to_owned(),
        is_here: first.is_some(),
        host,
        port,
        name,
        address: None,
    };
    let is_one = all
        .iter()
        .filter(|one| one.is_likely)
        .all(|one| one.at() == shown.at());
    let address = match is_one {
        true => address_in(&shown.letters, &database)?,
        false => None,
    };
    Some(Some(Named {
        longest,
        ends: ends.and_then(|ends| match ends {
            Ends::At(ends) => Some(ends),
            Ends::WithItsVariable => None,
        }),
        database: ServerDatabase {
            address,
            ..database
        },
    }))
}

fn address_in(letters: &[Letter], found: &ServerDatabase) -> Option<Option<String>> {
    let text: String = letters.iter().map(|letter| letter.is).collect();
    let text = without_jdbc(&text);
    if text.contains(UNKNOWN) {
        return Some(None);
    }
    let Some(read) = Address::read(text) else {
        return Some(None);
    };
    let is_the_same = (read.place.host(), read.port.to_string(), &read.name)
        == (found.host.clone(), found.port.clone(), &found.name);
    is_the_same.then(|| Some(text.to_owned()))
}

fn without_jdbc(text: &str) -> &str {
    match text.get(..JDBC.len()) {
        Some(begins) if begins.eq_ignore_ascii_case(JDBC) => &text[JDBC.len()..],
        _ => text,
    }
}

fn without_codes(text: &str) -> String {
    crate::address::plain(text).unwrap_or_else(|| text.to_owned())
}

fn parts_of(letters: &[Letter]) -> Option<Parts> {
    let is = |at: usize| letters.get(at).map(|letter| letter.is);
    let find = |among: Range<usize>, of: &[char]| {
        let mut among = among;
        among.find(|at| is(*at).is_some_and(|letter| of.contains(&letter)))
    };
    let all = letters.len();
    let colon = find(0..all, &[':'])?;
    let scheme: String = letters[..colon].iter().map(|letter| letter.is).collect();
    let kind = scheme.split('+').next()?.to_ascii_lowercase();
    let is_jdbc = kind == "jdbc";
    let begins = match is_jdbc {
        true => {
            let after = find(colon + 1..all, &[':'])?;
            let kind: String = letters[colon + 1..after].iter().map(|one| one.is).collect();
            SCHEMES.contains(&kind.as_str()).then_some(after)?
        }
        false => SCHEMES.contains(&kind.as_str()).then_some(colon)?,
    };
    if (is(begins + 1), is(begins + 2)) != (Some('/'), Some('/')) {
        return None;
    }
    let begins = begins + 3;
    let options = find(begins..all, &['?']).unwrap_or(all);
    let slash = find(begins..options, &['/']).unwrap_or(options);
    let host_begins = (begins..slash)
        .rev()
        .find(|at| is(*at) == Some('@'))
        .map_or(begins, |at| at + 1);
    let bracket = find(host_begins..slash, &[']']).unwrap_or(host_begins);
    let host_ends = find(bracket..slash, &[':']).unwrap_or(slash);
    let mut parts = Parts {
        host: host_begins..host_ends,
        port: (host_ends + 1).min(slash)..slash,
        name: (slash + 1).min(options)..options,
        is_unclear: find(slash.min(options)..all, &['@']).is_some(),
    };
    let mut at = options + 1;
    while at < all {
        let ends = find(at..all, &['&']).unwrap_or(all);
        if let Some(equals) = find(at..ends, &['=']) {
            let key: String = letters[at..equals].iter().map(|one| one.is).collect();
            match key.as_str() {
                "host" => parts.host = equals + 1..ends,
                "port" => parts.port = equals + 1..ends,
                "dbname" => parts.name = equals + 1..ends,
                _ => {}
            }
        }
        at = ends + 1;
    }
    (parts.is_unclear || !parts.name.is_empty()).then_some(parts)
}
