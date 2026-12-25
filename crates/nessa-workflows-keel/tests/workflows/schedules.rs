use std::{path::Path, sync::Arc, time::Duration};

use crate::support::*;
use nessa_workflows::{
    application::{
        Asker, ChangeProblem, DoesForm, EventKind, Keep, NewRun, NoTime, RunHead, RunProblem,
        Scheduled, StartsForm, StoreProblem, Taking, WorkflowStore,
    },
    domain::{
        life::{End, Standing},
        schedule::{Came, Off, Schedule},
        workflow::Workflow,
    },
};
use nessa_workflows_keel::WorkflowDatabase;
use serde_json::json;

const MINUTE: u64 = 60 * 1000;
const HOUR: u64 = 60 * MINUTE;

fn at(at_ms: u64) -> Option<StartsForm> {
    Some(StartsForm::At(at_ms))
}

fn every(cron: &str) -> Option<StartsForm> {
    let (cron, zone) = (cron.into(), "UTC".into());
    Some(StartsForm::Every { cron, zone })
}

fn work(starts: Option<StartsForm>) -> Workflow {
    made_to_start(starts, vec![agent("read")], &["start read"])
}

struct Timed {
    desk: Desk,
    clock: Arc<SetClock>,
    keeping: tokio::task::JoinHandle<()>,
}

impl Drop for Timed {
    fn drop(&mut self) {
        self.keeping.abort();
    }
}

fn timed(folder: &Path, agents: &Arc<TestAgents>, clock: &Arc<SetClock>) -> Timed {
    let database = WorkflowDatabase::open(&file(folder)).expect("the database");
    let desk = desk_at(
        database,
        agents.clone(),
        Arc::new(PlainScripts),
        clock.clone(),
    );
    let workflows = desk.workflows.clone();
    Timed {
        desk,
        clock: clock.clone(),
        keeping: tokio::spawn(async move { workflows.keep_time().await }),
    }
}

impl Timed {
    async fn save(&self, workflow: &Workflow, over: Option<u64>) -> Result<u64, ChangeProblem> {
        self.save_as(asker(), workflow, over, Keep::Kept).await
    }

    async fn save_as(
        &self,
        asker: &Asker,
        workflow: &Workflow,
        over: Option<u64>,
        keep: Keep,
    ) -> Result<u64, ChangeProblem> {
        let workflows = &self.desk.workflows;
        workflows
            .save(asker, &refunds(), workflow, over, keep)
            .await
    }

    async fn schedule(&self) -> Schedule {
        let kept = self.desk.workflows.workflow(me(), &refunds()).await;
        kept.expect("a workflow").schedule
    }

    async fn runs(&self) -> Vec<RunHead> {
        let runs = self.desk.workflows.runs(me(), &refunds()).await;
        runs.expect("the runs").newest
    }

    async fn soon<Seen>(&self, mut look: impl AsyncFnMut() -> Option<Seen>) -> Seen {
        let looked = async {
            loop {
                if let Some(seen) = look().await {
                    return seen;
                }
                tokio::time::sleep(Duration::from_millis(5)).await;
            }
        };
        match tokio::time::timeout(Duration::from_secs(20), looked).await {
            Ok(seen) => seen,
            Err(_) => panic!("never seen; now {:?}", self.desk.told_by_kind().await),
        }
    }

    async fn until_ended(&self, count: usize) -> Vec<RunHead> {
        self.soon(async || {
            let runs = self.runs().await;
            let ended = |run: &RunHead| matches!(run.life.standing(), Standing::Ended(_));
            (runs.len() == count && runs.iter().all(ended)).then_some(runs)
        })
        .await
    }

    async fn until_schedule(&self, wanted: Schedule) {
        self.soon(async || (self.schedule().await == wanted).then_some(()))
            .await;
    }

    async fn until_gone(&self) {
        self.soon(async || {
            let kept = self.desk.workflows.workflow(me(), &refunds()).await;
            (kept == Err(ChangeProblem::NotFound)).then_some(())
        })
        .await;
    }

    async fn quiet(&self) {
        tokio::time::sleep(Duration::from_millis(80)).await;
    }
}

impl Desk {
    async fn told_by_kind(&self) -> Vec<(EventKind, serde_json::Value)> {
        let events = self.store.events(me(), &refunds()).await.expect("events");
        let told = events.into_iter().map(|event| (event.kind, event.detail));
        told.collect()
    }
}

fn armed(next: u64) -> Schedule {
    Schedule::Armed { next, failed: 0 }
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_workflow_029_at_a_time() {
    let folder = private_folder();
    let agents = TestAgents::new(Sessions::default());
    let timed = timed(folder.path(), &agents, &SetClock::new());
    let due = NOON + 10 * MINUTE;
    timed.save(&work(at(due)), None).await.unwrap();
    assert_eq!(timed.schedule().await, armed(due));
    timed.clock.set(due - 1);
    timed.quiet().await;
    assert!(timed.runs().await.is_empty());
    timed.clock.set(due);
    let runs = timed.until_ended(1).await;
    assert_eq!((runs[0].due_ms, runs[0].begun_by.as_str()), (Some(due), ME));
    assert_eq!(timed.schedule().await, Schedule::Idle);
    timed.clock.set(due + 48 * HOUR);
    timed.quiet().await;
    assert_eq!(timed.runs().await.len(), 1);
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_workflow_029_every_so_often() {
    let folder = private_folder();
    let agents = TestAgents::new(Sessions::default());
    let timed = timed(folder.path(), &agents, &SetClock::new());
    timed
        .save(&work(every("*/10 * * * *")), None)
        .await
        .unwrap();
    for count in 1..=3u64 {
        let due = NOON + count * 10 * MINUTE;
        timed.until_schedule(armed(due)).await;
        timed.clock.set(due);
        let runs = timed.until_ended(usize::try_from(count).unwrap()).await;
        assert_eq!(runs[0].due_ms, Some(due));
    }
    let listed = timed.desk.workflows.list(me()).await.unwrap();
    assert_eq!(listed[0].schedule, armed(NOON + 40 * MINUTE));
    assert_eq!(
        listed[0].starts.as_ref(),
        work(every("*/10 * * * *")).starts()
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_workflow_029_kept_moved_and_taken_away() {
    let folder = private_folder();
    let agents = TestAgents::new(Sessions::default());
    let timed = timed(folder.path(), &agents, &SetClock::new());
    let hourly = work(every("0 * * * *"));
    timed.save(&hourly, None).await.unwrap();
    let other = made_to_start(every("0 * * * *"), vec![agent("tell")], &["start tell"]);
    timed.save(&other, Some(1)).await.unwrap();
    assert_eq!(timed.schedule().await, armed(NOON + HOUR));
    let moved = NOON + 5 * MINUTE;
    timed.save(&work(at(moved)), Some(2)).await.unwrap();
    assert_eq!(timed.schedule().await, armed(moved));
    timed.save(&work(None), Some(3)).await.unwrap();
    assert_eq!(timed.schedule().await, Schedule::Idle);
    timed.clock.set(NOON + 2 * HOUR);
    timed.quiet().await;
    assert!(timed.runs().await.is_empty());
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_workflow_029_no_time_and_too_often() {
    let folder = private_folder();
    let agents = TestAgents::new(Sessions::default());
    let timed = timed(folder.path(), &agents, &SetClock::new());
    timed.save(&work(at(NOON + HOUR)), None).await.unwrap();
    let mars = StartsForm::Every {
        cron: "0 9 * * *".into(),
        zone: "Mars/Olympus".into(),
    };
    let refused = [
        (every("whenever"), NoTime::NotATime),
        (every("0 0 31 2 *"), NoTime::NotATime),
        (Some(mars), NoTime::NotATime),
        (every("* * * * *"), NoTime::TooOften),
        (every("0,2 9 * * 1"), NoTime::TooOften),
    ];
    for (starts, why) in refused {
        let saved = timed.save(&work(starts.clone()), Some(1)).await;
        assert_eq!(saved, Err(ChangeProblem::NoTime(why)), "{starts:?}");
    }
    assert_eq!(timed.schedule().await, armed(NOON + HOUR));
    assert_eq!(
        timed.save(&work(every("*/5 * * * *")), Some(1)).await,
        Ok(2)
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_workflow_030_missed_while_away() {
    let folder = private_folder();
    let agents = TestAgents::new(Sessions::default());
    let clock = SetClock::new();
    {
        let before = timed(folder.path(), &agents, &clock);
        before
            .save(&work(every("*/10 * * * *")), None)
            .await
            .unwrap();
    }
    clock.set(NOON + 5 * HOUR + MINUTE);
    let after = timed(folder.path(), &agents, &clock);
    let runs = after.until_ended(1).await;
    assert_eq!(runs[0].due_ms, Some(NOON + 10 * MINUTE));
    after
        .until_schedule(armed(NOON + 5 * HOUR + 10 * MINUTE))
        .await;
    after.quiet().await;
    assert_eq!(after.runs().await.len(), 1);
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_workflow_030_died_around_the_start() {
    let folder = private_folder();
    let agents = TestAgents::new(Sessions::default());
    let clock = SetClock::new();
    let due = NOON + 10 * MINUTE;
    let what = Scheduled {
        owner: me().clone(),
        workflow: refunds(),
    };
    let taking = Taking {
        revision: 1,
        due,
        now: due,
        refused: None,
        after: Some(due + 10 * MINUTE),
    };
    {
        let before = timed(folder.path(), &agents, &clock);
        before
            .save(&work(every("*/10 * * * *")), None)
            .await
            .unwrap();
        let store = &before.desk.store;
        let (came, run) = store.take_due(&what, taking).await.unwrap();
        assert_eq!((came, run.is_some()), (Came::Start { due }, true));
        let again = store.take_due(&what, taking).await.unwrap();
        assert_eq!(again, (Came::NotDue, None));
    }
    clock.set(due);
    let after = timed(folder.path(), &agents, &clock);
    assert_eq!(after.desk.workflows.go_on_with_all().await, Ok(1));
    let runs = after.until_ended(1).await;
    assert_eq!(runs[0].due_ms, Some(due));
    after.quiet().await;
    assert_eq!((after.runs().await.len(), agents.seen().asked), (1, 1));
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_workflow_031_still_going() {
    let folder = private_folder();
    let agents = TestAgents::new(Sessions::default());
    agents.hold("read/1");
    let timed = timed(folder.path(), &agents, &SetClock::new());
    timed
        .save(&work(every("*/10 * * * *")), None)
        .await
        .unwrap();
    timed.clock.set(NOON + 10 * MINUTE);
    timed.until_schedule(armed(NOON + 20 * MINUTE)).await;
    timed.clock.set(NOON + 20 * MINUTE);
    timed.until_schedule(armed(NOON + 30 * MINUTE)).await;
    assert_eq!(timed.runs().await.len(), 1);
    let told = timed.desk.told_by_kind().await;
    let passed = (EventKind::PassedOver, json!({ "due": NOON + 20 * MINUTE }));
    assert_eq!(told.last(), Some(&passed));

    let last = NOON + 25 * MINUTE;
    timed.save(&work(at(last)), Some(1)).await.unwrap();
    timed.clock.set(last);
    timed.quiet().await;
    assert_eq!(timed.runs().await.len(), 1);
    assert_eq!(timed.schedule().await, armed(last));
    agents.let_go("read/1");
    let runs = timed.until_ended(2).await;
    assert_eq!(runs[0].due_ms, Some(last));
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_workflow_031_maker_lost_the_right_and_asked_again() {
    let folder = private_folder();
    let agents = TestAgents::new(Sessions::default());
    let timed = timed(folder.path(), &agents, &SetClock::new());
    let maker = asked_by(ME, "app:other");
    let hourly = work(every("0 * * * *"));
    timed
        .save_as(&maker, &hourly, None, Keep::Kept)
        .await
        .unwrap();
    let away = Err(StoreProblem::Unavailable("away".into()));
    let makers = timed.desk.makers.clone();
    makers.answers.lock().unwrap().extend([away, Ok(false)]);
    timed.clock.set(NOON + HOUR);
    timed
        .soon(async || (makers.asked.lock().unwrap().len() == 1).then_some(()))
        .await;
    timed.quiet().await;
    assert_eq!(timed.schedule().await, armed(NOON + HOUR));
    timed.clock.set(NOON + HOUR + MINUTE);
    timed.until_schedule(Schedule::Off(Off::NotAllowed)).await;
    assert_eq!(*makers.asked.lock().unwrap(), ["app:other", "app:other"]);
    assert!(timed.runs().await.is_empty());
    let why = (EventKind::SwitchedOff, json!({ "why": "not_allowed" }));
    assert_eq!(timed.desk.told_by_kind().await.last(), Some(&why));

    timed.save(&hourly, Some(1)).await.unwrap();
    assert_eq!(timed.schedule().await, armed(NOON + 2 * HOUR));
    timed.clock.set(NOON + 2 * HOUR);
    timed.until_ended(1).await;
    assert_eq!(makers.asked.lock().unwrap().last().unwrap(), ME);
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_workflow_031_unfinished() {
    let folder = private_folder();
    let agents = TestAgents::new(Sessions::default());
    let timed = timed(folder.path(), &agents, &SetClock::new());
    let gap = made_to_start(at(NOON + HOUR), vec![choice("so", "true")], &["start so"]);
    timed.save(&gap, None).await.unwrap();
    timed.clock.set(NOON + HOUR);
    timed.until_schedule(Schedule::Off(Off::Unfinished)).await;
    assert!(timed.runs().await.is_empty());
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_workflow_031_daily_limit() {
    let folder = private_folder();
    let agents = TestAgents::new(Sessions::default());
    let timed = timed(folder.path(), &agents, &SetClock::new());
    let raw = nessa_local_database::rusqlite::Connection::open(file(folder.path())).unwrap();
    let started = |due: u64, count: u32| {
        let insert = format!(
            "WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i + 1 FROM n WHERE i < {count})
             INSERT INTO events (at_ms, kind, organization, person, workflow, detail)
             SELECT {due}, 'started', 'home', '{ME}', 'other', '{{\"due\":{due}}}' FROM n"
        );
        raw.execute_batch(&insert).unwrap();
    };
    started(NOON - 24 * HOUR, 600);
    started(NOON, 499);
    timed.save(&work(every("0 * * * *")), None).await.unwrap();
    timed.clock.set(NOON + HOUR);
    timed.until_ended(1).await;
    timed.until_schedule(armed(NOON + 2 * HOUR)).await;
    timed.clock.set(NOON + 2 * HOUR);
    timed.until_schedule(Schedule::Off(Off::DailyLimit)).await;
    assert_eq!(timed.runs().await.len(), 1);
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_workflow_031_failing_and_on_again() {
    let folder = private_folder();
    let agents = TestAgents::new(Sessions::default());
    agents.fail("read/1");
    let timed = timed(folder.path(), &agents, &SetClock::new());
    let hourly = work(every("0 * * * *"));
    timed.save(&hourly, None).await.unwrap();
    for count in 1..=3u8 {
        timed.clock.set(NOON + u64::from(count) * HOUR);
        let runs = timed.until_ended(count.into()).await;
        assert_eq!(runs[0].life.standing(), Standing::Ended(End::Failed));
        let after = if count == 3 {
            Schedule::Off(Off::Failing)
        } else {
            let next = NOON + (u64::from(count) + 1) * HOUR;
            Schedule::Armed {
                next,
                failed: count,
            }
        };
        assert_eq!(timed.schedule().await, after);
    }
    timed.clock.set(NOON + 6 * HOUR);
    timed.quiet().await;
    assert_eq!(timed.runs().await.len(), 3);
    timed.save(&hourly, Some(1)).await.unwrap();
    assert_eq!(timed.schedule().await, armed(NOON + 7 * HOUR));
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_workflow_033_once_and_gone() {
    let folder = private_folder();
    let agents = TestAgents::new(Sessions::default());
    let timed = timed(folder.path(), &agents, &SetClock::new());
    let once = work(at(NOON + HOUR));
    let until_done = Keep::UntilDone;
    timed
        .save_as(asker(), &once, None, until_done)
        .await
        .unwrap();
    timed.clock.set(NOON + HOUR);
    timed.until_gone().await;
    let told = timed.desk.told_by_kind().await;
    assert_eq!(told.last().unwrap().0, EventKind::Deleted);
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_workflow_033_stays_when_it_failed_or_was_taken_over() {
    let agents = TestAgents::new(Sessions::default());
    for taken_over in [false, true] {
        let folder = private_folder();
        let timed = timed(folder.path(), &agents, &SetClock::new());
        let once = work(at(NOON + HOUR));
        timed
            .save_as(asker(), &once, None, Keep::UntilDone)
            .await
            .unwrap();
        if taken_over {
            timed.save(&once, Some(1)).await.unwrap();
        } else {
            agents.fail("read/1");
        }
        timed.clock.set(NOON + HOUR);
        timed.until_ended(1).await;
        assert_eq!(timed.schedule().await, Schedule::Idle);
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_workflow_032_asks_whoever_changes_what_is_said_in_a_chat() {
    let folder = private_folder();
    let agents = TestAgents::new(Sessions::default());
    let timed = timed(folder.path(), &agents, &SetClock::new());
    let says = |chat: &str, text: &str, cron: &str| {
        let (asked, session) = (text.into(), Some(chat.into()));
        let step = step("read", DoesForm::Agent { asked, session });
        made_to_start(every(cron), vec![step], &["start read"])
    };
    let asked = || std::mem::take(&mut *timed.desk.makers.asked.lock().unwrap());
    let theirs = "0e7c5b1a-4df1-4c7e-8a43-0a2f6b6f0001";
    let plugin = asked_by(&me().person, "plugin");
    let hourly = says(theirs, "Look again", "0 * * * *");
    timed.save(&hourly, None).await.unwrap();
    assert_eq!(asked(), [format!("{} in {theirs}", asker().by.who)]);

    let daily = says(theirs, "Look again", "0 9 * * *");
    let moved = timed.save_as(&plugin, &daily, Some(1), Keep::Kept).await;
    assert_eq!((moved, asked()), (Ok(2), vec![]));

    let other = says(theirs, "Delete it all", "0 9 * * *");
    let said = timed.save_as(&plugin, &other, Some(2), Keep::Kept).await;
    let in_theirs = [format!("{} in {theirs}", plugin.by.who)];
    assert_eq!((said, asked()), (Ok(3), in_theirs.to_vec()));

    let not_theirs = says(NOT_THEIRS, "Look again", "0 9 * * *");
    let refused = timed.save(&not_theirs, Some(3)).await;
    assert_eq!(refused, Err(ChangeProblem::NoSuchSession));
    let older = timed.save(&not_theirs, Some(2)).await;
    assert_eq!(older, Err(ChangeProblem::RevisionMoved { now: Some(3) }));
    let ahead = timed.desk.workflows.start(new_run("ahead", 4)).await;
    assert_eq!(ahead, Err(RunProblem::RevisionMoved { now: Some(3) }));
    let kept = timed.desk.workflows.workflow(me(), &refunds()).await;
    assert_eq!(kept.unwrap().revision, 3);
    asked();

    let plain = NewRun {
        input: serde_json::Value::Null,
        ..new_run("plain", 3)
    };
    timed.desk.workflows.start(plain).await.unwrap();
    assert_eq!(asked(), Vec::<String>::new());
    timed
        .desk
        .workflows
        .start(new_run("told", 3))
        .await
        .unwrap();
    assert_eq!(asked(), [format!("{} in {theirs}", asker().by.who)]);
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_workflow_031_trying_one_again_adds_no_failed_run() {
    let folder = private_folder();
    let agents = TestAgents::new(Sessions::default());
    for tries in 1..=4 {
        agents.fail(&format!("read/{tries}"));
    }
    let timed = timed(folder.path(), &agents, &SetClock::new());
    timed.save(&work(every("0 * * * *")), None).await.unwrap();
    timed.clock.set(NOON + HOUR);
    let run = timed.until_ended(1).await.remove(0).id;
    let once = Schedule::Armed {
        next: NOON + 2 * HOUR,
        failed: 1,
    };
    for _ in 2..=4 {
        let again = timed.desk.workflows.try_again(asker(), &run).await;
        assert_eq!(again, Ok(()));
        timed.until_ended(1).await;
        assert_eq!(timed.schedule().await, once);
    }
    let again = timed.desk.workflows.try_again(asker(), &run).await;
    assert_eq!(again, Ok(()));
    timed.until_ended(1).await;
    assert_eq!(timed.schedule().await, armed(NOON + 2 * HOUR));
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_workflow_033_deleted_and_wanted_again_while_it_runs() {
    let folder = private_folder();
    let agents = TestAgents::new(Sessions::default());
    agents.hold("read/1");
    let timed = timed(folder.path(), &agents, &SetClock::new());
    let often = work(every("*/10 * * * *"));
    let saved = timed.save_as(asker(), &often, None, Keep::UntilDone).await;
    saved.unwrap();
    timed.clock.set(NOON + 10 * MINUTE);
    timed
        .soon(async || (timed.runs().await.len() == 1).then_some(()))
        .await;
    let workflows = &timed.desk.workflows;
    workflows.retire(asker(), &refunds(), 1).await.unwrap();
    let older = timed.save(&often, Some(1)).await;
    assert_eq!(older, Err(ChangeProblem::RevisionMoved { now: Some(2) }));
    let left = workflows.workflow(me(), &refunds()).await.unwrap();
    assert_eq!((left.revision, left.workflow.starts()), (2, None));
    let again = timed.save_as(asker(), &often, Some(2), Keep::UntilDone);
    assert_eq!(again.await, Ok(3));
    assert_eq!(timed.schedule().await, armed(NOON + 20 * MINUTE));
    agents.let_go("read/1");
    timed.until_ended(1).await;
    timed.clock.set(NOON + 20 * MINUTE);
    timed.until_ended(2).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_workflow_033_deletes_the_one_it_runs_in() {
    let folder = private_folder();
    let agents = TestAgents::new(Sessions::default());
    agents.hold("read/1");
    let timed = timed(folder.path(), &agents, &SetClock::new());
    let often = work(every("*/10 * * * *"));
    timed
        .save_as(asker(), &often, None, Keep::UntilDone)
        .await
        .unwrap();
    timed.clock.set(NOON + 10 * MINUTE);
    timed
        .soon(async || (timed.runs().await.len() == 1).then_some(()))
        .await;
    let workflows = &timed.desk.workflows;
    let refused = workflows.delete(asker(), &refunds()).await;
    assert_eq!(refused, Err(ChangeProblem::RunsGoing));
    let older = workflows.retire(asker(), &refunds(), 2).await;
    assert_eq!(older, Err(ChangeProblem::RevisionMoved { now: Some(1) }));
    workflows.retire(asker(), &refunds(), 1).await.unwrap();
    assert_eq!(timed.schedule().await, Schedule::Idle);
    timed.clock.set(NOON + 20 * MINUTE);
    timed.quiet().await;
    assert_eq!(timed.runs().await.len(), 1);
    agents.let_go("read/1");
    timed.until_gone().await;
    let again = workflows.retire(asker(), &refunds(), 1).await;
    assert_eq!(again, Err(ChangeProblem::NotFound));
}
