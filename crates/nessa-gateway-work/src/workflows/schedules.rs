use chrono::{DateTime, SecondsFormat};
use nessa_contract_work::shapes::WorkflowStarts;
use nessa_session_view::domain::ConversationId;
use nessa_workflows::{
    application::{
        Asker, ChangeProblem, DoesForm, Keep, KeptWorkflow, LinkForm, StartsForm, StepForm,
        WorkflowForm, Workflows,
    },
    domain::{workflow::Workflow, WorkflowId},
};
use serde::Deserialize;
use serde_json::{json, Value};

use super::{
    form, told,
    tools::{changed, fresh_id, refused, unavailable, Told},
};

const SHOWN_CHARS: usize = 200;
const NAME_CHARS: usize = 60;
const MOST_MINUTES: u64 = 366 * 24 * 60;

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub(super) struct ScheduleInput {
    schedule_id: Option<String>,
    text: Option<String>,
    in_minutes: Option<u64>,
    at: Option<String>,
    cron: Option<String>,
    time_zone: Option<String>,
    conversation_id: Option<String>,
    name: Option<String>,
}

fn wrong(why: &str) -> Value {
    json!({ "error": "invalid_request", "why": why })
}

pub(super) fn said(at_ms: u64) -> Option<String> {
    let at = DateTime::from_timestamp_millis(i64::try_from(at_ms).ok()?)?;
    Some(at.to_rfc3339_opts(SecondsFormat::Secs, true))
}

impl ScheduleInput {
    fn starts(&mut self, now: u64) -> Result<Option<StartsForm>, Value> {
        let once = |at: u64| {
            (at > now)
                .then_some(Some(StartsForm::At(at)))
                .ok_or_else(|| json!({ "error": "time_has_passed", "now": said(now) }))
        };
        let cron = self.cron.take();
        let zone = self.time_zone.take();
        match (self.in_minutes, self.at.take(), cron, zone) {
            (None, None, None, None) => Ok(None),
            (Some(minutes), None, None, None) if minutes <= MOST_MINUTES => {
                once(now + minutes * 60_000)
            }
            (None, Some(at), None, None) => {
                let at = DateTime::parse_from_rfc3339(&at).ok();
                let at = at.and_then(|at| u64::try_from(at.timestamp_millis()).ok());
                once(at.ok_or_else(|| {
                    wrong("at is a time with its offset, such as 2026-03-01T09:00:00+01:00.")
                })?)
            }
            (None, None, Some(cron), Some(zone)) => Ok(Some(StartsForm::Every { cron, zone })),
            _ => Err(wrong(
                "Say when in one way: inMinutes (at most a year), or at, or cron together with timeZone.",
            )),
        }
    }
}

struct Message<'a> {
    text: &'a mut String,
    session: &'a mut String,
}

fn message_in(form: &mut WorkflowForm) -> Option<Message<'_>> {
    let [start, step] = form.steps.as_mut_slice() else {
        return None;
    };
    match (&start.does, &mut step.does) {
        (
            DoesForm::Start,
            DoesForm::Agent {
                asked: text,
                session: Some(session),
            },
        ) => Some(Message { text, session }),
        _ => None,
    }
}

fn message_to(session: String) -> WorkflowForm {
    let step = |id: &str, name: &str, does| StepForm {
        id: id.into(),
        name: name.into(),
        does,
        place: None,
    };
    let (asked, session) = (String::new(), Some(session));
    let sends = DoesForm::Agent { asked, session };
    WorkflowForm {
        name: String::new(),
        starts: None,
        steps: vec![
            step("start", "Start", DoesForm::Start),
            step("message", "Send the message", sends),
        ],
        links: vec![LinkForm {
            from: "start".into(),
            to: "message".into(),
            when: None,
        }],
    }
}

fn shortened(text: &str, most: usize) -> String {
    text.chars().take(most).collect()
}

fn name_of(text: &str) -> String {
    let line = text.lines().map(str::trim).find(|line| !line.is_empty());
    shortened(line.unwrap_or("Message"), NAME_CHARS)
}

fn scheduled(kept: &KeptWorkflow) -> Value {
    let starts = kept.workflow.starts();
    let mut shown = json!({
        "scheduleId": kept.id.as_str(),
        "name": kept.workflow.name(),
        "starts": starts.map(|starts| when(form::starts(starts.into()))),
        "next": kept.schedule.next().and_then(said),
        "off": kept.schedule.off().map(told::off),
    });
    if let Some(message) = message_in(&mut WorkflowForm::from(&kept.workflow)) {
        shown["text"] = json!(shortened(message.text, SHOWN_CHARS));
        shown["conversationId"] = json!(message.session);
    }
    shown
}

fn when(starts: WorkflowStarts) -> Value {
    match starts.at_ms {
        Some(at) => json!({ "at": said(at) }),
        None => json!({ "cron": starts.cron, "timeZone": starts.time_zone }),
    }
}

pub(super) async fn set(
    workflows: &Workflows,
    asker: &Asker,
    from: &ConversationId,
    mut input: ScheduleInput,
) -> Told {
    let starts = input.starts(workflows.now())?;
    let kept = match &input.schedule_id {
        Some(id) => Some(known(workflows, asker, id).await?),
        None => None,
    };
    let mut form = match &kept {
        Some(kept) => WorkflowForm::from(&kept.workflow),
        None => message_to(from.to_string()),
    };
    let message = message_in(&mut form).ok_or_else(|| json!({
        "error": "not_a_message",
        "why": "This schedule starts a workflow with steps of its own. Change it with read_workflow and save_workflow: its starts says when.",
    }))?;
    if let Some(text) = input.text.take() {
        *message.text = text;
    }
    if let Some(session) = input.conversation_id.take() {
        *message.session = session;
    }
    if message.text.trim().is_empty() {
        return Err(wrong("text is what the message says."));
    }
    let name = input.name.take();
    if let Some(name) = name.or_else(|| kept.is_none().then(|| name_of(message.text))) {
        form.name = name;
    }
    form.starts = starts.or(form.starts);
    if form.starts.is_none() {
        return Err(wrong("Say when: inMinutes, or at, or cron and timeZone."));
    }
    let workflow = Workflow::try_from(form)
        .map_err(|why| json!({ "error": "workflow_invalid", "why": form::why(why) }))?;
    let (id, over, keep) = match kept {
        Some(kept) if kept.keep == Keep::Kept => (kept.id, Some(kept.revision), Keep::Kept),
        Some(kept) => (kept.id, Some(kept.revision), Keep::UntilDone),
        None => (fresh_id(asker)?, None, Keep::UntilDone),
    };
    let saved = workflows.save(asker, &id, &workflow, over, keep).await;
    saved.map_err(changed)?;
    let kept = workflows.workflow(&asker.owner, &id).await;
    Ok(scheduled(&kept.map_err(changed)?))
}

async fn known(workflows: &Workflows, asker: &Asker, id: &str) -> Result<KeptWorkflow, Value> {
    let id = WorkflowId::new(id).ok_or_else(|| refused("schedule_not_found"))?;
    let kept = workflows.workflow(&asker.owner, &id).await;
    kept.map_err(|problem| match problem {
        ChangeProblem::NotFound => refused("schedule_not_found"),
        other => unavailable(&other),
    })
}

pub(super) async fn list(workflows: &Workflows, asker: &Asker) -> Told {
    let heads = workflows.list(&asker.owner).await.map_err(changed)?;
    let mut all = Vec::new();
    for head in heads {
        if head.starts.is_none() || head.keep == Keep::Leaving {
            continue;
        }
        match workflows.workflow(&asker.owner, &head.id).await {
            Ok(kept) => all.push(scheduled(&kept)),
            Err(ChangeProblem::NotFound) => {}
            Err(other) => return Err(unavailable(&other)),
        }
    }
    let (schedules, complete) = told::fitting(all.into_iter());
    let now = said(workflows.now());
    Ok(json!({ "now": now, "schedules": schedules, "complete": complete }))
}

pub(super) async fn delete(workflows: &Workflows, asker: &Asker, id: &str) -> Told {
    let kept = known(workflows, asker, id).await?;
    if kept.keep != Keep::Kept {
        let retired = workflows.retire(asker, &kept.id, kept.revision).await;
        retired.map_err(changed)?;
        return Ok(json!({ "deleted": true }));
    }
    let mut form = WorkflowForm::from(&kept.workflow);
    form.starts = None;
    let workflow = Workflow::try_from(form).map_err(|why| unavailable(&why))?;
    let (over, keep) = (Some(kept.revision), Keep::Kept);
    let saved = workflows.save(asker, &kept.id, &workflow, over, keep);
    saved.await.map_err(changed)?;
    Ok(json!({
        "deleted": true,
        "why": "It no longer starts by itself. The workflow is your person's and stays.",
    }))
}
