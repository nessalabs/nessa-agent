use std::collections::BTreeMap;

use nessa_agent_domain::mcp_skills::{parse_frontmatter, FrontmatterValue, McpSkillError};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Why {
    Missing,
    Unreadable,
    Unknown,
    Path,
    Twice,
    TooMany,
    TooLarge,
    OtherName,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Invalid {
    pub file: String,
    pub field: Option<String>,
    pub why: Why,
}

impl Invalid {
    pub fn file(file: &str, why: Why) -> Self {
        Self {
            file: file.into(),
            field: None,
            why,
        }
    }

    pub fn field(file: &str, field: &str, why: Why) -> Self {
        Self {
            field: Some(field.into()),
            ..Self::file(file, why)
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Header {
    pub entries: Vec<Entry>,
    pub body: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Entry {
    pub key: String,
    pub raw: String,
}

pub(super) type Fields = BTreeMap<String, FrontmatterValue>;

impl Header {
    pub fn split(file: &str, text: &str) -> Result<Self, Invalid> {
        let unreadable = || Invalid::file(file, Why::Unreadable);
        let text = text.strip_prefix('\u{feff}').unwrap_or(text);
        let text = text.replace("\r\n", "\n");
        let rest = text.strip_prefix("---\n").ok_or_else(unreadable)?;
        let mut entries: Vec<Entry> = Vec::new();
        let mut read = 0;
        for line in rest.split_inclusive('\n') {
            read += line.len();
            let bare = line.trim_end_matches('\n');
            if bare == "---" {
                return Ok(Self {
                    entries,
                    body: rest[read..].trim_start_matches('\n').to_owned(),
                });
            }
            let begins = bare
                .chars()
                .next()
                .is_some_and(|first| !first.is_whitespace() && first != '#' && first != '-');
            if begins {
                let key = bare.split(':').next().unwrap_or_default().trim();
                let key = key.trim_matches(|quote| quote == '"' || quote == '\'');
                if entries.iter().any(|entry| entry.key == key) {
                    return Err(Invalid::field(file, key, Why::Twice));
                }
                entries.push(Entry {
                    key: key.to_owned(),
                    raw: format!("{bare}\n"),
                });
            } else if let Some(entry) = entries.last_mut() {
                entry.raw.push_str(bare);
                entry.raw.push('\n');
            } else if bare.starts_with([' ', '\t', '-']) && !bare.trim().is_empty() {
                return Err(unreadable());
            }
        }
        Err(unreadable())
    }

    pub fn fields(&self, file: &str, known: impl Fn(&str) -> bool) -> Result<Fields, Invalid> {
        let known = self.entries.iter().filter(|entry| known(&entry.key));
        let raw: String = known.map(|entry| entry.raw.as_str()).collect();
        read(file, &format!("---\n{raw}---\n"))
    }
}

fn closes_at(text: &str) -> Option<usize> {
    let marks = text.strip_prefix('\u{feff}').unwrap_or(text);
    let mut at = text.len() - marks.len();
    for (number, line) in marks.split_inclusive('\n').enumerate() {
        at += line.len();
        let closes = line.trim_end_matches(['\r', '\n']) == "---";
        match (number, closes) {
            (0, false) => return None,
            (0, true) | (_, false) => {}
            (_, true) => return Some(at),
        }
    }
    None
}

pub fn body_at(text: &str) -> usize {
    let Some(at) = closes_at(text) else {
        return 0;
    };
    let rest = &text[at..];
    at + (rest.len() - rest.trim_start_matches(['\r', '\n']).len())
}

pub(super) fn replaced(file: &str, text: &str, key: &str, value: &str) -> Result<String, Invalid> {
    let mut header = Header::split(file, text)?;
    let raw = format!("{key}: {value}\n");
    match header.entries.iter_mut().find(|entry| entry.key == key) {
        Some(entry) => entry.raw = raw,
        None => header.entries.insert(
            0,
            Entry {
                key: key.to_owned(),
                raw,
            },
        ),
    }
    let raw: String = header.entries.into_iter().map(|entry| entry.raw).collect();
    let rest = closes_at(text).map_or("", |at| &text[at..]);
    Ok(format!("---\n{raw}---\n{rest}"))
}

pub(super) fn read(file: &str, text: &str) -> Result<Fields, Invalid> {
    let read = parse_frontmatter(text).map_err(|why| match why {
        McpSkillError::InvalidSkillName => Invalid::field(file, "name", Why::Unreadable),
        McpSkillError::MissingFrontmatterField(field) => Invalid::field(file, field, Why::Missing),
        _ => Invalid::file(file, Why::Unreadable),
    })?;
    Ok(read.fields().clone())
}

pub(super) fn name_word(name: &str) -> String {
    const OTHERWISE_READ: [&str; 7] = ["true", "false", "null", "yes", "no", "on", "off"];
    let other = name.starts_with(|first: char| first.is_ascii_digit());
    if other || OTHERWISE_READ.contains(&name) {
        quoted(name)
    } else {
        name.to_owned()
    }
}

pub(super) fn kept_word_for_word(file: &str, raw: &str) -> String {
    let block = format!("|\n{}", block(raw));
    let text = format!("---\nname: agent\ndescription: agent\nkept: {block}---\n");
    let same = read(file, &text).is_ok_and(
        |fields| matches!(fields.get("kept"), Some(FrontmatterValue::String(kept)) if kept == raw),
    );
    if same {
        block
    } else {
        format!("{}\n", quoted(raw))
    }
}

pub(super) fn quoted(text: &str) -> String {
    let mut out = String::from("\"");
    for letter in text.chars() {
        match letter {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            other => out.push(other),
        }
    }
    out.push('"');
    out
}

fn block(raw: &str) -> String {
    let lines = raw.lines().map(|line| {
        if line.trim().is_empty() {
            "\n".to_owned()
        } else {
            format!("  {line}\n")
        }
    });
    lines.collect()
}
