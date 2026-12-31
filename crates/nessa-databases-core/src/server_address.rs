use crate::env_entries::{entries, name_in, spelled_out, Known, Letter, Work, UNKNOWN};
use crate::Place;
use std::ops::Range;

const SCHEMES: [&str; 2] = ["postgres", "postgresql"];
const USUAL_PORT: &str = "5432";
pub const MOST_BYTES_OF_A_NAME: usize = 63;

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct ServerDatabase {
    pub variable: String,
    pub host: String,
    pub port: String,
    pub name: String,
    pub is_here: bool,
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

pub fn name_while_made(theirs: &str, copy: &str) -> Option<String> {
    let worktree = copy.strip_prefix(theirs)?.strip_prefix(ENDS_A_COPY)?;
    ending_of(worktree)?;
    (copy.len() <= MOST_BYTES_OF_A_NAME).then(|| format!("{theirs}{ENDS_ONE_BEING_MADE}{worktree}"))
}

struct Parts {
    host: Range<usize>,
    port: Range<usize>,
    name: Range<usize>,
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
            Some(variable) => named_in(&value, variable, &known, &mut work)?,
            None => None,
        };
        if let Some(Named { database, ends }) = named {
            if database.is_here {
                let is_too_long = database.name.len() + ending.len() > MOST_BYTES_OF_A_NAME;
                let ends = ends.filter(|_| !is_too_long)?;
                value.insert_str(ends, ending);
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
    ends: Option<usize>,
}

fn named_in(value: &str, variable: &str, known: &Known, work: &mut Work) -> Option<Option<Named>> {
    if !value.contains(':') && !value.contains('$') {
        return Some(None);
    }
    let Some(picked) = known.first_reading(value, work)? else {
        return Some(None);
    };
    let letters = spelled_out(value, &picked)?;
    let Some(parts) = parts_of(&letters) else {
        return Some(None);
    };
    let is_one_variable = letters.iter().all(|one| one.written == letters[0].written);
    let sets_it = name_in(value.strip_prefix('$').unwrap_or_default());
    if is_one_variable && sets_it.is_some_and(|sets_it| !known.is_fixed(sets_it.name)) {
        return Some(None);
    }
    let said = |part: &Range<usize>| -> String {
        letters[part.clone()]
            .iter()
            .map(|letter| match letter.is {
                UNKNOWN => '?',
                is => is,
            })
            .collect()
    };
    let host = said(&parts.host);
    let is_here = |host: &str| Place::of(host).is_some_and(|place| place.is_here());
    let hosts = match written_of(&letters, &parts.host) {
        Some(written) if value[written.clone()].contains('$') => {
            let is_in_it = |letter: &&Letter| written.contains(&letter.written.start);
            let is_alone = letters.iter().filter(is_in_it).count() == parts.host.len();
            let text = if is_alone {
                &value[written.clone()]
            } else {
                value
            };
            let hosts = known.readings(text, None, work)?.into_iter().map(|picked| {
                let letters = spelled_out(text, &picked)?;
                let host = match is_alone {
                    true => 0..letters.len(),
                    false => parts_of(&letters).map_or(0..0, |parts| parts.host),
                };
                Some(letters[host].iter().map(|letter| letter.is).collect())
            });
            hosts.collect::<Option<Vec<String>>>()?
        }
        _ => vec![host.clone()],
    };
    let port = Some(said(&parts.port)).filter(|port| !port.is_empty());
    let last = &letters[parts.name.end - 1];
    let next = letters.get(parts.name.end);
    let is_cut = next.is_some_and(|next| next.written == last.written) || !last.within.is_empty();
    Some(Some(Named {
        ends: (!is_cut).then_some(last.written.end),
        database: ServerDatabase {
            variable: variable.to_owned(),
            is_here: hosts.iter().any(|host| is_here(&without_codes(host))),
            host: Place::of(&without_codes(&host)).map_or(host, |place| place.host()),
            port: port.unwrap_or_else(|| USUAL_PORT.into()),
            name: without_codes(&said(&parts.name)),
        },
    }))
}

fn without_codes(text: &str) -> String {
    crate::address::plain(text).unwrap_or_else(|| text.to_owned())
}

fn written_of(letters: &[Letter], part: &Range<usize>) -> Option<Range<usize>> {
    let part = &letters[part.clone()];
    Some(part.first()?.written.start..part.last()?.written.end)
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
    (!parts.name.is_empty()).then_some(parts)
}
