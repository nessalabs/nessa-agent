use bytes::Bytes;
use keel_rt::NodeOutcome;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use nessa_workflows::{
    application::{StepProblem, StepStanding},
    domain::route::{Ended, Way},
};

const MOST_REASON_BYTES: usize = 360;

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
enum Kept {
    Next(Gave),
    Yes(Gave),
    No(Gave),
    PassedBy,
}

#[derive(Serialize, Deserialize)]
struct Gave {
    tries: u32,
    value: Value,
}

pub fn ran(way: Way, value: Value, tries: u32) -> Result<NodeOutcome, StepProblem> {
    let gave = Gave { tries, value };
    keep(&match way {
        Way::Next => Kept::Next(gave),
        Way::Yes => Kept::Yes(gave),
        Way::No => Kept::No(gave),
    })
}

pub fn passed_by() -> Result<NodeOutcome, StepProblem> {
    keep(&Kept::PassedBy)
}

fn keep(kept: &Kept) -> Result<NodeOutcome, StepProblem> {
    let bytes = serde_json::to_vec(kept).map_err(|_| StepProblem::NotJson)?;
    serde_json::from_slice::<Kept>(&bytes).map_err(|_| StepProblem::NotJson)?;
    Ok(NodeOutcome::Succeeded(Bytes::from(bytes)))
}

pub fn standing(output: &Bytes) -> StepStanding {
    let (way, gave) = match serde_json::from_slice(output) {
        Ok(Kept::Next(gave)) => (Way::Next, gave),
        Ok(Kept::Yes(gave)) => (Way::Yes, gave),
        Ok(Kept::No(gave)) => (Way::No, gave),
        Ok(Kept::PassedBy) => return StepStanding::PassedBy,
        Err(problem) => return StepStanding::Failed(StepProblem::Broken(problem.to_string())),
    };
    let Gave { tries, value: gave } = gave;
    StepStanding::Ran { way, gave, tries }
}

pub fn ended(output: &Bytes) -> Result<Ended, StepProblem> {
    match standing(output) {
        StepStanding::Ran { way, .. } => Ok(Ended::Took(way)),
        StepStanding::PassedBy => Ok(Ended::PassedBy),
        StepStanding::Failed(problem) => Err(problem),
        _ => Err(StepProblem::Broken("an earlier step can't be read".into())),
    }
}

pub fn failed(problem: StepProblem) -> NodeOutcome {
    let (code, why) = match problem {
        StepProblem::ScriptThrew(why) => ("script_threw", why),
        StepProblem::ScriptTooSlow => ("script_too_slow", String::new()),
        StepProblem::ScriptTooBig => ("script_too_big", String::new()),
        StepProblem::NotJson => ("not_json", String::new()),
        StepProblem::NotYesOrNo => ("not_yes_or_no", String::new()),
        StepProblem::GaveTooMuch => ("gave_too_much", String::new()),
        StepProblem::ScriptsUnavailable => ("scripts_unavailable", String::new()),
        StepProblem::AgentUnavailable(why) => ("agent_unavailable", why),
        StepProblem::AgentFailed(why) => ("agent_failed", why),
        StepProblem::Broken(why) => ("broken", why),
    };
    let end = why.floor_char_boundary(MOST_REASON_BYTES);
    NodeOutcome::failed(format!("{code}\n{}", &why[..end]))
}

pub fn problem(kept: &str) -> StepProblem {
    let (code, why) = kept.split_once('\n').unwrap_or(("broken", kept));
    let why = why.to_owned();
    match code {
        "script_threw" => StepProblem::ScriptThrew(why),
        "script_too_slow" => StepProblem::ScriptTooSlow,
        "script_too_big" => StepProblem::ScriptTooBig,
        "not_json" => StepProblem::NotJson,
        "not_yes_or_no" => StepProblem::NotYesOrNo,
        "gave_too_much" => StepProblem::GaveTooMuch,
        "scripts_unavailable" => StepProblem::ScriptsUnavailable,
        "agent_unavailable" => StepProblem::AgentUnavailable(why),
        "agent_failed" => StepProblem::AgentFailed(why),
        _ => StepProblem::Broken(why),
    }
}
