use std::{
    path::PathBuf,
    sync::{Arc, Mutex},
    time::Duration,
};

use crate::support::*;
use nessa_workflows::{
    application::{
        AnswerProblem, ChangeProblem, DoesForm, Keep, RunProblem, StepProblem, StepStanding,
        WorkflowStore,
    },
    domain::{
        gaps::Missing,
        life::{End, LifeRefusal, Standing},
        route::Way,
        workflow::Workflow,
    },
};
use nessa_workflows_keel::WorkflowDatabase;
use serde_json::{json, Value};

fn ran(way: Way, gave: Value, tries: u32) -> StepStanding {
    StepStanding::Ran { way, gave, tries }
}

fn whole() -> Workflow {
    let steps = vec![
        script("find", r#"{"age": 12}"#),
        choice("old", "false"),
        script("credit", "1"),
        agent("read"),
        ask("sure"),
        agent("refund"),
        script("kind", "2"),
        script("sheet", "given"),
    ];
    let links = [
        "start find",
        "find old",
        "old credit yes",
        "old read no",
        "read sure",
        "sure refund yes",
        "sure kind no",
        "refund sheet",
        "kind sheet",
        "credit sheet",
    ];
    made(steps, &links)
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_workflow_008_yes_and_no() {
    for (yes, taken, passed) in [(true, "refund", "kind"), (false, "kind", "refund")] {
        let folder = private_folder();
        let desk = desk(folder.path(), TestAgents::new(Sessions::default()));
        let run = desk.started(&whole()).await;
        let look = desk.until(&run, is_asking("sure")).await;
        assert_eq!(look.run.life.standing(), Standing::Open);
        assert_eq!(standings(&look)["refund"], &StepStanding::Next);
        let answered = desk
            .workflows
            .answer(asker(), &run, &step_id("sure"), yes)
            .await;
        assert_eq!(answered, Ok(()));
        let look = desk.ended(&run).await;
        let steps = standings(&look);
        assert_eq!(look.run.life.standing(), Standing::Ended(End::Done));
        assert!(matches!(steps[taken], StepStanding::Ran { .. }));
        assert_eq!(steps[passed], &StepStanding::PassedBy);
        assert_eq!(steps["credit"], &StepStanding::PassedBy);
        let StepStanding::Ran { gave, .. } = steps["sheet"] else {
            panic!("{steps:?}");
        };
        assert_eq!(gave["start"], json!({ "amount": 84 }));
        assert_eq!(gave["steps"]["find"], json!({ "age": 12 }));
        assert_eq!(gave["steps"]["sure"], json!(yes));
        assert_eq!(gave["steps"].get(passed), None);
        assert_eq!(gave["now"], look.run.begun_at_ms);
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_workflow_008_answered_twice() {
    let folder = private_folder();
    let agents = TestAgents::new(Sessions::default());
    agents.hold("refund/1");
    let desk = desk(folder.path(), agents.clone());
    let run = desk.started(&whole()).await;
    desk.until(&run, is_asking("sure")).await;
    let answer = |yes| desk.workflows.answer(asker(), &run, desk_step(), yes);
    assert_eq!(answer(true).await, Ok(()));
    assert_eq!(answer(true).await, Ok(()));
    assert_eq!(answer(false).await, Err(AnswerProblem::AnsweredAlready));
    desk.until(&run, is_now("refund")).await;
    assert_eq!(answer(true).await, Ok(()));
    assert_eq!(answer(false).await, Err(AnswerProblem::AnsweredAlready));
    agents.let_go("refund/1");
    desk.ended(&run).await;
    let told = desk.told().await;
    let answers = told.iter().filter(|told| told[0] == "Answered");
    assert_eq!(answers.count(), 1);
}

fn desk_step() -> &'static nessa_workflows::domain::workflow::StepId {
    static SURE: std::sync::OnceLock<nessa_workflows::domain::workflow::StepId> =
        std::sync::OnceLock::new();
    SURE.get_or_init(|| step_id("sure"))
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_workflow_008_not_a_question_and_not_asked_yet() {
    let folder = private_folder();
    let agents = TestAgents::new(Sessions::default());
    agents.hold("read/1");
    let desk = desk(folder.path(), agents.clone());
    let run = desk.started(&whole()).await;
    desk.until(&run, is_now("read")).await;
    for (step, refused) in [
        ("find", AnswerProblem::NotAsked),
        ("read", AnswerProblem::NotAsked),
        ("sure", AnswerProblem::NotAsked),
        ("gone", AnswerProblem::NotFound),
    ] {
        let answered = desk
            .workflows
            .answer(asker(), &run, &step_id(step), true)
            .await;
        assert_eq!(answered, Err(refused), "{step}");
    }
    let (other, sure) = (run_id("other"), step_id("sure"));
    let nobody = desk.workflows.answer(asker(), &other, &sure, true);
    assert_eq!(nobody.await, Err(AnswerProblem::NotFound));
}

struct Death {
    file: PathBuf,
    sessions: Sessions,
}

#[test]
fn spec_workflow_007_died_at_every_write() {
    let folder = private_folder();
    let kept: Arc<Mutex<Vec<Death>>> = Arc::default();
    let agents = TestAgents::new(Sessions::default());
    let copy = {
        let (kept, agents, from) = (kept.clone(), agents.clone(), file(folder.path()));
        let into = folder.path().to_owned();
        Arc::new(move || {
            let mut kept = kept.lock().unwrap();
            let place = into.join(format!("death-{}", kept.len()));
            std::fs::create_dir(&place).unwrap();
            std::fs::copy(&from, file(&place)).unwrap();
            let sessions = agents.seen();
            kept.push(Death {
                file: file(&place),
                sessions,
            });
        })
    };
    let finish = |desk: Desk| async move {
        let run = run_id("run");
        let asking = is_asking("sure");
        let ended = |look: &nessa_workflows::application::RunLook| !look.run.life.is_looked_after();
        let look = desk.until(&run, |look| asking(look) || ended(look)).await;
        if !ended(&look) {
            let answered = desk
                .workflows
                .answer(asker(), &run, &step_id("sure"), true)
                .await;
            assert_eq!(answered, Ok(()));
        }
        let look = desk.ended(&run).await;
        (look.run.life, look.steps, desk.told().await)
    };
    let alone = || {
        let mut runtime = tokio::runtime::Builder::new_multi_thread();
        runtime.worker_threads(2).enable_all().build().unwrap()
    };
    let database = WorkflowDatabase::open_watched(&file(folder.path()), copy).unwrap();
    let whole_run = alone().block_on(async {
        let desk = desk_over(database, agents.clone());
        desk.started(&whole()).await;
        finish(desk).await
    });
    assert_eq!(whole_run.0.standing(), Standing::Ended(End::Done));
    assert_eq!(agents.seen().begun, ["read/1", "refund/1"]);

    let deaths = std::mem::take(&mut *kept.lock().unwrap());
    let while_it_went = deaths.len() - 2;
    assert!(while_it_went > 10, "{while_it_went}");
    let mut gone_on = 0;
    for (at, death) in deaths.into_iter().enumerate().skip(1) {
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let private = std::fs::Permissions::from_mode(0o700);
            std::fs::set_permissions(death.file.parent().unwrap(), private).unwrap();
        }
        let agents = TestAgents::new(death.sessions);
        let again = alone().block_on(async {
            let desk = desk(death.file.parent().unwrap(), agents.clone());
            gone_on += desk.workflows.go_on_with_all().await.unwrap();
            finish(desk).await
        });
        assert_eq!(again.0, whole_run.0, "write {at}");
        assert_eq!(again.1, whole_run.1, "write {at}");
        assert_eq!(again.2, whole_run.2, "write {at}");
        assert_eq!(agents.seen().begun, ["read/1", "refund/1"], "write {at}");
    }
    assert_eq!(gone_on, while_it_went);
}

#[test]
fn spec_workflow_007_a_question_waits_over_a_restart() {
    let folder = private_folder();
    let alone = || tokio::runtime::Runtime::new().unwrap();
    let first = TestAgents::new(Sessions::default());
    let run = alone().block_on(async {
        let desk = desk(folder.path(), first.clone());
        let run = desk.started(&whole()).await;
        desk.until(&run, is_asking("sure")).await;
        run
    });
    let second = TestAgents::new(first.seen());
    alone().block_on(async {
        let desk = desk(folder.path(), second.clone());
        assert_eq!(desk.workflows.go_on_with_all().await, Ok(1));
        desk.until(&run, is_asking("sure")).await;
        let answered = desk
            .workflows
            .answer(asker(), &run, &step_id("sure"), false)
            .await;
        assert_eq!(answered, Ok(()));
        let look = desk.ended(&run).await;
        assert_eq!(look.run.life.standing(), Standing::Ended(End::Done));
    });
    assert_eq!(second.seen().asked, first.seen().asked);
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_workflow_009_stop_during_an_agent() {
    let folder = private_folder();
    let agents = TestAgents::new(Sessions::default());
    agents.hold("read/1");
    *agents.refuses_to_stop.lock().unwrap() = 1;
    let desk = desk(folder.path(), agents.clone());
    let run = desk.started(&whole()).await;
    desk.until(&run, is_now("read")).await;
    assert_eq!(desk.workflows.stop(asker(), &run).await, Ok(()));
    let look = desk.ended(&run).await;
    assert_eq!(look.run.life.standing(), Standing::Ended(End::Stopped));
    assert_eq!(standings(&look)["read"], &StepStanding::CutOff);
    assert_eq!(standings(&look)["refund"], &StepStanding::Next);
    assert!(agents.seen().stopped.contains("read/1"));
    let told = desk.told().await;
    let last = json!({
        "end": "stopped", "agentsLeft": [], "before": "stopping", "after": "stopped", "tries": 1
    });
    assert_eq!(told[told.len() - 1], json!(["Ended", null, "run", last]));
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_workflow_009_an_agent_that_never_stops_is_told() {
    let folder = private_folder();
    let agents = TestAgents::new(Sessions::default());
    agents.hold("read/1");
    *agents.refuses_to_stop.lock().unwrap() = u32::MAX;
    let desk = desk(folder.path(), agents.clone());
    let run = desk.started(&whole()).await;
    desk.until(&run, is_now("read")).await;
    assert_eq!(desk.workflows.stop(asker(), &run).await, Ok(()));
    desk.ended(&run).await;
    let told = desk.told().await;
    assert_eq!(told[told.len() - 1][3]["agentsLeft"], json!(["read"]));
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_workflow_009_stop_while_asking() {
    let folder = private_folder();
    let desk = desk(folder.path(), TestAgents::new(Sessions::default()));
    let run = desk.started(&whole()).await;
    desk.until(&run, is_asking("sure")).await;
    assert_eq!(desk.workflows.stop(asker(), &run).await, Ok(()));
    assert_eq!(desk.workflows.stop(asker(), &run).await, Ok(()));
    let look = desk.ended(&run).await;
    assert_eq!(look.run.life.standing(), Standing::Ended(End::Stopped));
    let answered = desk
        .workflows
        .answer(asker(), &run, &step_id("sure"), true)
        .await;
    assert_eq!(answered, Err(AnswerProblem::NotAsked));
}

#[test]
fn spec_workflow_009_stopped_over_a_restart() {
    let folder = private_folder();
    let alone = || tokio::runtime::Runtime::new().unwrap();
    for begun in [false, true] {
        let folder = folder.path().join(begun.to_string());
        std::fs::create_dir(&folder).unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&folder, std::fs::Permissions::from_mode(0o700)).unwrap();
        }
        let agents = TestAgents::new(Sessions::default());
        agents.hold("read/1");
        let run = run_id("run");
        alone().block_on(async {
            let desk = desk(&folder, agents.clone());
            if begun {
                desk.started(&whole()).await;
                desk.until(&run, |_| !agents.seen().begun.is_empty()).await;
            } else {
                let saved = desk
                    .workflows
                    .save(asker(), &refunds(), &whole(), None, Keep::Kept)
                    .await;
                desk.store
                    .begin(new_run("run", saved.unwrap()))
                    .await
                    .unwrap();
            }
        });
        alone().block_on(async {
            let desk = desk(&folder, agents.clone());
            desk.store.ask_stop(&run, &by_whom(ME)).await.unwrap();
            assert_eq!(desk.workflows.go_on_with_all().await, Ok(1));
            let look = desk.ended(&run).await;
            assert_eq!(look.run.life.standing(), Standing::Ended(End::Stopped));
        });
        assert_eq!(agents.seen().stopped.contains("read/1"), begun);
        assert_eq!(agents.seen().begun.is_empty(), !begun);
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_workflow_009_stop_an_ended_run() {
    let folder = private_folder();
    let desk = desk(folder.path(), TestAgents::new(Sessions::default()));
    let run = desk
        .started(&made(vec![script("a", "1")], &["start a"]))
        .await;
    let look = desk.ended(&run).await;
    assert_eq!(standings(&look)["a"], &ran(Way::Next, json!(1), 1));
    let refused = RunProblem::Life(LifeRefusal::AlreadyEnded(End::Done));
    assert_eq!(desk.workflows.stop(asker(), &run).await, Err(refused));
    let refused = RunProblem::Life(LifeRefusal::DidNotFail(End::Done));
    assert_eq!(desk.workflows.try_again(asker(), &run).await, Err(refused));
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_workflow_010_a_failure_says_why_and_is_tried_again() {
    let folder = private_folder();
    let agents = TestAgents::new(Sessions::default());
    agents.hold("beside/1");
    agents.hold("fails/1");
    agents.fail("fails/1");
    let desk = desk(folder.path(), agents.clone());
    let steps = vec![
        agent("first"),
        agent("fails"),
        agent("beside"),
        script("last", "3"),
    ];
    let links = [
        "start first",
        "first fails",
        "first beside",
        "fails last",
        "beside last",
    ];
    let run = desk.started(&made(steps, &links)).await;
    desk.until(&run, |look| is_now("beside")(look) && is_now("fails")(look))
        .await;
    let refused = RunProblem::Life(LifeRefusal::StillGoing);
    assert_eq!(desk.workflows.try_again(asker(), &run).await, Err(refused));
    agents.let_go("fails/1");
    let look = desk.ended(&run).await;
    let steps = standings(&look);
    assert_eq!(look.run.life.standing(), Standing::Ended(End::Failed));
    let why = StepProblem::AgentFailed("it gave up".into());
    assert_eq!(steps["fails"], &StepStanding::Failed(why));
    assert_eq!(steps["beside"], &StepStanding::CutOff);
    assert!(agents.seen().stopped.contains("beside/1"));

    assert_eq!(desk.workflows.try_again(asker(), &run).await, Ok(()));
    let look = desk.ended(&run).await;
    assert_eq!(look.run.life.standing(), Standing::Ended(End::Done));
    assert_eq!(look.run.life.tries(), 2);
    let begun = agents.seen().begun;
    assert_eq!(
        begun
            .iter()
            .filter(|name| name.starts_with("first"))
            .count(),
        1
    );
    assert!(begun.contains(&"fails/2".into()) && begun.contains(&"beside/2".into()));
    let sessions = look.steps.iter().map(|step| step.session.as_deref());
    let expected = [
        None,
        Some("first/1"),
        Some("fails/2"),
        Some("beside/2"),
        None,
    ];
    assert_eq!(sessions.collect::<Vec<_>>(), expected);
}

#[test]
fn spec_workflow_010_tried_again_over_a_restart() {
    let folder = private_folder();
    let alone = || tokio::runtime::Runtime::new().unwrap();
    let agents = TestAgents::new(Sessions::default());
    agents.fail("a/1");
    let run = alone().block_on(async {
        let desk = desk(folder.path(), agents.clone());
        let run = desk.started(&made(vec![agent("a")], &["start a"])).await;
        desk.ended(&run).await;
        desk.store.try_again(&run, &by_whom(ME)).await.unwrap();
        run
    });
    alone().block_on(async {
        let desk = desk(folder.path(), agents.clone());
        assert_eq!(desk.workflows.go_on_with_all().await, Ok(1));
        let look = desk.ended(&run).await;
        assert_eq!(look.run.life.standing(), Standing::Ended(End::Done));
    });
    assert_eq!(agents.seen().begun, ["a/1", "a/2"]);
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_workflow_005_a_run_is_refused() {
    let folder = private_folder();
    let desk = desk(folder.path(), TestAgents::new(Sessions::default()));
    let unfinished = made(vec![choice("old", "true")], &["start old"]);
    let saved = desk
        .workflows
        .save(asker(), &refunds(), &unfinished, None, Keep::Kept)
        .await;
    assert_eq!(saved, Ok(1));
    let Err(RunProblem::Gaps(gaps)) = desk.workflows.start(new_run("run", 1)).await else {
        panic!("it ran");
    };
    let missing: Vec<_> = gaps.iter().map(|gap| gap.missing).collect();
    assert_eq!(missing, [Missing::YesLeadsNowhere, Missing::NoLeadsNowhere]);
    let look = desk.workflows.look(me(), &run_id("run")).await;
    assert_eq!(look, Err(RunProblem::NotFound));
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_workflow_006_saves_name_the_revision_they_change() {
    let folder = private_folder();
    let desk = desk(folder.path(), TestAgents::new(Sessions::default()));
    let (id, workflow) = (refunds(), whole());
    let save = |over| {
        desk.workflows
            .save(asker(), &id, &workflow, over, Keep::Kept)
    };
    let moved = |now| Err(ChangeProblem::RevisionMoved { now });
    assert_eq!(save(Some(1)).await, moved(None));
    assert_eq!(save(None).await, Ok(1));
    assert_eq!(save(None).await, moved(Some(1)));
    assert_eq!(save(Some(1)).await, Ok(2));
    assert_eq!(save(Some(1)).await, moved(Some(2)));
    let kept = desk.workflows.workflow(me(), &id).await.unwrap();
    assert_eq!((kept.revision, kept.workflow), (2, whole()));
    let refused = desk.workflows.start(new_run("run", 1)).await;
    assert_eq!(refused, Err(RunProblem::RevisionMoved { now: Some(2) }));
    assert_eq!(desk.workflows.list(me()).await.unwrap()[0].name, "Refunds");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_run_started_twice_is_one_run() {
    let folder = private_folder();
    let desk = desk(folder.path(), TestAgents::new(Sessions::default()));
    let run = desk.started(&whole()).await;
    let again = desk.workflows.start(new_run("run", 1)).await.unwrap();
    assert_eq!(again.id, run);
    let mut other = new_run("run", 1);
    other.input = json!(1);
    let refused = desk.workflows.start(other).await;
    assert_eq!(refused, Err(RunProblem::RunIdTaken));
    assert_eq!(
        desk.workflows
            .runs(me(), &refunds())
            .await
            .unwrap()
            .newest
            .len(),
        1
    );
    let mut large = new_run("large", 1);
    large.input = json!("x".repeat(16 * 1024));
    let refused = desk.workflows.start(large).await;
    assert_eq!(refused, Err(RunProblem::InputTooLarge));
}

#[tokio::test(flavor = "multi_thread")]
async fn at_most_twenty_runs_go_at_once() {
    let folder = private_folder();
    let desk = desk(folder.path(), TestAgents::new(Sessions::default()));
    let first = desk.started(&whole()).await;
    for at in 1..20 {
        let started = desk.workflows.start(new_run(&format!("run{at}"), 1)).await;
        assert!(started.is_ok(), "{started:?}");
    }
    let past = || desk.workflows.start(new_run("past", 1));
    assert_eq!(past().await, Err(RunProblem::TooManyRuns));
    desk.until(&first, is_asking("sure")).await;
    desk.workflows.stop(asker(), &first).await.unwrap();
    desk.ended(&first).await;
    assert!(past().await.is_ok());
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_workflow_013_a_run_is_going_and_nothing_left() {
    let folder = private_folder();
    let desk = desk(folder.path(), TestAgents::new(Sessions::default()));
    let run = desk.started(&whole()).await;
    let id = refunds();
    let delete = || desk.workflows.delete(asker(), &id);
    assert_eq!(delete().await, Err(ChangeProblem::RunsGoing));
    desk.until(&run, is_asking("sure")).await;
    desk.workflows.stop(asker(), &run).await.unwrap();
    desk.ended(&run).await;
    assert_eq!(delete().await, Ok(()));
    assert_eq!(delete().await, Err(ChangeProblem::NotFound));
    let look = desk.workflows.look(me(), &run).await;
    assert_eq!(look, Err(RunProblem::NotFound));
    let raw = nessa_local_database::rusqlite::Connection::open(file(folder.path())).unwrap();
    for table in ["workflows", "runs", "answers", "engine_runs"] {
        let count = format!("SELECT count(*) FROM {table}");
        let left: u32 = raw.query_row(&count, [], |row| row.get(0)).unwrap();
        assert_eq!(left, 0, "{table}");
    }
    let saved = desk
        .workflows
        .save(asker(), &id, &whole(), None, Keep::Kept)
        .await;
    let again = desk.workflows.start(new_run("run", saved.unwrap())).await;
    assert_eq!(again.map(|run| run.id), Err(RunProblem::RunIdTaken));
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_workflow_012_each_change() {
    let folder = private_folder();
    let agents = TestAgents::new(Sessions::default());
    agents.fail("refund/1");
    let desk = desk(folder.path(), agents);
    let run = desk.started(&whole()).await;
    desk.until(&run, is_asking("sure")).await;
    let sure = step_id("sure");
    desk.workflows
        .answer(&asked_by(ME, "pe_other"), &run, &sure, true)
        .await
        .unwrap();
    desk.ended(&run).await;
    desk.workflows.try_again(asker(), &run).await.unwrap();
    desk.ended(&run).await;
    desk.workflows.delete(asker(), &refunds()).await.unwrap();
    let ended = |end, before, tries| json!({ "end": end, "agentsLeft": [], "before": before, "after": end, "tries": tries });
    let expected = [
        json!(["Saved", ME, null, { "before": null, "after": 1 }]),
        json!(["Started", ME, "run", { "revision": 1 }]),
        json!(["Answered", "pe_other", "run", { "step": "sure", "yes": true }]),
        json!(["Ended", null, "run", ended("failed", "open", 1)]),
        json!(["TriedAgain", ME, "run", { "before": "failed", "after": "open", "tries": 2 }]),
        json!(["Ended", null, "run", ended("done", "open", 2)]),
        json!(["Deleted", ME, null, { "before": 1, "runs": 1 }]),
    ];
    assert_eq!(desk.told().await, expected);
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_workflow_012_no_record_no_change() {
    let folder = private_folder();
    let desk = desk(folder.path(), TestAgents::new(Sessions::default()));
    let run = desk.started(&whole()).await;
    desk.until(&run, is_asking("sure")).await;
    let raw = nessa_local_database::rusqlite::Connection::open(file(folder.path())).unwrap();
    let refuse =
        "CREATE TRIGGER full BEFORE INSERT ON events BEGIN SELECT RAISE(ABORT, 'full'); END";
    raw.execute_batch(refuse).unwrap();
    let workflows = &desk.workflows;
    let saved = workflows
        .save(asker(), &refunds(), &whole(), Some(1), Keep::Kept)
        .await;
    assert!(matches!(saved, Err(ChangeProblem::Unavailable(_))));
    let started = workflows.start(new_run("other", 1)).await;
    assert!(matches!(started, Err(RunProblem::Unavailable(_))));
    let answered = workflows
        .answer(asker(), &run, &step_id("sure"), true)
        .await;
    assert!(matches!(answered, Err(AnswerProblem::Unavailable(_))));
    let stopped = workflows.stop(asker(), &run).await;
    assert!(matches!(stopped, Err(RunProblem::Unavailable(_))));
    raw.execute_batch("DROP TRIGGER full").unwrap();
    assert_eq!(
        workflows.workflow(me(), &refunds()).await.unwrap().revision,
        1
    );
    assert_eq!(
        workflows.runs(me(), &refunds()).await.unwrap().newest.len(),
        1
    );
    let look = workflows.look(me(), &run).await.unwrap();
    assert_eq!(look.run.life.standing(), Standing::Open);
    assert_eq!(standings(&look)["sure"], &StepStanding::Asking);
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_workflow_011_not_yes_or_no() {
    let folder = private_folder();
    let desk = desk(folder.path(), TestAgents::new(Sessions::default()));
    let steps = vec![choice("so", "1"), step("stop", DoesForm::Stop)];
    let links = ["start so", "so stop yes", "so stop no"];
    let run = desk.started(&made(steps, &links)).await;
    let look = desk.ended(&run).await;
    let why = StepStanding::Failed(StepProblem::NotYesOrNo);
    assert_eq!(standings(&look)["so"], &why);
    assert_eq!(standings(&look)["stop"], &StepStanding::Next);
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_workflow_014_another_person() {
    let folder = private_folder();
    let desk = desk(folder.path(), TestAgents::new(Sessions::default()));
    let run = desk.started(&whole()).await;
    desk.until(&run, is_asking("sure")).await;
    let other = asked_by("pe_other", "pe_other");
    let (id, sure, workflows) = (refunds(), step_id("sure"), &desk.workflows);
    assert_eq!(workflows.list(&other.owner).await, Ok(Vec::new()));
    let missing = Err(ChangeProblem::NotFound);
    assert_eq!(workflows.workflow(&other.owner, &id).await, missing);
    assert_eq!(
        workflows.delete(&other, &id).await,
        Err(ChangeProblem::NotFound)
    );
    let missing = Err(RunProblem::NotFound);
    assert_eq!(workflows.runs(&other.owner, &id).await, missing);
    assert_eq!(
        workflows.look(&other.owner, &run).await,
        Err(RunProblem::NotFound)
    );
    assert_eq!(
        workflows.stop(&other, &run).await,
        Err(RunProblem::NotFound)
    );
    assert_eq!(
        workflows.try_again(&other, &run).await,
        Err(RunProblem::NotFound)
    );
    let answered = workflows.answer(&other, &run, &sure, true).await;
    assert_eq!(answered, Err(AnswerProblem::NotFound));
    let mut taken = new_run("run", 1);
    taken.owner = other.owner.clone();
    assert_eq!(workflows.start(taken).await, Err(RunProblem::NotFound));

    assert_eq!(
        workflows
            .save(&other, &id, &whole(), None, Keep::Kept)
            .await,
        Ok(1)
    );
    let mut taken = new_run("run", 1);
    taken.owner = other.owner.clone();
    assert_eq!(workflows.start(taken).await, Err(RunProblem::RunIdTaken));
    assert_eq!(workflows.delete(&other, &id).await, Ok(()));
    assert_eq!(workflows.list(me()).await.unwrap().len(), 1);
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_workflow_015_too_many_workflows() {
    let folder = private_folder();
    let desk = desk(folder.path(), TestAgents::new(Sessions::default()));
    let named = |number: usize| nessa_workflows::domain::WorkflowId::new(format!("w{number}"));
    let save = async |number: usize, over: Option<u64>| {
        let (id, workflow) = (named(number).unwrap(), whole());
        desk.workflows
            .save(asker(), &id, &workflow, over, Keep::Kept)
            .await
    };
    for number in 0..200 {
        assert_eq!(save(number, None).await, Ok(1));
    }
    assert_eq!(save(200, None).await, Err(ChangeProblem::TooManyWorkflows));
    assert_eq!(save(0, Some(1)).await, Ok(2));
    let first = named(1).unwrap();
    assert_eq!(desk.workflows.delete(asker(), &first).await, Ok(()));
    assert_eq!(save(200, None).await, Ok(1));
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_workflow_009_stop_while_the_engine_opens_a_run() {
    let folder = private_folder();
    let slow = Arc::new(|| std::thread::sleep(Duration::from_millis(250)));
    let database = WorkflowDatabase::open_watched(&file(folder.path()), slow).unwrap();
    let agents = TestAgents::new(Sessions::default());
    let desk = desk_over(database, agents.clone());
    let run = desk.started(&whole()).await;
    tokio::time::sleep(Duration::from_millis(100)).await;
    assert_eq!(desk.workflows.stop(asker(), &run).await, Ok(()));
    let look = desk.ended(&run).await;
    assert_eq!(look.run.life.standing(), Standing::Ended(End::Stopped));
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_workflow_009_stopped_before_it_was_tried_again() {
    let folder = private_folder();
    let agents = TestAgents::new(Sessions::default());
    agents.fail("read/1");
    let before = desk(folder.path(), agents.clone());
    let run = before.started(&whole()).await;
    before.ended(&run).await;
    let by = by_whom(ME);
    before.store.try_again(&run, &by).await.unwrap();
    before.store.ask_stop(&run, &by).await.unwrap();
    before.workflows.go_on_with_all().await.unwrap();
    let look = before.ended(&run).await;
    assert_eq!(look.run.life.standing(), Standing::Ended(End::Stopped));
    assert_eq!(agents.seen().begun, ["read/1"]);
    assert_eq!(look.steps[4].session.as_deref(), Some("read/1"));
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_workflow_010_only_so_many_are_tried_again() {
    let folder = private_folder();
    let agents = TestAgents::new(Sessions::default());
    agents.fail("read/1");
    let desk = desk(folder.path(), agents.clone());
    let failed = desk.started(&whole()).await;
    desk.ended(&failed).await;
    for number in 0..20 {
        let run = new_run(&format!("open{number}"), 1);
        desk.store.begin(run).await.unwrap();
    }
    let refused = desk.workflows.try_again(asker(), &failed).await;
    assert_eq!(refused, Err(RunProblem::TooManyRuns));
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_workflow_011_a_value_too_deep_to_read_again_fails_its_step() {
    let folder = private_folder();
    let desk = desk(folder.path(), TestAgents::new(Sessions::default()));
    let deep = format!("{}1{}", "[".repeat(126), "]".repeat(126));
    let steps = vec![script("deep", &deep), script("after", "1")];
    let run = desk
        .started(&made(steps, &["start deep", "deep after"]))
        .await;
    let look = desk.ended(&run).await;
    assert_eq!(look.run.life.standing(), Standing::Ended(End::Failed));
    let failed = StepStanding::Failed(StepProblem::NotJson);
    assert_eq!(standings(&look)["deep"], &failed);
}
