use std::sync::{Arc, Mutex};

use nessa_catalog::application::CatalogSnapshot;
use nessa_contract_machines::methods::{
    AgentsApplyLaunchSources, AgentsCheckRuntimes, AgentsList, AgentsListDetails,
    AgentsListRuntimes, AgentsSetEnabled, AgentsSetExecutablePath, AgentsSetLaunchSource,
    AgentsSetNativeHooks, AgentsUpdateRuntimes,
};
use nessa_contract_machines::shapes::AgentsListResult;
use nessa_gateway_frame::testing::{ask, owner, person, Happened, Said};
use nessa_gateway_frame::Handle;
use nessa_gateway_machines::agent_programs::{AgentsListing, ShownAgents};
use nessa_gateway_machines::agents::application::{
    AgentProbe, AgentProbeEvidence, AgentReadinessCache, CallerKindSource,
};
use nessa_gateway_machines::agents::infrastructure::LaunchSourcePreferences;
use nessa_gateway_machines::{AgentProgramsArea, AgentProgramsParts};
use nessa_product_values::Method;
use nessa_types::agents::AgentId;
use serde_json::{json, Value};

mod choices;
mod restarts;
mod runtimes;

struct AnAgent;

impl CallerKindSource for AnAgent {
    fn caller_kind(&self, _: &str) -> &'static str {
        "agent"
    }
}

struct Unlistable;

impl AgentsListing for Unlistable {
    fn list(&self, _: &CatalogSnapshot) -> Result<AgentsListResult, String> {
        Err("no model".into())
    }
}

struct NoAgents;

impl AgentProbe for NoAgents {
    fn evidence(&self, _: AgentId) -> Option<AgentProbeEvidence> {
        None
    }
}

fn parts() -> AgentProgramsParts {
    AgentProgramsParts {
        shown: ShownAgents::default(),
        readiness: Arc::new(AgentReadinessCache::new(Arc::new(NoAgents))),
        standard_sign_ins: None,
        enablements: None,
        updates: None,
        restart: None,
        caller_kinds: Arc::new(AnAgent),
    }
}

async fn call<M: Method>(area: &AgentProgramsArea, params: Value) -> Result<Value, Said>
where
    AgentProgramsArea: Handle<M>,
{
    ask::<M>(area, &owner(person("p1", "o1")), params).await
}

fn nothing(code: &'static str) -> Result<Value, Said> {
    Err((Happened::Nothing, code, None))
}

fn unknown(code: &'static str) -> Result<Value, Said> {
    Err((Happened::Unknown, code, None))
}

fn catalog() -> AgentsListResult {
    serde_json::from_value(json!({
        "items": [], "defaultAgent": "claude",
        "nativeHooks": { "claude": "off", "codex": "off" },
        "catalog": {"revision": 1, "source": "baseline", "overrideState": "none"},
        "snapshotId": 1, "gatewayEpoch": "0123456789abcdef0123456789abcdef",
        "launchSources": [], "runtimes": []
    }))
    .unwrap()
}
