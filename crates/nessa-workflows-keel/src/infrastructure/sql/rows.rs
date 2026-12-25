use nessa_local_database::rusqlite::{self, Row};
use serde_json::Value;

use super::database::unavailable;
use nessa_workflows::{
    application::{EventKind, Keep, KeptRun, RunHead, StoreProblem, WorkflowForm},
    domain::{
        life::{End, Life, Standing},
        schedule::{Off, Schedule},
        workflow::{StepId, Workflow},
        Owner, RunId, WorkflowId,
    },
};

pub const RUN_COLUMNS: &str =
    "id, organization, person, workflow, revision, standing, tries, begun_by, begun_at_ms, \
                               ended_at_ms, body, input, due_ms";
pub const SCHEDULE_COLUMNS: &str = "next_ms, failed, off";

pub fn unreadable(what: &str) -> StoreProblem {
    unavailable(format!("the saved {what} can't be read"))
}

pub fn signed(value: u64) -> Result<i64, StoreProblem> {
    i64::try_from(value).map_err(unavailable)
}

pub fn unsigned(row: &Row<'_>, at: usize) -> rusqlite::Result<u64> {
    let value: i64 = row.get(at)?;
    u64::try_from(value).map_err(|_| rusqlite::Error::IntegralValueOutOfRange(at, value))
}

pub fn standing_name(standing: Standing) -> &'static str {
    match standing {
        Standing::Open => "open",
        Standing::Stopping => "stopping",
        Standing::Ended(end) => end_name(end),
    }
}

pub fn end_name(end: End) -> &'static str {
    match end {
        End::Done => "done",
        End::Failed => "failed",
        End::Stopped => "stopped",
    }
}

pub fn life(standing: &str, tries: u32) -> Result<Life, StoreProblem> {
    let standing = match standing {
        "open" => Standing::Open,
        "stopping" => Standing::Stopping,
        "done" => Standing::Ended(End::Done),
        "failed" => Standing::Ended(End::Failed),
        "stopped" => Standing::Ended(End::Stopped),
        _ => return Err(unreadable("run")),
    };
    Life::kept(standing, tries).ok_or_else(|| unreadable("run"))
}

pub fn event_name(kind: EventKind) -> &'static str {
    match kind {
        EventKind::Saved => "saved",
        EventKind::Deleted => "deleted",
        EventKind::Started => "started",
        EventKind::Answered => "answered",
        EventKind::StopAsked => "stop_asked",
        EventKind::TriedAgain => "tried_again",
        EventKind::Ended => "ended",
        EventKind::PassedOver => "passed_over",
        EventKind::SwitchedOff => "switched_off",
        EventKind::Retired => "retired",
    }
}

pub fn event_kind(name: &str) -> Result<EventKind, StoreProblem> {
    Ok(match name {
        "saved" => EventKind::Saved,
        "deleted" => EventKind::Deleted,
        "started" => EventKind::Started,
        "answered" => EventKind::Answered,
        "stop_asked" => EventKind::StopAsked,
        "tried_again" => EventKind::TriedAgain,
        "ended" => EventKind::Ended,
        "passed_over" => EventKind::PassedOver,
        "switched_off" => EventKind::SwitchedOff,
        "retired" => EventKind::Retired,
        _ => return Err(unreadable("event")),
    })
}

pub fn keep_name(keep: Keep) -> &'static str {
    match keep {
        Keep::Kept => "kept",
        Keep::UntilDone => "until_done",
        Keep::Leaving => "leaving",
    }
}

pub fn keep(name: &str) -> Result<Keep, StoreProblem> {
    Ok(match name {
        "kept" => Keep::Kept,
        "until_done" => Keep::UntilDone,
        "leaving" => Keep::Leaving,
        _ => return Err(unreadable("workflow")),
    })
}

pub fn off_name(off: Off) -> &'static str {
    match off {
        Off::NotAllowed => "not_allowed",
        Off::Unfinished => "unfinished",
        Off::Failing => "failing",
        Off::DailyLimit => "daily_limit",
    }
}

pub struct ScheduleRow {
    next: Option<i64>,
    failed: u8,
    off: Option<String>,
}

pub fn schedule_row(row: &Row<'_>, at: usize) -> rusqlite::Result<ScheduleRow> {
    Ok(ScheduleRow {
        next: row.get(at)?,
        failed: row.get(at + 1)?,
        off: row.get(at + 2)?,
    })
}

impl ScheduleRow {
    pub fn kept(self) -> Result<Schedule, StoreProblem> {
        if let Some(off) = self.off {
            return Ok(Schedule::Off(match off.as_str() {
                "not_allowed" => Off::NotAllowed,
                "unfinished" => Off::Unfinished,
                "failing" => Off::Failing,
                "daily_limit" => Off::DailyLimit,
                _ => return Err(unreadable("schedule")),
            }));
        }
        let next = self.next.map(u64::try_from).transpose();
        let next = next.map_err(unavailable)?;
        Ok(next.map_or(Schedule::Idle, |next| Schedule::Armed {
            next,
            failed: self.failed,
        }))
    }
}

pub fn body(workflow: &Workflow) -> Result<String, StoreProblem> {
    serde_json::to_string(&WorkflowForm::from(workflow)).map_err(unavailable)
}

pub fn workflow(body: &str) -> Result<Workflow, StoreProblem> {
    let form: WorkflowForm = serde_json::from_str(body).map_err(unavailable)?;
    Workflow::try_from(form).map_err(|_| unreadable("workflow"))
}

pub fn workflow_id(id: String) -> Result<WorkflowId, StoreProblem> {
    WorkflowId::new(id).ok_or_else(|| unreadable("workflow"))
}

pub fn run_id(id: String) -> Result<RunId, StoreProblem> {
    RunId::new(id).ok_or_else(|| unreadable("run"))
}

pub fn step_id(id: String) -> Result<StepId, StoreProblem> {
    StepId::new(id).ok_or_else(|| unreadable("step"))
}

pub struct RunRow {
    id: String,
    owner: Owner,
    of: String,
    revision: u64,
    standing: String,
    tries: u32,
    begun_by: String,
    begun_at_ms: u64,
    ended_at_ms: Option<i64>,
    body: String,
    input: String,
    due_ms: Option<i64>,
}

pub fn run_row(row: &Row<'_>) -> rusqlite::Result<RunRow> {
    Ok(RunRow {
        id: row.get(0)?,
        owner: Owner {
            organization: row.get(1)?,
            person: row.get(2)?,
        },
        of: row.get(3)?,
        revision: unsigned(row, 4)?,
        standing: row.get(5)?,
        tries: row.get(6)?,
        begun_by: row.get(7)?,
        begun_at_ms: unsigned(row, 8)?,
        ended_at_ms: row.get(9)?,
        body: row.get(10)?,
        input: row.get(11)?,
        due_ms: row.get(12)?,
    })
}

impl RunRow {
    pub fn kept(self) -> Result<KeptRun, StoreProblem> {
        let input: Value = serde_json::from_str(&self.input).map_err(unavailable)?;
        Ok(KeptRun {
            owner: self.owner,
            of: workflow_id(self.of.clone())?,
            revision: self.revision,
            workflow: workflow(&self.body)?,
            input,
            id: run_id(self.id)?,
            life: life(&self.standing, self.tries)?,
            begun_by: self.begun_by,
            begun_at_ms: self.begun_at_ms,
            due_ms: self.due_ms.and_then(|at| u64::try_from(at).ok()),
            ended_at_ms: self.ended_at_ms.and_then(|at| u64::try_from(at).ok()),
        })
    }
}

pub fn run_head(row: &Row<'_>) -> rusqlite::Result<Result<RunHead, StoreProblem>> {
    let (id, standing, tries): (String, String, u32) = (row.get(0)?, row.get(1)?, row.get(2)?);
    let begun_by = row.get(3)?;
    let begun_at_ms = unsigned(row, 4)?;
    let ended_at_ms: Option<i64> = row.get(5)?;
    let due_ms: Option<i64> = row.get(6)?;
    Ok(run_id(id).and_then(|id| {
        Ok(RunHead {
            id,
            life: life(&standing, tries)?,
            begun_by,
            begun_at_ms,
            due_ms: due_ms.and_then(|at| u64::try_from(at).ok()),
            ended_at_ms: ended_at_ms.and_then(|at| u64::try_from(at).ok()),
        })
    }))
}
