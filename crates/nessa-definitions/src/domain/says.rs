use super::agent::Runs;
use super::header::{quoted, replaced};
use super::{Agent, Files, Invalid, Kind, Why, AGENT_FILE, SKILL_FILE};

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Says {
    pub description: Option<String>,
    pub runs: Option<Runs>,
}

pub fn saying(kind: Kind, files: Files, says: Says) -> Result<Files, Invalid> {
    match (kind, says) {
        (
            _,
            Says {
                description: None,
                runs: None,
            },
        ) => Ok(files),
        (Kind::Skill, Says { runs: Some(_), .. }) => {
            Err(Invalid::field(SKILL_FILE, "skills", Why::Unknown))
        }
        (
            Kind::Skill,
            Says {
                description: Some(description),
                runs: None,
            },
        ) => {
            let text = files.get(SKILL_FILE);
            let text = text.ok_or_else(|| Invalid::file(SKILL_FILE, Why::Missing))?;
            let text = replaced(SKILL_FILE, text, "description", &quoted(&description))?;
            files.with(SKILL_FILE, text)
        }
        (Kind::Agent, Says { description, runs }) => {
            let mut agent = Agent::of(&files)?;
            if let Some(description) = description {
                agent.description = description;
            }
            if let Some(runs) = runs {
                agent.agent = runs.agent;
                agent.model = runs.model;
                agent.effort = runs.effort;
                agent.skills = runs.skills;
            }
            files.with(AGENT_FILE, agent.written())
        }
    }
}
