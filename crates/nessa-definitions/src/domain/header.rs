use std::collections::BTreeMap;

use nessa_agent_domain::mcp_skills::{
    frontmatter_end, parse_frontmatter, FrontmatterValue, McpSkillError,
};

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
        let end = frontmatter_end(text).ok_or_else(unreadable)?;
        let mut entries: Vec<Entry> = Vec::new();
        for line in inner_lines(&text[..end]) {
            let bare = line.trim_end_matches(['\r', '\n']);
            if let Some(key) = key_of(bare) {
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
        let body = text[end..].replace("\r\n", "\n");
        Ok(Self {
            entries,
            body: body.trim_start_matches('\n').to_owned(),
        })
    }

    pub fn fields(&self, file: &str, known: impl Fn(&str) -> bool) -> Result<Fields, Invalid> {
        let known = self.entries.iter().filter(|entry| known(&entry.key));
        let raw: String = known.map(|entry| entry.raw.as_str()).collect();
        read(file, &format!("---\n{raw}---\n"))
    }
}

fn inner_lines(header: &str) -> impl Iterator<Item = &str> {
    let lines: Vec<&str> = header.split_inclusive('\n').skip(1).collect();
    let inner = lines.len().saturating_sub(1);
    lines.into_iter().take(inner)
}

fn key_of(line: &str) -> Option<&str> {
    let first = line.chars().next()?;
    let begins = !first.is_whitespace() && first != '#' && first != '-';
    begins.then(|| {
        let key = line.split(':').next().unwrap_or_default().trim();
        key.trim_matches(|quote| quote == '"' || quote == '\'')
    })
}

pub fn body_at(text: &str) -> usize {
    let Some(at) = frontmatter_end(text) else {
        return 0;
    };
    let rest = &text[at..];
    at + (rest.len() - rest.trim_start_matches(['\r', '\n']).len())
}

pub(super) fn replaced(text: &str, key: &str, lines: Option<&str>) -> String {
    let end = frontmatter_end(text).unwrap_or_default();
    let first = text[..end].find('\n').map_or(end, |at| at + 1);
    let mut at = first;
    let mut span = None;
    for line in inner_lines(&text[..end]) {
        let bare = line.trim_end_matches(['\r', '\n']);
        let next = at + line.len();
        match (key_of(bare), &mut span) {
            (Some(found), None) if found == key => span = Some(at..next),
            (Some(_), Some(_)) => break,
            (None, Some(span)) if !bare.trim().is_empty() && !bare.starts_with('#') => {
                span.end = next;
            }
            _ => {}
        }
        at = next;
    }
    let span = span.unwrap_or(at..at);
    let lines = lines.unwrap_or_default();
    let lines = if text[..first].ends_with("\r\n") {
        lines.replace('\n', "\r\n")
    } else {
        lines.to_owned()
    };
    format!("{}{lines}{}", &text[..span.start], &text[span.end..])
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
