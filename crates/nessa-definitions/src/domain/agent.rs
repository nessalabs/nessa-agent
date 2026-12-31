use std::fmt::Write as _;

use nessa_agent_domain::mcp_skills::FrontmatterValue;

use super::header::{kept_word_for_word, name_word, quoted, Fields, Header};
use super::skill::described;
use super::{Files, Invalid, Name, Why, MAX_AGENT_DESCRIPTION_CHARACTERS, MAX_VERSIONS};

pub const AGENT_FILE: &str = "AGENT.md";
const MAX_SKILLS: usize = 32;
const MAX_WORD_BYTES: usize = 256;
const KEPT_ASIDE: [&str; 2] = ["x-claude", "x-codex"];
const FIELDS: [&str; 6] = ["name", "description", "agent", "model", "effort", "skills"];

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SkillRef {
    pub name: Name,
    pub version: Option<u32>,
}

impl SkillRef {
    pub fn read(text: &str) -> Option<Self> {
        let (name, version) = match text.split_once('@') {
            Some((name, version)) => {
                let version = version.parse().ok()?;
                (1..=MAX_VERSIONS).contains(&version).then_some(())?;
                (name, Some(version))
            }
            None => (text, None),
        };
        Some(Self {
            name: Name::new(name).ok()?,
            version,
        })
    }

    pub fn written(&self) -> String {
        match self.version {
            Some(version) => format!("{}@{version}", self.name.as_str()),
            None => self.name.as_str().to_owned(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Agent {
    pub name: Name,
    pub description: String,
    pub agent: Option<String>,
    pub model: Option<String>,
    pub effort: Option<String>,
    pub skills: Vec<SkillRef>,
    pub claude: Option<String>,
    pub codex: Option<String>,
    pub instructions: String,
}

impl Agent {
    pub fn of(files: &Files) -> Result<Self, Invalid> {
        let text = files.get(AGENT_FILE);
        let text = text.ok_or_else(|| Invalid::file(AGENT_FILE, Why::Missing))?;
        if let Some((other, _)) = files.iter().find(|(path, _)| *path != AGENT_FILE) {
            return Err(Invalid::file(other, Why::Unknown));
        }
        Self::read(text)
    }

    pub fn read(text: &str) -> Result<Self, Invalid> {
        let header = Header::split(AGENT_FILE, text)?;
        for entry in &header.entries {
            let key = entry.key.as_str();
            if !FIELDS.contains(&key) && !KEPT_ASIDE.contains(&key) {
                return Err(Invalid::field(AGENT_FILE, key, Why::Unknown));
            }
        }
        let fields = header.fields(AGENT_FILE, |_| true)?;
        Ok(Self {
            name: name(AGENT_FILE, &fields)?,
            description: description(AGENT_FILE, &fields)?,
            agent: word(AGENT_FILE, &fields, "agent")?,
            model: word(AGENT_FILE, &fields, "model")?,
            effort: word(AGENT_FILE, &fields, "effort")?,
            skills: skills(AGENT_FILE, &fields)?,
            claude: aside(&fields, "x-claude")?,
            codex: aside(&fields, "x-codex")?,
            instructions: header.body,
        })
    }

    pub fn written(&self) -> String {
        let mut out = String::from("---\n");
        let mut line = |key: &str, value: &str| {
            let _ = writeln!(out, "{key}: {value}");
        };
        line("name", &name_word(self.name.as_str()));
        line("description", &quoted(&self.description));
        for (key, value) in [
            ("agent", &self.agent),
            ("model", &self.model),
            ("effort", &self.effort),
        ] {
            if let Some(value) = value {
                line(key, &quoted(value));
            }
        }
        if !self.skills.is_empty() {
            line("skills", "");
            for skill in &self.skills {
                let _ = writeln!(out, "  - {}", name_word(&skill.written()));
            }
        }
        for (key, kept) in [("x-claude", &self.claude), ("x-codex", &self.codex)] {
            if let Some(kept) = kept {
                let _ = write!(out, "{key}: {}", kept_word_for_word(AGENT_FILE, kept));
            }
        }
        out.push_str("---\n\n");
        out.push_str(&self.instructions);
        out
    }
}

pub(super) fn name(file: &str, fields: &Fields) -> Result<Name, Invalid> {
    match fields.get("name") {
        Some(FrontmatterValue::String(name)) => {
            Name::new(name).map_err(|_| Invalid::field(file, "name", Why::Unreadable))
        }
        _ => Err(Invalid::field(file, "name", Why::Missing)),
    }
}

pub(super) fn description(file: &str, fields: &Fields) -> Result<String, Invalid> {
    match fields.get("description") {
        Some(FrontmatterValue::String(description)) => {
            described(file, description, MAX_AGENT_DESCRIPTION_CHARACTERS)
        }
        _ => Err(Invalid::field(file, "description", Why::Missing)),
    }
}

pub(super) fn word(file: &str, fields: &Fields, key: &str) -> Result<Option<String>, Invalid> {
    match fields.get(key) {
        None | Some(FrontmatterValue::Null) => Ok(None),
        Some(FrontmatterValue::String(word))
            if (1..=MAX_WORD_BYTES).contains(&word.len())
                && !word
                    .chars()
                    .any(|letter| letter.is_whitespace() || letter.is_control()) =>
        {
            Ok(Some(word.clone()))
        }
        Some(_) => Err(Invalid::field(file, key, Why::Unreadable)),
    }
}

pub(super) fn skills(file: &str, fields: &Fields) -> Result<Vec<SkillRef>, Invalid> {
    let unreadable = || Invalid::field(file, "skills", Why::Unreadable);
    let named: Vec<&str> = match fields.get("skills") {
        None | Some(FrontmatterValue::Null) => Vec::new(),
        Some(FrontmatterValue::String(names)) => names.split(',').map(str::trim).collect(),
        Some(FrontmatterValue::Sequence(names)) => names
            .iter()
            .map(|name| match name {
                FrontmatterValue::String(name) => Ok(name.as_str()),
                _ => Err(unreadable()),
            })
            .collect::<Result<_, _>>()?,
        Some(_) => return Err(unreadable()),
    };
    if named.len() > MAX_SKILLS {
        return Err(Invalid::field(file, "skills", Why::TooMany));
    }
    let mut skills: Vec<SkillRef> = Vec::new();
    for named in named {
        let skill = SkillRef::read(named).ok_or_else(unreadable)?;
        if skills.iter().any(|kept| kept.name == skill.name) {
            return Err(Invalid::field(file, "skills", Why::Twice));
        }
        skills.push(skill);
    }
    Ok(skills)
}

fn aside(fields: &Fields, key: &str) -> Result<Option<String>, Invalid> {
    match fields.get(key) {
        None | Some(FrontmatterValue::Null) => Ok(None),
        Some(FrontmatterValue::String(kept)) => Ok(Some(kept.clone())),
        Some(_) => Err(Invalid::field(AGENT_FILE, key, Why::Unreadable)),
    }
}
