use async_trait::async_trait;
use nessa_data::local::rusqlite::{params, Connection, OptionalExtension, Transaction};
use serde_json::{json, Value};
use tokio::sync::watch;

use super::{
    database::{unavailable, WorkflowDatabase},
    rows::{
        body, end_name, event_kind, event_name, keep, keep_name, off_name, run_head, run_id,
        run_row, schedule_row, signed, standing_name, step_id, unsigned, workflow, workflow_id,
        RUN_COLUMNS, SCHEDULE_COLUMNS,
    },
};
use nessa_workflows::{
    application::{
        Answered, Event, EventKind, Keep, KeptRun, KeptWorkflow, NewRun, RunHead, Saving,
        Scheduled, StartsForm, StoreProblem, Taking, WorkflowHead, WorkflowStore,
    },
    domain::{
        life::{End, Life, LifeRefusal, Standing},
        schedule::{Came, Found, Off, Schedule},
        workflow::{StepId, Workflow},
        By, Owner, RunId, WorkflowId,
    },
};

const MOST_WORKFLOWS: u32 = 200;
const MOST_OPEN_RUNS: u32 = 20;
const MOST_DUE_STARTS: u32 = 500;
const A_DAY_MS: u64 = 24 * 60 * 60 * 1000;

pub struct SqlWorkflows(WorkflowDatabase);

impl SqlWorkflows {
    pub fn new(database: WorkflowDatabase) -> Self {
        Self(database)
    }
}

struct Told<'a> {
    kind: EventKind,
    by: Option<&'a By>,
    owner: &'a Owner,
    workflow: &'a WorkflowId,
    run: Option<&'a RunId>,
    detail: Value,
}

fn tell(connection: &Connection, at: u64, told: Told<'_>) -> Result<(), StoreProblem> {
    let run = told.run.map(RunId::as_str);
    let (kind, detail) = (event_name(told.kind), told.detail.to_string());
    let written = connection.execute(
        "INSERT INTO events (at_ms, kind, by_whom, request, organization, person, workflow, run,
                             detail)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
        params![
            signed(at)?,
            kind,
            told.by.map(|by| &by.who),
            told.by.map(|by| &by.request),
            told.owner.organization,
            told.owner.person,
            told.workflow.as_str(),
            run,
            detail
        ],
    );
    written.map(drop).map_err(unavailable)
}

fn revision(
    connection: &Connection,
    owner: &Owner,
    id: &WorkflowId,
) -> Result<Option<u64>, StoreProblem> {
    let found = connection.query_row(
        "SELECT revision FROM workflows WHERE organization = ?1 AND person = ?2 AND id = ?3",
        [&owner.organization, &owner.person, id.as_str()],
        |row| unsigned(row, 0),
    );
    found.optional().map_err(unavailable)
}

fn held(connection: &Connection, owner: &Owner) -> Result<u32, StoreProblem> {
    let count = connection.query_row(
        "SELECT count(*) FROM workflows WHERE organization = ?1 AND person = ?2",
        [&owner.organization, &owner.person],
        |row| row.get(0),
    );
    count.map_err(unavailable)
}

fn kept_run(connection: &Connection, id: &RunId) -> Result<Option<KeptRun>, StoreProblem> {
    let query = format!("SELECT {RUN_COLUMNS} FROM runs WHERE id = ?1");
    let found = connection.query_row(&query, [id.as_str()], run_row);
    let found = found.optional().map_err(unavailable)?;
    found.map(|row| row.kept()).transpose()
}

fn room_for_one_more(transaction: &Transaction<'_>, owner: &Owner) -> Result<(), StoreProblem> {
    let open: u32 = transaction
        .query_row(
            "SELECT count(*) FROM runs WHERE organization = ?1 AND person = ?2
                 AND standing IN ('open', 'stopping')",
            [&owner.organization, &owner.person],
            |row| row.get(0),
        )
        .map_err(unavailable)?;
    if open >= MOST_OPEN_RUNS {
        return Err(StoreProblem::TooManyRuns);
    }
    Ok(())
}

fn kept_workflow(
    connection: &Connection,
    owner: &Owner,
    id: &WorkflowId,
) -> Result<Option<KeptWorkflow>, StoreProblem> {
    let query = format!(
        "SELECT revision, body, changed_at_ms, maker, keep, {SCHEDULE_COLUMNS} FROM workflows
         WHERE organization = ?1 AND person = ?2 AND id = ?3"
    );
    let found = connection.query_row(
        &query,
        [&owner.organization, &owner.person, id.as_str()],
        |row| {
            let (revision, changed_at_ms) = (unsigned(row, 0)?, unsigned(row, 2)?);
            let (body, maker): (String, String) = (row.get(1)?, row.get(3)?);
            let kept: String = row.get(4)?;
            let schedule = schedule_row(row, 5)?;
            Ok((revision, body, changed_at_ms, maker, kept, schedule))
        },
    );
    let Some((revision, body, changed_at_ms, maker, kept, schedule)) =
        found.optional().map_err(unavailable)?
    else {
        return Ok(None);
    };
    Ok(Some(KeptWorkflow {
        id: id.clone(),
        revision,
        workflow: workflow(&body)?,
        changed_at_ms,
        maker,
        schedule: schedule.kept()?,
        keep: keep(&kept)?,
    }))
}

fn set_schedule(
    transaction: &Transaction<'_>,
    owner: &Owner,
    id: &WorkflowId,
    schedule: Schedule,
) -> Result<(), StoreProblem> {
    let failed = match schedule {
        Schedule::Armed { failed, .. } => failed,
        Schedule::Idle | Schedule::Off(_) => 0,
    };
    let next = schedule.next().map(signed).transpose()?;
    let changed = transaction.execute(
        "UPDATE workflows SET next_ms = ?4, failed = ?5, off = ?6
         WHERE organization = ?1 AND person = ?2 AND id = ?3",
        params![
            owner.organization,
            owner.person,
            id.as_str(),
            next,
            failed,
            schedule.off().map(off_name)
        ],
    );
    changed.map(drop).map_err(unavailable)
}

fn is_going(connection: &Connection, owner: &Owner, id: &WorkflowId) -> Result<bool, StoreProblem> {
    let going = connection.query_row(
        "SELECT EXISTS (SELECT 1 FROM runs WHERE organization = ?1
             AND person = ?2 AND workflow = ?3 AND standing IN ('open', 'stopping'))",
        [&owner.organization, &owner.person, id.as_str()],
        |row| row.get(0),
    );
    going.map_err(unavailable)
}

fn is_past_the_daily_limit(
    connection: &Connection,
    owner: &Owner,
    now: u64,
) -> Result<bool, StoreProblem> {
    let since = signed(now.saturating_sub(A_DAY_MS))?;
    let started: u32 = connection
        .query_row(
            "SELECT count(*) FROM events WHERE kind = 'started' AND organization = ?1
                 AND person = ?2 AND json_extract(detail, '$.due') > ?3",
            params![owner.organization, owner.person, since],
            |row| row.get(0),
        )
        .map_err(unavailable)?;
    Ok(started >= MOST_DUE_STARTS)
}

fn delete_workflow(
    transaction: &Transaction<'_>,
    owner: &Owner,
    id: &WorkflowId,
    by: Option<&By>,
) -> Result<(), StoreProblem> {
    let before = revision(transaction, owner, id)?.ok_or(StoreProblem::NotFound)?;
    if is_going(transaction, owner, id)? {
        return Err(StoreProblem::RunsGoing);
    }
    let key = [&owner.organization, &owner.person, id.as_str()];
    let runs: u64 = transaction
        .query_row(
            "SELECT count(*) FROM runs
             WHERE organization = ?1 AND person = ?2 AND workflow = ?3",
            key,
            |row| unsigned(row, 0),
        )
        .map_err(unavailable)?;
    let deleted = transaction.execute(
        "DELETE FROM workflows WHERE organization = ?1 AND person = ?2 AND id = ?3",
        key,
    );
    deleted.map_err(unavailable)?;
    let told = Told {
        kind: EventKind::Deleted,
        by,
        owner,
        workflow: id,
        run: None,
        detail: json!({ "before": before, "runs": runs }),
    };
    tell(transaction, nessa_alarms::now_ms(), told)
}

fn switched_off(
    transaction: &Transaction<'_>,
    owner: &Owner,
    id: &WorkflowId,
    off: Off,
) -> Result<(), StoreProblem> {
    let told = Told {
        kind: EventKind::SwitchedOff,
        by: None,
        owner,
        workflow: id,
        run: None,
        detail: json!({ "why": off_name(off) }),
    };
    tell(transaction, nessa_alarms::now_ms(), told)
}

fn after_a_run(transaction: &Transaction<'_>, run: &KeptRun, end: End) -> Result<(), StoreProblem> {
    let (owner, id) = (&run.owner, &run.of);
    let kept = kept_workflow(transaction, owner, id)?.ok_or(StoreProblem::NotFound)?;
    let is_a_try_again = run.life.tries() > 1;
    if run.due_ms.is_some() && (end != End::Failed || !is_a_try_again) {
        let after = kept.schedule.ended(end);
        if after != kept.schedule {
            set_schedule(transaction, owner, id, after)?;
        }
        if let (Some(off), None) = (after.off(), kept.schedule.off()) {
            return switched_off(transaction, owner, id, off);
        }
    }
    let is_over = match kept.keep {
        Keep::Kept => false,
        Keep::UntilDone => kept.schedule == Schedule::Idle && end != End::Failed,
        Keep::Leaving => true,
    };
    if is_over && !is_going(transaction, owner, id)? {
        delete_workflow(transaction, owner, id, None)?;
    }
    Ok(())
}

fn insert_run(
    transaction: &Transaction<'_>,
    new: &NewRun,
    due: Option<u64>,
) -> Result<(), StoreProblem> {
    let (at, life) = (nessa_alarms::now_ms(), Life::begun());
    let begun = transaction.execute(
        "INSERT INTO runs (id, organization, person, workflow, revision, body, input, standing,
                           tries, begun_by, begun_at_ms, due_ms)
         SELECT ?1, organization, person, id, revision, body, ?5, ?6, ?7, ?8, ?9, ?10
         FROM workflows WHERE organization = ?2 AND person = ?3 AND id = ?4",
        params![
            new.id.as_str(),
            new.owner.organization,
            new.owner.person,
            new.workflow.as_str(),
            new.input.to_string(),
            standing_name(life.standing()),
            life.tries(),
            new.by.who,
            signed(at)?,
            due.map(signed).transpose()?
        ],
    );
    begun.map_err(unavailable)?;
    let mut detail = json!({ "revision": new.revision });
    if let Some(due) = due {
        detail["due"] = due.into();
    }
    let told = Told {
        kind: EventKind::Started,
        by: Some(&new.by),
        owner: &new.owner,
        workflow: &new.workflow,
        run: Some(&new.id),
        detail,
    };
    tell(transaction, at, told)
}

fn change_life(
    transaction: &Transaction<'_>,
    id: &RunId,
    told: (EventKind, Option<&By>, Value),
    change: impl FnOnce(Life) -> Result<Life, LifeRefusal>,
) -> Result<Life, StoreProblem> {
    let run = kept_run(transaction, id)?.ok_or(StoreProblem::NotFound)?;
    let next = change(run.life).map_err(StoreProblem::Life)?;
    if next == run.life {
        return Ok(next);
    }
    if next.is_looked_after() && !run.life.is_looked_after() {
        room_for_one_more(transaction, &run.owner)?;
    }
    let at = nessa_alarms::now_ms();
    let ended = (!next.is_looked_after()).then_some(at);
    let ended = ended.map(signed).transpose()?;
    let changed = transaction.execute(
        "UPDATE runs SET standing = ?2, tries = ?3, ended_at_ms = ?4 WHERE id = ?1",
        params![
            id.as_str(),
            standing_name(next.standing()),
            next.tries(),
            ended
        ],
    );
    changed.map_err(unavailable)?;
    let (kind, by, mut detail) = told;
    detail["before"] = standing_name(run.life.standing()).into();
    detail["after"] = standing_name(next.standing()).into();
    detail["tries"] = next.tries().into();
    let told = Told {
        kind,
        by,
        owner: &run.owner,
        workflow: &run.of,
        run: Some(id),
        detail,
    };
    tell(transaction, at, told)?;
    if let Standing::Ended(end) = next.standing() {
        after_a_run(transaction, &run, end)?;
    }
    Ok(next)
}

fn all<Row>(
    rows: impl Iterator<Item = nessa_data::local::rusqlite::Result<Result<Row, StoreProblem>>>,
) -> Result<Vec<Row>, StoreProblem> {
    rows.map(|row| row.map_err(unavailable)?).collect()
}

#[async_trait]
impl WorkflowStore for SqlWorkflows {
    fn changes(&self) -> watch::Receiver<u64> {
        self.0.changes()
    }

    async fn save(
        &self,
        owner: &Owner,
        id: &WorkflowId,
        workflow: &Workflow,
        saving: Saving,
        by: &By,
    ) -> Result<u64, StoreProblem> {
        let (owner, id, by) = (owner.clone(), id.clone(), by.clone());
        let (workflow, body) = (workflow.clone(), body(workflow)?);
        let Saving { over, next, keep } = saving;
        let write = move |transaction: &Transaction<'_>| {
            let kept = kept_workflow(transaction, &owner, &id)?;
            let now = kept.as_ref().map(|kept| kept.revision);
            if now != over {
                return Err(StoreProblem::RevisionMoved { now });
            }
            if now.is_none() && held(transaction, &owner)? >= MOST_WORKFLOWS {
                return Err(StoreProblem::TooManyWorkflows);
            }
            let revision = now.unwrap_or(0) + 1;
            let schedule = kept.map_or(Schedule::set(next), |kept| {
                let same_time = kept.workflow.starts() == workflow.starts();
                kept.schedule.saved(same_time, next)
            });
            let at = nessa_alarms::now_ms();
            let saved = transaction.execute(
                "INSERT INTO workflows (organization, person, id, revision, name, body,
                                        changed_at_ms, maker, keep, failed)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, 0)
                 ON CONFLICT (organization, person, id) DO UPDATE SET revision = excluded.revision,
                     name = excluded.name, body = excluded.body,
                     changed_at_ms = excluded.changed_at_ms, maker = excluded.maker,
                     keep = excluded.keep",
                params![
                    owner.organization,
                    owner.person,
                    id.as_str(),
                    signed(revision)?,
                    workflow.name(),
                    body,
                    signed(at)?,
                    by.who,
                    keep_name(keep)
                ],
            );
            saved.map_err(unavailable)?;
            set_schedule(transaction, &owner, &id, schedule)?;
            let mut detail = json!({ "before": now, "after": revision });
            if let Some(next) = schedule.next() {
                detail["next"] = next.into();
            }
            let told = Told {
                kind: EventKind::Saved,
                by: Some(&by),
                owner: &owner,
                workflow: &id,
                run: None,
                detail,
            };
            tell(transaction, at, told)?;
            Ok(revision)
        };
        self.0.write(write).await
    }

    async fn workflow(
        &self,
        owner: &Owner,
        id: &WorkflowId,
    ) -> Result<Option<KeptWorkflow>, StoreProblem> {
        let (owner, id) = (owner.clone(), id.clone());
        let read = move |connection: &Connection| kept_workflow(connection, &owner, &id);
        self.0.read(read).await
    }

    async fn workflows(&self, owner: &Owner) -> Result<Vec<WorkflowHead>, StoreProblem> {
        let owner = owner.clone();
        let read = move |connection: &Connection| {
            let query = format!(
                "SELECT id, revision, name, changed_at_ms, body -> '$.starts', keep,
                        {SCHEDULE_COLUMNS}
                 FROM workflows WHERE organization = ?1 AND person = ?2
                 ORDER BY changed_at_ms DESC, id"
            );
            let mut query = connection.prepare(&query).map_err(unavailable)?;
            let rows = query.query_map([&owner.organization, &owner.person], |row| {
                let id: String = row.get(0)?;
                let (revision, name) = (unsigned(row, 1)?, row.get(2)?);
                let changed_at_ms = unsigned(row, 3)?;
                let starts: Option<String> = row.get(4)?;
                let kept: String = row.get(5)?;
                let schedule = schedule_row(row, 6)?;
                Ok(workflow_id(id).and_then(|id| {
                    let starts = starts.map(|starts| serde_json::from_str::<StartsForm>(&starts));
                    Ok(WorkflowHead {
                        id,
                        revision,
                        name,
                        changed_at_ms,
                        starts: starts.transpose().map_err(unavailable)?.map(Into::into),
                        schedule: schedule.kept()?,
                        keep: keep(&kept)?,
                    })
                }))
            });
            let rows = rows.map_err(unavailable)?;
            all(rows)
        };
        self.0.read(read).await
    }

    async fn delete(&self, owner: &Owner, id: &WorkflowId, by: &By) -> Result<(), StoreProblem> {
        let (owner, id, by) = (owner.clone(), id.clone(), by.clone());
        let write = move |transaction: &Transaction<'_>| {
            delete_workflow(transaction, &owner, &id, Some(&by))
        };
        self.0.write(write).await
    }

    async fn retire(
        &self,
        owner: &Owner,
        id: &WorkflowId,
        over: u64,
        by: &By,
    ) -> Result<(), StoreProblem> {
        let (owner, id, by) = (owner.clone(), id.clone(), by.clone());
        let write = move |transaction: &Transaction<'_>| {
            let now = revision(transaction, &owner, &id)?.ok_or(StoreProblem::NotFound)?;
            if now != over {
                return Err(StoreProblem::RevisionMoved { now: Some(now) });
            }
            if !is_going(transaction, &owner, &id)? {
                return delete_workflow(transaction, &owner, &id, Some(&by));
            }
            let leaving = transaction.execute(
                "UPDATE workflows SET keep = ?4, revision = ?5,
                                      body = json_remove(body, '$.starts')
                 WHERE organization = ?1 AND person = ?2 AND id = ?3",
                params![
                    owner.organization,
                    owner.person,
                    id.as_str(),
                    keep_name(Keep::Leaving),
                    signed(now + 1)?
                ],
            );
            leaving.map_err(unavailable)?;
            set_schedule(transaction, &owner, &id, Schedule::Idle)?;
            let told = Told {
                kind: EventKind::Retired,
                by: Some(&by),
                owner: &owner,
                workflow: &id,
                run: None,
                detail: json!({ "before": now, "after": now + 1 }),
            };
            tell(transaction, nessa_alarms::now_ms(), told)
        };
        self.0.write(write).await
    }

    async fn armed(&self) -> Result<Vec<(Scheduled, u64)>, StoreProblem> {
        let read = |connection: &Connection| {
            let query = "SELECT organization, person, id, next_ms FROM workflows
                         WHERE next_ms IS NOT NULL ORDER BY next_ms";
            let mut query = connection.prepare(query).map_err(unavailable)?;
            let rows = query.query_map([], |row| {
                let (organization, person) = (row.get(0)?, row.get(1)?);
                let next = unsigned(row, 3)?;
                Ok(workflow_id(row.get(2)?).map(|workflow| {
                    let owner = Owner {
                        organization,
                        person,
                    };
                    (Scheduled { owner, workflow }, next)
                }))
            });
            let rows = rows.map_err(unavailable)?;
            all(rows)
        };
        self.0.read(read).await
    }

    async fn take_due(
        &self,
        what: &Scheduled,
        taking: Taking,
    ) -> Result<(Came, Option<RunId>), StoreProblem> {
        let Scheduled { owner, workflow } = what.clone();
        let write = move |transaction: &Transaction<'_>| {
            let Some(kept) = kept_workflow(transaction, &owner, &workflow)? else {
                return Ok((Came::NotDue, None));
            };
            if kept.revision != taking.revision || kept.schedule.next() != Some(taking.due) {
                return Ok((Came::NotDue, None));
            }
            let mut refused = taking.refused;
            if refused.is_none() && is_past_the_daily_limit(transaction, &owner, taking.now)? {
                refused = Some(Off::DailyLimit);
            }
            let is_going = is_going(transaction, &owner, &workflow)?;
            let found = Found { refused, is_going };
            let (after, came) = kept.schedule.came(taking.now, found, taking.after);
            if after != kept.schedule {
                set_schedule(transaction, &owner, &workflow, after)?;
            }
            match came {
                Came::NotDue | Came::Waits => Ok((came, None)),
                Came::SwitchedOff(off) => {
                    switched_off(transaction, &owner, &workflow, off)?;
                    Ok((came, None))
                }
                Came::PassedOver { due } => {
                    let told = Told {
                        kind: EventKind::PassedOver,
                        by: None,
                        owner: &owner,
                        workflow: &workflow,
                        run: None,
                        detail: json!({ "due": due }),
                    };
                    tell(transaction, nessa_alarms::now_ms(), told)?;
                    Ok((came, None))
                }
                Came::Start { due } => {
                    room_for_one_more(transaction, &owner)?;
                    let id: String = transaction
                        .query_row("SELECT lower(hex(randomblob(16)))", [], |row| row.get(0))
                        .map_err(unavailable)?;
                    let new = NewRun {
                        id: run_id(id)?,
                        owner,
                        workflow,
                        revision: kept.revision,
                        input: Value::Null,
                        by: By {
                            who: kept.maker,
                            request: format!("due-{due}"),
                        },
                    };
                    insert_run(transaction, &new, Some(due))?;
                    Ok((came, Some(new.id)))
                }
            }
        };
        self.0.write(write).await
    }

    async fn begin(&self, new: NewRun) -> Result<KeptRun, StoreProblem> {
        let write = move |transaction: &Transaction<'_>| {
            if let Some(kept) = kept_run(transaction, &new.id)? {
                let same = kept.owner == new.owner
                    && kept.of == new.workflow
                    && kept.revision == new.revision
                    && kept.input == new.input
                    && kept.begun_by == new.by.who;
                return if same {
                    Ok(kept)
                } else {
                    Err(StoreProblem::RunIdTaken)
                };
            }
            let deleted: bool = transaction
                .query_row(
                    "SELECT EXISTS (SELECT 1 FROM events WHERE run = ?1)",
                    [new.id.as_str()],
                    |row| row.get(0),
                )
                .map_err(unavailable)?;
            if deleted {
                return Err(StoreProblem::RunIdTaken);
            }
            let now = revision(transaction, &new.owner, &new.workflow)?;
            let now = now.ok_or(StoreProblem::NotFound)?;
            if now != new.revision {
                return Err(StoreProblem::RevisionMoved { now: Some(now) });
            }
            room_for_one_more(transaction, &new.owner)?;
            insert_run(transaction, &new, None)?;
            kept_run(transaction, &new.id)?.ok_or(StoreProblem::NotFound)
        };
        self.0.write(write).await
    }

    async fn run(&self, id: &RunId) -> Result<Option<KeptRun>, StoreProblem> {
        let id = id.clone();
        self.0
            .read(move |connection| kept_run(connection, &id))
            .await
    }

    async fn runs(
        &self,
        owner: &Owner,
        of: &WorkflowId,
        most: usize,
    ) -> Result<Vec<RunHead>, StoreProblem> {
        let (owner, of) = (owner.clone(), of.clone());
        let read = move |connection: &Connection| {
            revision(connection, &owner, &of)?.ok_or(StoreProblem::NotFound)?;
            let query = "SELECT id, standing, tries, begun_by, begun_at_ms, ended_at_ms, due_ms
                         FROM runs
                         WHERE organization = ?1 AND person = ?2 AND workflow = ?3
                         ORDER BY place DESC LIMIT ?4";
            let mut query = connection.prepare(query).map_err(unavailable)?;
            let most = signed(most as u64)?;
            let of = params![owner.organization, owner.person, of.as_str(), most];
            let rows = query.query_map(of, run_head);
            let rows = rows.map_err(unavailable)?;
            all(rows)
        };
        self.0.read(read).await
    }

    async fn looked_after(&self) -> Result<Vec<RunId>, StoreProblem> {
        let read = |connection: &Connection| {
            let query = "SELECT id FROM runs WHERE standing IN ('open', 'stopping') ORDER BY place";
            let mut query = connection.prepare(query).map_err(unavailable)?;
            let rows = query.query_map([], |row| Ok(run_id(row.get(0)?)));
            let rows = rows.map_err(unavailable)?;
            all(rows)
        };
        self.0.read(read).await
    }

    async fn answer(&self, run: &RunId, given: &Answered, by: &By) -> Result<(), StoreProblem> {
        let (id, given, by) = (run.clone(), given.clone(), by.clone());
        let write = move |transaction: &Transaction<'_>| {
            let run = kept_run(transaction, &id)?.ok_or(StoreProblem::NotFound)?;
            let kept = transaction.query_row(
                "SELECT yes FROM answers WHERE run = ?1 AND step = ?2",
                [id.as_str(), given.step.as_str()],
                |row| row.get::<_, bool>(0),
            );
            if let Some(kept) = kept.optional().map_err(unavailable)? {
                let same = kept == given.yes;
                return same.then_some(()).ok_or(StoreProblem::AnsweredAlready);
            }
            if !run.life.is_looked_after() {
                let refused = run.life.stop().err().map(StoreProblem::Life);
                return Err(refused.unwrap_or(StoreProblem::NotFound));
            }
            let answered = transaction.execute(
                "INSERT INTO answers (run, step, yes) VALUES (?1, ?2, ?3)",
                params![id.as_str(), given.step.as_str(), given.yes],
            );
            answered.map_err(unavailable)?;
            let told = Told {
                kind: EventKind::Answered,
                by: Some(&by),
                owner: &run.owner,
                workflow: &run.of,
                run: Some(&id),
                detail: json!({ "step": given.step.as_str(), "yes": given.yes }),
            };
            tell(transaction, nessa_alarms::now_ms(), told)
        };
        self.0.write(write).await
    }

    async fn answers(&self, run: &RunId) -> Result<Vec<Answered>, StoreProblem> {
        let run = run.clone();
        let read = move |connection: &Connection| {
            let query = "SELECT step, yes FROM answers WHERE run = ?1 ORDER BY step";
            let mut query = connection.prepare(query).map_err(unavailable)?;
            let rows = query.query_map([run.as_str()], |row| {
                let (step, yes) = (row.get(0)?, row.get(1)?);
                Ok(step_id(step).map(|step| Answered { step, yes }))
            });
            let rows = rows.map_err(unavailable)?;
            all(rows)
        };
        self.0.read(read).await
    }

    async fn ask_stop(&self, run: &RunId, by: &By) -> Result<Life, StoreProblem> {
        let (run, by) = (run.clone(), by.clone());
        let write = move |transaction: &Transaction<'_>| {
            let told = (EventKind::StopAsked, Some(&by), json!({}));
            change_life(transaction, &run, told, Life::stop)
        };
        self.0.write(write).await
    }

    async fn try_again(&self, run: &RunId, by: &By) -> Result<Life, StoreProblem> {
        let (run, by) = (run.clone(), by.clone());
        let write = move |transaction: &Transaction<'_>| {
            let told = (EventKind::TriedAgain, Some(&by), json!({}));
            change_life(transaction, &run, told, Life::try_again)
        };
        self.0.write(write).await
    }

    async fn end(&self, run: &RunId, end: End, left: &[StepId]) -> Result<Life, StoreProblem> {
        let run = run.clone();
        let left: Vec<_> = left.iter().map(|step| step.as_str().to_owned()).collect();
        let write = move |transaction: &Transaction<'_>| {
            let detail = json!({ "end": end_name(end), "agentsLeft": left });
            change_life(
                transaction,
                &run,
                (EventKind::Ended, None, detail),
                |life| life.end(end),
            )
        };
        self.0.write(write).await
    }

    async fn events(&self, owner: &Owner, of: &WorkflowId) -> Result<Vec<Event>, StoreProblem> {
        let (owner, of) = (owner.clone(), of.clone());
        let read = move |connection: &Connection| {
            let query = "SELECT at_ms, kind, by_whom, request, workflow, run, detail FROM events
                         WHERE organization = ?1 AND person = ?2 AND workflow = ?3
                         ORDER BY place";
            let mut query = connection.prepare(query).map_err(unavailable)?;
            let of = [&owner.organization, &owner.person, of.as_str()];
            let rows = query.query_map(of, |row| {
                let (at_ms, kind) = (unsigned(row, 0)?, row.get::<_, String>(1)?);
                let who = row.get::<_, Option<String>>(2)?;
                let by = who
                    .zip(row.get(3)?)
                    .map(|(who, request)| By { who, request });
                let (workflow, run) = (row.get(4)?, row.get(5)?);
                let detail: String = row.get(6)?;
                Ok(event_kind(&kind).and_then(|kind| {
                    Ok(Event {
                        at_ms,
                        kind,
                        by,
                        workflow,
                        run,
                        detail: serde_json::from_str(&detail).map_err(unavailable)?,
                    })
                }))
            });
            let rows = rows.map_err(unavailable)?;
            all(rows)
        };
        self.0.read(read).await
    }
}
