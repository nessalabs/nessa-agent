use super::agent::{skill_lines, Runs};
use super::header::{quoted, replaced};
use super::{Agent, Files, Invalid, Kind, Skill, Why, SKILL_FILE};

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Says {
    pub description: Option<String>,
    pub runs: Option<Runs>,
}

pub fn saying(kind: Kind, files: Files, says: Says) -> Result<Files, Invalid> {
    let Says { description, runs } = says;
    if description.is_none() && runs.is_none() {
        return Ok(files);
    }
    let (said, ran) = match kind {
        Kind::Agent => {
            let agent = Agent::of(&files)?;
            (agent.description.clone(), agent.runs())
        }
        Kind::Skill if runs.is_some() => {
            return Err(Invalid::field(SKILL_FILE, "skills", Why::Unknown));
        }
        Kind::Skill => (Skill::of(&files)?.description, Runs::default()),
    };
    let main = kind.file();
    let mut text = files.get(main).unwrap_or_default().to_owned();
    if let Some(description) = description.filter(|description| *description != said) {
        let line = format!("description: {}\n", quoted(&description));
        text = replaced(&text, "description", Some(&line));
    }
    if let Some(runs) = runs {
        for (key, before, after) in [
            ("agent", ran.agent, runs.agent),
            ("model", ran.model, runs.model),
            ("effort", ran.effort, runs.effort),
        ] {
            if before != after {
                let line = after.map(|word| format!("{key}: {}\n", quoted(&word)));
                text = replaced(&text, key, line.as_deref());
            }
        }
        if ran.skills != runs.skills {
            text = replaced(&text, "skills", Some(&skill_lines(&runs.skills)));
        }
    }
    files.with(main, text)
}
