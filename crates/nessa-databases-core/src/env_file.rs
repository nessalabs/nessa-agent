use crate::Address;
use std::collections::BTreeMap;

pub type Known = BTreeMap<String, String>;

const EXAMPLES: [&str; 4] = ["example", "sample", "template", "dist"];

pub fn is_env(name: &str) -> bool {
    name == ".env"
        || name
            .strip_prefix(".env.")
            .is_some_and(|rest| !rest.split('.').any(|part| EXAMPLES.contains(&part)))
}

pub fn addresses(text: &str) -> Vec<(String, Address)> {
    let mut values = Known::new();
    learn(text, &mut values);
    values
        .into_iter()
        .filter_map(|(name, value)| Some((name, Address::read(&value)?)))
        .collect()
}

pub fn learn(text: &str, known: &mut Known) {
    for line in text.lines() {
        if let Some((name, value)) = assigned(line, known) {
            known.insert(name, value);
        }
    }
}

fn assigned(line: &str, known: &Known) -> Option<(String, String)> {
    let line = line.trim();
    let line = line.strip_prefix("export ").unwrap_or(line);
    let (name, value) = line.split_once('=')?;
    let name = name.trim();
    let is_name = |letter: char| letter.is_ascii_alphanumeric() || letter == '_';
    if name.is_empty() || !name.chars().all(is_name) {
        return None;
    }
    let value = value.trim();
    let value = match value.chars().next() {
        Some('\'') => return Some((name.into(), value[1..].split('\'').next()?.into())),
        Some('"') => value[1..].split('"').next()?,
        _ => value.split(" #").next()?.trim_end(),
    };
    Some((name.into(), filled_in(value, known)))
}

fn filled_in(value: &str, known: &Known) -> String {
    let mut out = String::new();
    let mut rest = value;
    while let Some((before, after)) = rest.split_once("${") {
        out.push_str(before);
        let Some((name, after)) = after.split_once('}') else {
            out.push_str("${");
            rest = after;
            break;
        };
        out.push_str(known.get(name).map_or("", String::as_str));
        rest = after;
    }
    out.push_str(rest);
    out
}
