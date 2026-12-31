mod vendors;

pub(super) use vendors::{named as tool, TOOLS};
pub use vendors::{AgentFiles, Tool};

use super::agent::aside_key;
use super::{Agent, Invalid, Name, Why, AGENT_FILE};

const NESSA: &str = "nessa";
pub const MAX_REPORTED: usize = 64;
pub const MAX_FIELD_CHARACTERS: usize = 64;

#[derive(Clone, Copy)]
pub enum Format {
    Nessa,
    Tool(&'static Tool),
}

impl Format {
    pub fn file(self) -> &'static str {
        match self {
            Self::Nessa => AGENT_FILE,
            Self::Tool(tool) => tool.file,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Nessa => NESSA,
            Self::Tool(tool) => tool.name,
        }
    }

    pub fn named(name: &str) -> Option<Self> {
        if name == NESSA {
            return Some(Self::Nessa);
        }
        vendors::named(name).map(Self::Tool)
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
        Format::Tool(tool) => (tool.read)(text)?,
    };
    if from.as_str() == to.as_str() {
        if matches!(from, Format::Nessa) {
            report = nessa_fields(&agent);
        }
        for told in &mut report {
            told.fate = Fate::Same;
        }
        return Ok(Converted {
            text: text.to_owned(),
            report: fitting(from, report)?,
        });
    }
    let (text, written) = match to {
        Format::Nessa => (written(&agent)?, Vec::new()),
        Format::Tool(tool) => (tool.write)(&agent)?,
    };
    for told in &mut report {
        if told.fate == Fate::KeptAside && matches!(to, Format::Tool(_)) {
            told.fate = Fate::Dropped;
        }
    }
    for told in written {
        match report.iter_mut().find(|known| known.field == told.field) {
            Some(known) if told.fate != Fate::Same => known.fate = told.fate,
            Some(_) => {}
            None if matches!(from, Format::Nessa) => report.push(told),
            None => {}
        }
    }
    Ok(Converted {
        text,
        report: fitting(from, report)?,
    })
}

fn fitting(from: Format, report: Vec<Reported>) -> Result<Vec<Reported>, Invalid> {
    let long = |told: &&Reported| told.field.chars().count() > MAX_FIELD_CHARACTERS;
    if let Some(told) = report.iter().find(long) {
        return Err(Invalid::field(from.file(), &told.field, Why::TooLarge));
    }
    if report.len() > MAX_REPORTED {
        return Err(Invalid::file(from.file(), Why::TooMany));
    }
    Ok(report)
}

fn nessa_fields(agent: &Agent) -> Vec<Reported> {
    let fields = [
        ("name", true),
        ("description", true),
        ("agent", agent.agent.is_some()),
        ("model", agent.model.is_some()),
        ("effort", agent.effort.is_some()),
        ("skills", !agent.skills.is_empty()),
    ];
    let there = fields.into_iter().filter(|(_, there)| *there);
    let there = there.map(|(field, _)| field.to_owned());
    let asides = agent.aside.keys().map(|tool| aside_key(tool));
    let all = there.chain(asides).chain(["instructions".to_owned()]);
    all.map(|field| Reported::new(&field, Fate::Same)).collect()
}

fn written(agent: &Agent) -> Result<String, Invalid> {
    let text = agent.written();
    if Agent::read(&text)? == *agent {
        Ok(text)
    } else {
        Err(Invalid::file(AGENT_FILE, Why::Unreadable))
    }
}

fn asides<'a>(agent: &'a Agent, tool: &'a Tool) -> impl Iterator<Item = Reported> + 'a {
    agent.aside.keys().map(|kept| {
        let its_own = *kept == tool.name;
        let fate = if its_own { Fate::Same } else { Fate::Dropped };
        Reported::new(&aside_key(kept), fate)
    })
}

fn runs_on(agent: &Agent, tool: &Tool) -> bool {
    agent
        .agent
        .as_deref()
        .is_none_or(|named| named == tool.name)
}

fn takes_model(agent: &Agent, tool: &Tool) -> bool {
    agent.agent.is_some() || agent.model.as_deref().is_some_and(tool.is_its_model)
}

pub(super) fn plain_name(name: &str) -> Option<Name> {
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
