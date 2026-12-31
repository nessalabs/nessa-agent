use nessa_agent_domain::mcp_skills::{SkillName, MAX_SKILL_NAME_BYTES};

use super::{AGENT_FILE, SKILL_FILE};

pub const MAX_NAME_BYTES: usize = MAX_SKILL_NAME_BYTES;

pub type Name = SkillName;

#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Owner {
    pub organization: String,
    pub person: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Kind {
    Agent,
    Skill,
}

impl Kind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Agent => "agent",
            Self::Skill => "skill",
        }
    }

    pub fn read(kind: &str) -> Option<Self> {
        match kind {
            "agent" => Some(Self::Agent),
            "skill" => Some(Self::Skill),
            _ => None,
        }
    }

    pub fn file(self) -> &'static str {
        match self {
            Self::Agent => AGENT_FILE,
            Self::Skill => SKILL_FILE,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct DefinitionId {
    pub kind: Kind,
    pub name: Name,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Exact {
    pub name: Name,
    pub version: u32,
}
