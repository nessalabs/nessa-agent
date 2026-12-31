use nessa_agent_domain::mcp_skills::{parse_frontmatter, McpSkillError, SKILL_FILE_NAME};

use super::{Files, Invalid, Name, Why, MAX_SKILL_DESCRIPTION_CHARACTERS};

pub const SKILL_FILE: &str = SKILL_FILE_NAME;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Skill {
    pub name: Name,
    pub description: String,
}

impl Skill {
    pub fn of(files: &Files) -> Result<Self, Invalid> {
        let text = files.get(SKILL_FILE);
        let text = text.ok_or_else(|| Invalid::file(SKILL_FILE, Why::Missing))?;
        let header = parse_frontmatter(text).map_err(|why| match why {
            McpSkillError::InvalidSkillName => Invalid::field(SKILL_FILE, "name", Why::Unreadable),
            McpSkillError::MissingFrontmatterField(field) => {
                Invalid::field(SKILL_FILE, field, Why::Missing)
            }
            _ => Invalid::file(SKILL_FILE, Why::Unreadable),
        })?;
        Ok(Self {
            name: header.name().clone(),
            description: described(
                SKILL_FILE,
                header.description(),
                MAX_SKILL_DESCRIPTION_CHARACTERS,
            )?,
        })
    }
}

pub(super) fn described(file: &str, description: &str, most: usize) -> Result<String, Invalid> {
    let description = description.trim();
    if description.chars().count() > most {
        return Err(Invalid::field(file, "description", Why::TooLarge));
    }
    if description.contains('\0') {
        return Err(Invalid::field(file, "description", Why::Unreadable));
    }
    Ok(description.to_owned())
}
