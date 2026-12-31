use std::fmt::Write as _;

use super::ports::StoreProblem;
use super::service::Definitions;
use crate::domain::{
    part, Agent, DefinitionId, Exact, Kind, Name, Owner, Part, Skill, SkillRef, MAX_SKILLS,
};

pub const MAX_TOLD_BYTES: usize = 96 * 1024;
pub const MAX_LOADED_BYTES: usize = 40_000;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Chosen {
    pub agent: Option<(Exact, Agent)>,
    pub skills: Vec<Exact>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum StartProblem {
    NotFound,
    TooMuch,
    Unavailable(String),
}

impl From<StoreProblem> for StartProblem {
    fn from(StoreProblem(why): StoreProblem) -> Self {
        Self::Unavailable(why)
    }
}

fn damaged() -> StartProblem {
    StartProblem::Unavailable("a kept agent or skill can't be read".into())
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Loaded {
    File { part: Part, others: Vec<String> },
    NoSuchFile(Vec<String>),
    NoSuchPlace,
}

fn id(kind: Kind, name: &Name) -> DefinitionId {
    DefinitionId {
        kind,
        name: name.clone(),
    }
}

impl Definitions {
    async fn exact(
        &self,
        owner: &Owner,
        kind: Kind,
        asked: &SkillRef,
    ) -> Result<Exact, StartProblem> {
        let kept = self.store().one(owner, &id(kind, &asked.name)).await?;
        let kept = kept.filter(|kept| !kept.versions.archived());
        let versions = kept.ok_or(StartProblem::NotFound)?.versions;
        let version = asked.version.unwrap_or_else(|| versions.in_use());
        if !versions.has(version) {
            return Err(StartProblem::NotFound);
        }
        Ok(Exact {
            name: asked.name.clone(),
            version,
        })
    }

    async fn agent(&self, owner: &Owner, agent: &Exact) -> Result<Agent, StartProblem> {
        let id = id(Kind::Agent, &agent.name);
        let kept = self.store().version(owner, &id, agent.version).await?;
        let files = kept.ok_or_else(damaged)?.files;
        Agent::of(&files).map_err(|_| damaged())
    }

    pub async fn choose(
        &self,
        owner: &Owner,
        agent: Option<&SkillRef>,
        skills: &[SkillRef],
    ) -> Result<Chosen, StartProblem> {
        let agent = match agent {
            None => None,
            Some(asked) => {
                let exact = self.exact(owner, Kind::Agent, asked).await?;
                let agent = self.agent(owner, &exact).await?;
                Some((exact, agent))
            }
        };
        let its_own = agent.iter().flat_map(|(_, agent)| &agent.skills);
        let its_own = its_own.filter(|its| skills.iter().all(|asked| asked.name != its.name));
        let mut chosen = Vec::new();
        for asked in its_own.chain(skills) {
            if chosen.len() == MAX_SKILLS {
                return Err(StartProblem::TooMuch);
            }
            chosen.push(self.exact(owner, Kind::Skill, asked).await?);
        }
        Ok(Chosen {
            agent,
            skills: chosen,
        })
    }

    pub async fn told(
        &self,
        owner: &Owner,
        agent: Option<&Exact>,
        skills: &[Exact],
    ) -> Result<String, StartProblem> {
        let mut told = match agent {
            Some(agent) => self
                .agent(owner, agent)
                .await?
                .instructions
                .trim()
                .to_owned(),
            None => String::new(),
        };
        if !skills.is_empty() {
            if !told.is_empty() {
                told.push_str("\n\n");
            }
            told.push_str(
                "Skills are written instructions for one kind of task. When a task matches one of \
                 these, read it with the Nessa load_skill tool before you start, and work the way \
                 it says:\n",
            );
        }
        for skill in skills {
            let id = id(Kind::Skill, &skill.name);
            let kept = self.store().version(owner, &id, skill.version).await?;
            let files = kept.ok_or_else(damaged)?.files;
            let description = Skill::of(&files).map_err(|_| damaged())?.description;
            let words: Vec<_> = description.split_whitespace().collect();
            let _ = writeln!(told, "- {}: {}", skill.name.as_str(), words.join(" "));
        }
        if told.len() > MAX_TOLD_BYTES {
            return Err(StartProblem::TooMuch);
        }
        Ok(told)
    }

    pub async fn load(
        &self,
        owner: &Owner,
        skill: &Exact,
        path: &str,
        from: usize,
    ) -> Result<Loaded, StartProblem> {
        let id = id(Kind::Skill, &skill.name);
        let kept = self.store().version(owner, &id, skill.version).await?;
        let files = kept.ok_or_else(damaged)?.files;
        let others = files
            .iter()
            .map(|(other, _)| other)
            .filter(|other| *other != path);
        let others = others.map(str::to_owned).collect();
        Ok(match files.get(path) {
            Some(text) => match part(text, from, MAX_LOADED_BYTES) {
                Some(part) => Loaded::File { part, others },
                None => Loaded::NoSuchPlace,
            },
            None => Loaded::NoSuchFile(others),
        })
    }
}
