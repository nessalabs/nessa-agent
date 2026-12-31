use std::collections::HashSet;

use async_trait::async_trait;
use nessa_agent_domain::model_metadata::value_objects::EffortLevel;
use nessa_auth_ports::domain::{OrganizationId, PrincipalId};
use nessa_types::agents::AgentId;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AskedVersion {
    pub name: String,
    pub version: Option<u32>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AskedStart {
    pub agent: Option<AskedVersion>,
    pub skills: Vec<AskedVersion>,
}

impl AskedVersion {
    pub fn new(name: String, version: Option<u64>) -> Option<Self> {
        let version = version.map(u32::try_from).transpose().ok()?;
        (version != Some(0)).then_some(Self { name, version })
    }
}

impl AskedStart {
    pub fn new(agent: Option<AskedVersion>, skills: Vec<AskedVersion>) -> Option<Self> {
        let names: HashSet<&str> = skills.iter().map(|skill| skill.name.as_str()).collect();
        let nothing = agent.is_none() && skills.is_empty();
        if nothing || names.len() < skills.len() {
            return None;
        }
        Some(Self { agent, skills })
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ExactVersion {
    pub name: String,
    pub version: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SavedStart {
    pub organization: String,
    pub person: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub agent: Option<ExactVersion>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub skills: Vec<ExactVersion>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChosenStart {
    pub start: SavedStart,
    pub agent: Option<AgentId>,
    pub model: Option<String>,
    pub effort: Option<EffortLevel>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ToldStart {
    pub start: SavedStart,
    pub text: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SavedStartProblem {
    NotFound,
    NotUsable,
    Unavailable,
}

#[async_trait]
pub trait SavedStarts: Send + Sync {
    async fn choose(
        &self,
        organization: &OrganizationId,
        person: &PrincipalId,
        asked: &AskedStart,
    ) -> Result<ChosenStart, SavedStartProblem>;

    async fn told(&self, start: &SavedStart) -> Result<String, SavedStartProblem>;
}
