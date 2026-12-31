use std::sync::Arc;

use async_trait::async_trait;
use nessa_agent_domain::model_metadata::value_objects::EffortLevel;
use nessa_auth_ports::domain::{OrganizationId, PrincipalId};
use nessa_conversation::application::{
    AskedStart, AskedVersion, ChosenStart, ExactVersion, SavedStart, SavedStartProblem, SavedStarts,
};
use nessa_definitions::application::{Definitions, StartProblem};
use nessa_definitions::domain::{Exact, Name, Owner, SkillRef};
use nessa_types::agents::AgentId;

pub fn over(definitions: Arc<Definitions>) -> Arc<dyn SavedStarts> {
    Arc::new(OverDefinitions(definitions))
}

struct OverDefinitions(Arc<Definitions>);

pub fn owner_of(start: &SavedStart) -> Owner {
    Owner {
        organization: start.organization.clone(),
        person: start.person.clone(),
    }
}

fn version(exact: Exact) -> ExactVersion {
    ExactVersion {
        name: exact.name.as_str().into(),
        version: exact.version,
    }
}

pub fn exact(kept: &ExactVersion) -> Option<Exact> {
    let name = Name::new(&kept.name).ok()?;
    Some(Exact {
        name,
        version: kept.version,
    })
}

fn asked(one: &AskedVersion) -> Result<SkillRef, SavedStartProblem> {
    let name = Name::new(&one.name).map_err(|_| SavedStartProblem::NotFound)?;
    Ok(SkillRef {
        name,
        version: one.version,
    })
}

fn problem(why: StartProblem) -> SavedStartProblem {
    match why {
        StartProblem::NotFound => SavedStartProblem::NotFound,
        StartProblem::TooMuch => SavedStartProblem::NotUsable,
        StartProblem::Unavailable(why) => {
            tracing::warn!(%why, "a chat's saved agent or skills could not be read");
            SavedStartProblem::Unavailable
        }
    }
}

#[async_trait]
impl SavedStarts for OverDefinitions {
    async fn choose(
        &self,
        organization: &OrganizationId,
        person: &PrincipalId,
        wanted: &AskedStart,
    ) -> Result<ChosenStart, SavedStartProblem> {
        let owner = Owner {
            organization: organization.as_str().into(),
            person: person.as_str().into(),
        };
        let agent = wanted.agent.as_ref().map(asked).transpose()?;
        let skills = wanted
            .skills
            .iter()
            .map(asked)
            .collect::<Result<Vec<_>, _>>()?;
        let chosen = self.0.choose(&owner, agent.as_ref(), &skills).await;
        let chosen = chosen.map_err(problem)?;
        let not_usable = |_| SavedStartProblem::NotUsable;
        let (kept, settings) = chosen.agent.unzip();
        let mut start = ChosenStart {
            start: SavedStart {
                organization: owner.organization,
                person: owner.person,
                agent: kept.map(version),
                skills: chosen.skills.into_iter().map(version).collect(),
            },
            agent: None,
            model: None,
            effort: None,
        };
        if let Some(settings) = settings {
            let named = settings.agent.map(|agent| AgentId::parse(&agent).ok_or(()));
            start.agent = named.transpose().map_err(not_usable)?;
            start.model = settings.model;
            let effort = settings.effort.map(EffortLevel::new).transpose();
            start.effort = effort.map_err(|_| SavedStartProblem::NotUsable)?;
        }
        Ok(start)
    }

    async fn told(&self, start: &SavedStart) -> Result<String, SavedStartProblem> {
        let unread = SavedStartProblem::Unavailable;
        let agent = start.agent.as_ref().map(|agent| exact(agent).ok_or(unread));
        let agent = agent.transpose()?;
        let skills = start.skills.iter().map(|skill| exact(skill).ok_or(unread));
        let skills = skills.collect::<Result<Vec<_>, _>>()?;
        let told = self.0.told(&owner_of(start), agent.as_ref(), &skills).await;
        told.map_err(|why| match problem(why) {
            SavedStartProblem::NotFound => SavedStartProblem::Unavailable,
            other => other,
        })
    }
}

#[cfg(test)]
#[path = "../tests/unit/saved_starts.rs"]
mod tests;
