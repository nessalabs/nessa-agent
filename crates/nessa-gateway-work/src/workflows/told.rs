use nessa_contract_work::shapes::{
    WorkflowGap, WorkflowMissing, WorkflowRun, WorkflowRunStanding as RunStanding, WorkflowRunStep,
    WorkflowRunSummary, WorkflowScheduleOff, WorkflowStepFailure as Failure,
    WorkflowStepStanding as Standing, WorkflowSummary, WorkflowWay, WorkflowsRunScriptResult,
};
use nessa_protocol::protocol::MAX_PAYLOAD_BYTES;
use nessa_workflows::{
    application::{KeptRun, RunHead, RunLook, StepLook, StepProblem, StepStanding, WorkflowHead},
    domain::{
        gaps::{Gap, Missing},
        life::{self, End, Life},
        route::Way,
        schedule::Off,
    },
};
use serde_json::Value;

use super::form;

const MOST_LIST_BYTES: usize = MAX_PAYLOAD_BYTES as usize - 8 * 1024;
const MOST_SHOWN_CHARS: usize = 240;
const MOST_SHOWN_BYTES: usize = 600;
const QUOTES: usize = 2;

fn sent_bytes(value: &impl serde::Serialize) -> usize {
    serde_json::to_vec(value).map_or(usize::MAX, |sent| sent.len())
}

pub(super) fn fitting<T: serde::Serialize>(items: impl Iterator<Item = T>) -> (Vec<T>, bool) {
    let mut left = MOST_LIST_BYTES;
    let mut kept = Vec::new();
    for item in items {
        let Some(after) = left.checked_sub(sent_bytes(&item).saturating_add(1)) else {
            return (kept, false);
        };
        left = after;
        kept.push(item);
    }
    (kept, true)
}

fn beginning(text: &str) -> String {
    let mut left = MOST_SHOWN_BYTES;
    let fits = |letter: &char| {
        let after = left.checked_sub(sent_bytes(letter).saturating_sub(QUOTES));
        left = after.unwrap_or(0);
        after.is_some()
    };
    text.chars()
        .take(MOST_SHOWN_CHARS)
        .take_while(fits)
        .collect()
}

pub(super) fn summary(head: WorkflowHead) -> WorkflowSummary {
    WorkflowSummary {
        workflow_id: head.id.as_str().into(),
        name: head.name,
        revision: head.revision,
        changed_at_ms: head.changed_at_ms,
        starts: head.starts.map(|starts| form::starts((&starts).into())),
        next_at_ms: head.schedule.next(),
        off: head.schedule.off().map(off),
    }
}

pub(super) fn off(off: Off) -> WorkflowScheduleOff {
    match off {
        Off::NotAllowed => WorkflowScheduleOff::NotAllowed,
        Off::Unfinished => WorkflowScheduleOff::Unfinished,
        Off::Failing => WorkflowScheduleOff::Failing,
        Off::DailyLimit => WorkflowScheduleOff::DailyLimit,
    }
}

pub(super) fn gaps(gaps: &[Gap]) -> Vec<WorkflowGap> {
    let told = gaps.iter().map(|gap| WorkflowGap {
        step_id: gap.step.as_str().into(),
        missing: match gap.missing {
            Missing::NothingAfterTheStart => WorkflowMissing::NothingAfterStart,
            Missing::NothingLeadsHere => WorkflowMissing::NothingLeadsHere,
            Missing::NoScript => WorkflowMissing::NoScript,
            Missing::NoWords => WorkflowMissing::NoWords,
            Missing::YesLeadsNowhere => WorkflowMissing::YesLeadsNowhere,
            Missing::NoLeadsNowhere => WorkflowMissing::NoLeadsNowhere,
        },
    });
    told.collect()
}

fn run_standing(life: Life) -> RunStanding {
    match life.standing() {
        life::Standing::Open => RunStanding::Running,
        life::Standing::Stopping => RunStanding::Stopping,
        life::Standing::Ended(End::Done) => RunStanding::Done,
        life::Standing::Ended(End::Failed) => RunStanding::Failed,
        life::Standing::Ended(End::Stopped) => RunStanding::Stopped,
    }
}

pub(super) fn run_summary(head: RunHead) -> WorkflowRunSummary {
    WorkflowRunSummary {
        run_id: head.id.as_str().into(),
        standing: run_standing(head.life),
        tries: head.life.tries().into(),
        started_at_ms: head.begun_at_ms,
        due_at_ms: head.due_ms,
        ended_at_ms: head.ended_at_ms,
    }
}

pub(super) fn begun(run: &KeptRun) -> WorkflowRunSummary {
    WorkflowRunSummary {
        run_id: run.id.as_str().into(),
        standing: run_standing(run.life),
        tries: run.life.tries().into(),
        started_at_ms: run.begun_at_ms,
        due_at_ms: run.due_ms,
        ended_at_ms: run.ended_at_ms,
    }
}

pub(super) fn run(look: RunLook) -> WorkflowRun {
    let run = look.run;
    WorkflowRun {
        run_id: run.id.as_str().into(),
        workflow_id: run.of.as_str().into(),
        revision: run.revision,
        standing: run_standing(run.life),
        tries: run.life.tries().into(),
        started_at_ms: run.begun_at_ms,
        due_at_ms: run.due_ms,
        ended_at_ms: run.ended_at_ms,
        steps: look.steps.into_iter().map(step).collect(),
    }
}

fn step(look: StepLook) -> WorkflowRunStep {
    let mut told = WorkflowRunStep {
        step_id: look.step.as_str().into(),
        standing: Standing::Next,
        way: None,
        gave: None,
        session_id: look.session,
        failure: None,
        reason: None,
    };
    told.standing = match look.standing {
        StepStanding::Next => Standing::Next,
        StepStanding::Now => Standing::Now,
        StepStanding::Asking => Standing::Asking,
        StepStanding::PassedBy => Standing::PassedBy,
        StepStanding::CutOff => Standing::CutOff,
        StepStanding::Ran { way, gave, .. } => {
            told.way = match way {
                Way::Next => None,
                Way::Yes => Some(WorkflowWay::Yes),
                Way::No => Some(WorkflowWay::No),
            };
            told.gave = Some(beginning(&gave.to_string()));
            Standing::Done
        }
        StepStanding::Failed(problem) => {
            let (failure, reason) = failed(&problem);
            told.failure = Some(failure);
            told.reason = reason.map(beginning);
            Standing::Failed
        }
    };
    told
}

pub(super) fn script(tried: Result<Value, StepProblem>) -> WorkflowsRunScriptResult {
    match tried {
        Ok(gave) => WorkflowsRunScriptResult {
            json: Some(gave.to_string()),
            failure: None,
            reason: None,
        },
        Err(problem) => {
            let (failure, reason) = failed(&problem);
            WorkflowsRunScriptResult {
                json: None,
                failure: Some(failure),
                reason: reason.map(beginning),
            }
        }
    }
}

fn failed(problem: &StepProblem) -> (Failure, Option<&str>) {
    match problem {
        StepProblem::ScriptThrew(why) => (Failure::ScriptThrew, Some(why)),
        StepProblem::ScriptTooSlow => (Failure::ScriptTooSlow, None),
        StepProblem::ScriptTooBig => (Failure::ScriptTooBig, None),
        StepProblem::NotJson => (Failure::NotJson, None),
        StepProblem::NotYesOrNo => (Failure::NotYesOrNo, None),
        StepProblem::GaveTooMuch => (Failure::GaveTooMuch, None),
        StepProblem::ScriptsUnavailable => (Failure::ScriptsUnavailable, None),
        StepProblem::AgentUnavailable(why) => (Failure::AgentUnavailable, Some(why)),
        StepProblem::AgentFailed(why) => (Failure::AgentFailed, Some(why)),
        StepProblem::Broken(why) => (Failure::Broken, Some(why)),
    }
}
