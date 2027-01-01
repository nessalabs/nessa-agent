use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;

use nessa_agent_domain::mcp_skills::FrontmatterValue;

use super::convert::tool;
use super::header::{kept_word_for_word, name_word, quoted, Fields, Header};
use super::skill::described;
use super::{Files, Invalid, Name, Why, MAX_AGENT_DESCRIPTION_CHARACTERS, MAX_VERSIONS};

pub const AGENT_FILE: &str = "AGENT.md";
pub const MAX_SKILLS: usize = 32;
const MAX_WORD_BYTES: usize = 256;
const KEPT_ASIDE: &str = "x-";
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

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Runs {
    pub agent: Option<String>,
    pub model: Option<String>,
    pub effort: Option<String>,
    pub skills: Vec<SkillRef>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Agent {
    pub name: Name,
    pub description: String,
    pub agent: Option<String>,
    pub model: Option<String>,
    pub effort: Option<String>,
    pub skills: Vec<SkillRef>,
    pub aside: BTreeMap<&'static str, String>,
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
        let mut kept_for = BTreeSet::new();
        for entry in &header.entries {
            let key = entry.key.as_str();
            if let Some(tool) = key.strip_prefix(KEPT_ASIDE).and_then(tool) {
                kept_for.insert(tool.name());
            } else if !FIELDS.contains(&key) {
                return Err(Invalid::field(AGENT_FILE, key, Why::Unknown));
            }
        }
        let fields = header.fields(AGENT_FILE, |_| true)?;
        let mut asides = BTreeMap::new();
        for tool in kept_for {
            if let Some(kept) = aside(&fields, &aside_key(tool))? {
                asides.insert(tool, kept);
            }
        }
        Ok(Self {
            name: name(AGENT_FILE, &fields)?,
            description: description(AGENT_FILE, &fields)?,
            agent: word(AGENT_FILE, &fields, "agent")?,
            model: word(AGENT_FILE, &fields, "model")?,
            effort: word(AGENT_FILE, &fields, "effort")?,
            skills: skills(AGENT_FILE, &fields)?,
            aside: asides,
            instructions: header.body,
        })
    }

    pub fn runs(self) -> Runs {
        Runs {
            agent: self.agent,
            model: self.model,
            effort: self.effort,
            skills: self.skills,
        }
    }

    pub(super) fn aside_for(&self, tool: &str) -> &str {
        self.aside.get(tool).map_or("", String::as_str)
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
        out.push_str(&skill_lines(&self.skills));
        for (tool, kept) in &self.aside {
            let kept = kept_word_for_word(AGENT_FILE, kept);
            let _ = write!(out, "{}: {kept}", aside_key(tool));
        }
        out.push_str("---\n\n");
        out.push_str(&self.instructions);
        out
    }
}

pub(super) fn skill_lines(skills: &[SkillRef]) -> String {
    if skills.is_empty() {
        return String::new();
    }
    let lines = skills
        .iter()
        .map(|skill| format!("  - {}\n", name_word(&skill.written())));
    format!("skills:\n{}", lines.collect::<String>())
}

pub(super) fn aside_key(tool: &str) -> String {
    format!("{KEPT_ASIDE}{tool}")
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
