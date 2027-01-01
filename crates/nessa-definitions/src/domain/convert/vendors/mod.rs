mod claude;
mod codex;

use std::collections::BTreeMap;

use super::{Agent, Invalid, Reported};

type Reads = fn(&str) -> Result<(Agent, Vec<Reported>), Invalid>;
type Writes = fn(&Agent) -> Result<(String, Vec<Reported>), Invalid>;

#[derive(Clone, Copy, Debug)]
pub struct AgentFiles {
    pub ending: &'static str,
    pub in_subfolders: bool,
}

pub struct Tool {
    pub(super) name: &'static str,
    pub(super) file: &'static str,
    pub(super) read: Reads,
    pub(super) write: Writes,
    pub(super) is_its_model: fn(&str) -> bool,
    pub(super) agents: AgentFiles,
}

impl Tool {
    pub fn name(&self) -> &'static str {
        self.name
    }

    pub fn agents(&self) -> AgentFiles {
        self.agents
    }
}

pub const TOOLS: [&Tool; 2] = [&claude::TOOL, &codex::TOOL];

pub fn named(name: &str) -> Option<&'static Tool> {
    TOOLS.into_iter().find(|tool| tool.name == name)
}

fn kept(tool: &'static str, aside: String) -> BTreeMap<&'static str, String> {
    let there = !aside.is_empty();
    there.then_some((tool, aside)).into_iter().collect()
}
