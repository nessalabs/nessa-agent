mod claude;
mod codex;

use super::{Agent, Invalid, Name, Why, AGENT_FILE};

pub const MAX_REPORTED: usize = 64;
pub const MAX_FIELD_CHARACTERS: usize = 64;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Format {
    Nessa,
    Claude,
    Codex,
}

impl Format {
    pub fn file(self) -> &'static str {
        match self {
            Self::Nessa => AGENT_FILE,
            Self::Claude => claude::FILE,
            Self::Codex => codex::FILE,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fate {
    Same,
    Changed,
    KeptAside,
    Dropped,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Reported {
    pub field: String,
    pub fate: Fate,
}

impl Reported {
    fn new(field: &str, fate: Fate) -> Self {
        Self {
            field: field.into(),
            fate,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Converted {
    pub text: String,
    pub report: Vec<Reported>,
}

pub fn convert(text: &str, from: Format, to: Format) -> Result<Converted, Invalid> {
    let (agent, mut report) = match from {
        Format::Nessa => (Agent::read(text)?, Vec::new()),
        Format::Claude => claude::read(text)?,
        Format::Codex => codex::read(text)?,
    };
    let (text, written) = match to {
        Format::Nessa => (written(&agent)?, Vec::new()),
        Format::Claude => claude::write(&agent)?,
        Format::Codex => codex::write(&agent)?,
    };
    for told in &mut report {
        if told.fate == Fate::KeptAside && to != Format::Nessa {
            told.fate = if to == from {
                Fate::Same
            } else {
                Fate::Dropped
            };
        }
    }
    for told in written {
        match report.iter_mut().find(|known| known.field == told.field) {
            Some(known) if told.fate != Fate::Same => known.fate = told.fate,
            Some(_) => {}
            None if from == Format::Nessa => report.push(told),
            None => {}
        }
    }
    let long = |told: &&Reported| told.field.chars().count() > MAX_FIELD_CHARACTERS;
    if let Some(told) = report.iter().find(long) {
        return Err(Invalid::field(from.file(), &told.field, Why::TooLarge));
    }
    if report.len() > MAX_REPORTED {
        return Err(Invalid::file(from.file(), Why::TooMany));
    }
    Ok(Converted { text, report })
}

fn written(agent: &Agent) -> Result<String, Invalid> {
    let text = agent.written();
    if Agent::read(&text)? == *agent {
        Ok(text)
    } else {
        Err(Invalid::file(AGENT_FILE, Why::Unreadable))
    }
}

fn runs_on(agent: &Agent, tool: &str) -> bool {
    agent.agent.as_deref().is_none_or(|named| named == tool)
}

fn plain_name(name: &str) -> Option<Name> {
    let mut plain = String::new();
    for letter in name.trim().chars() {
        if letter.is_ascii_alphanumeric() {
            plain.push(letter.to_ascii_lowercase());
        } else if !plain.is_empty() && !plain.ends_with('-') {
            plain.push('-');
        }
    }
    Name::new(plain.trim_end_matches('-')).ok()
}
