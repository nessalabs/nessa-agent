use crate::env_file::assigned;
use std::collections::BTreeMap;

pub const SQLITE_START: &[u8; 16] = b"SQLite format 3\0";
const SQLITE_ENDINGS: [&str; 4] = ["db", "sqlite", "sqlite3", "db3"];
const ENDS_A_PATH: [char; 4] = ['?', '#', ';', '&'];

pub fn is_named_as_sqlite(path: &str) -> bool {
    path.rsplit_once('.')
        .is_some_and(|(_, ending)| SQLITE_ENDINGS.contains(&ending))
}

pub fn with_files_elsewhere(
    text: &str,
    home: Option<&str>,
    elsewhere: impl Fn(&str) -> Option<String>,
) -> String {
    let home = home.map(|home| home.trim_end_matches('/'));
    let mut known = BTreeMap::new();
    if let Some(home) = home {
        known.insert("HOME".to_owned(), home.to_owned());
    }
    let mut out = String::with_capacity(text.len());
    for line in text.split_inclusive('\n') {
        let Some((name, value)) = assigned(line, &known) else {
            out.push_str(line);
            continue;
        };
        let value = with_home(value, home);
        match moved(&value, &elsewhere).and_then(|moved| written(line, &moved)) {
            Some(line) => out.push_str(&line),
            None => out.push_str(line),
        }
        known.insert(name, value);
    }
    out
}

fn with_home(value: String, home: Option<&str>) -> String {
    let Some(home) = home else { return value };
    let value = value.replace("$HOME/", &format!("{home}/"));
    let (scheme, rest) = value.split_at(scheme_of(&value));
    match rest.strip_prefix("~/") {
        Some(rest) => format!("{scheme}{home}/{rest}"),
        None => value,
    }
}

fn scheme_of(value: &str) -> usize {
    let is_of_a_scheme =
        |letter: char| letter.is_ascii_alphanumeric() || matches!(letter, '+' | '.' | '-' | ':');
    let rest = value.trim_start_matches(is_of_a_scheme);
    let scheme = value.len() - rest.len();
    if value[..scheme].is_empty() || value[..scheme].ends_with(':') {
        scheme
    } else {
        0
    }
}

fn moved(value: &str, elsewhere: impl Fn(&str) -> Option<String>) -> Option<String> {
    let (scheme, rest) = value.split_at(scheme_of(value));
    let path = rest.trim_start_matches('/');
    let slashes = rest.len() - path.len();
    let extra = slashes.checked_sub(1)?;
    let ends = path.find(ENDS_A_PATH).unwrap_or(path.len());
    let (path, after) = path.split_at(ends);
    let as_it_is = elsewhere(&format!("/{path}"));
    let to = as_it_is.or_else(|| {
        let without_codes = path.replace("%20", " ");
        let is_coded = without_codes != path;
        let to = is_coded.then(|| elsewhere(&format!("/{without_codes}")))?;
        to.map(|to| to.replace(' ', "%20"))
    })?;
    Some(format!("{scheme}{}{to}{after}", &rest[..extra]))
}

fn written(line: &str, value: &str) -> Option<String> {
    let (before, after) = line.split_once('=')?;
    let quote = match after.trim_start().chars().next() {
        Some('\'') => '\'',
        _ => '"',
    };
    let ends = if line.ends_with('\n') { "\n" } else { "" };
    (!value.contains(quote)).then(|| format!("{before}={quote}{value}{quote}{ends}"))
}
