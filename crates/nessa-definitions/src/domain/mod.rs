mod agent;
mod convert;
mod files;
mod header;
mod identity;
mod skill;

pub use agent::{Agent, SkillRef, AGENT_FILE, MAX_SKILLS};
pub use convert::{convert, Converted, Fate, Format, Reported, MAX_FIELD_CHARACTERS, MAX_REPORTED};
pub use files::{Files, MAX_FILES, MAX_FILES_JSON_BYTES, MAX_PATH_BYTES};
pub use header::{Invalid, Why};
pub use identity::{DefinitionId, Exact, Kind, Name, Owner, MAX_NAME_BYTES};
pub use nessa_definitions_core::{Refusal, Versions, MAX_VERSIONS};
pub use skill::{Skill, SKILL_FILE};

pub const MAX_SKILL_DESCRIPTION_CHARACTERS: usize = 1_024;
pub const MAX_AGENT_DESCRIPTION_CHARACTERS: usize = 4_096;

pub fn described(id: &DefinitionId, files: &Files) -> Result<String, Invalid> {
    let (name, description) = match id.kind {
        Kind::Agent => {
            let agent = Agent::of(files)?;
            (agent.name, agent.description)
        }
        Kind::Skill => {
            let skill = Skill::of(files)?;
            (skill.name, skill.description)
        }
    };
    if name == id.name {
        Ok(description)
    } else {
        Err(Invalid::field(id.kind.file(), "name", Why::OtherName))
    }
}
