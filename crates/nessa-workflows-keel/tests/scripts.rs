use std::{
    collections::BTreeMap,
    path::PathBuf,
    time::{Duration, Instant},
};

use nessa_workflows::application::{Given, ScriptWork, Scripts, StepProblem};
use nessa_workflows_keel::{ProcessScripts, ScriptLimits};
use serde_json::{json, Value};

fn scripts(limits: ScriptLimits) -> ProcessScripts {
    let program = PathBuf::from(env!("CARGO_BIN_EXE_nessa-workflow-script"));
    ProcessScripts::new(program, limits)
}

async fn run_with(limits: ScriptLimits, code: &str) -> Result<Value, StepProblem> {
    let order = json!({ "age": 12, "who": "Maya \u{2028} \"é\"" });
    let given = Given {
        start: json!({ "amount": 84 }),
        steps: BTreeMap::from([("find".into(), order)]),
        now: 1_798_000_000_000,
    };
    let code = code.into();
    scripts(limits).run(ScriptWork { code, given }).await
}

async fn run(code: &str) -> Result<Value, StepProblem> {
    run_with(ScriptLimits::default(), code).await
}

#[tokio::test]
async fn a_script_gets_what_was_given_and_gives_json() {
    let old = run("({ start, steps }) => start.amount > 50 && steps.find.age <= 30").await;
    assert_eq!(old, Ok(json!(true)));
    let who = run("({ steps }) => ({ who: steps.find.who, list: [1, null] }) // why").await;
    assert_eq!(
        who,
        Ok(json!({ "who": "Maya \u{2028} \"é\"", "list": [1, null] }))
    );
    assert_eq!(run("() => {}").await, Ok(Value::Null));
}

#[tokio::test]
async fn spec_workflow_011_the_same_every_time() {
    let code = "() => [Date.now(), new Date().getTime(), Date().length > 0, +new Date(5),
        new Date() instanceof Date, new (new Date(1).constructor)().getTime(), typeof Math.random]";
    let first = run(code).await;
    let now = 1_798_000_000_000_u64;
    let expected = json!([now, now, true, 5, true, now, "undefined"]);
    assert_eq!(first, Ok(expected));
    assert_eq!(run(code).await, first);
}

#[tokio::test]
async fn spec_workflow_011_nothing_outside() {
    let code = "() => Object.getOwnPropertyNames(globalThis).filter((name) =>
        /^(fetch|require|process|import|std|os|print|console|performance|scriptArgs|bjson|setTimeout)$/.test(name))";
    assert_eq!(run(code).await, Ok(json!([])));
}

#[tokio::test]
async fn spec_workflow_011_each_limit() {
    let short = ScriptLimits {
        time: Duration::from_millis(500),
        ..ScriptLimits::default()
    };
    let begun = Instant::now();
    let slow = run_with(short, "() => { for (;;); }").await;
    assert_eq!(slow, Err(StepProblem::ScriptTooSlow));
    assert!(begun.elapsed() < Duration::from_secs(5));
    let big = run("() => { const all = []; for (;;) all.push('x'.repeat(1 << 20) + all.length) }");
    assert_eq!(big.await, Err(StepProblem::ScriptTooBig));
    let fits = 16 * 1024 - 2;
    assert!(run(&format!("() => 'x'.repeat({fits})")).await.is_ok());
    let past = run(&format!("() => 'x'.repeat({fits} + 1)")).await;
    assert_eq!(past, Err(StepProblem::GaveTooMuch));
    let deep = run("() => { const f = () => f() + 1; return f() }").await;
    assert!(matches!(deep, Err(StepProblem::ScriptThrew(_))), "{deep:?}");
}

#[tokio::test]
async fn a_script_that_goes_wrong_says_why() {
    let threw = |why: &str| Err(StepProblem::ScriptThrew(why.into()));
    assert_eq!(
        run("() => { throw new Error('no order') }").await,
        threw("no order")
    );
    assert_eq!(run("() => { throw 'no order' }").await, threw("no order"));
    let odd = run("() => { throw { message: 1 } }").await;
    assert!(matches!(odd, Err(StepProblem::ScriptThrew(_))), "{odd:?}");
    let missing = run("({ steps }) => steps.gone.age").await;
    assert!(
        matches!(missing, Err(StepProblem::ScriptThrew(_))),
        "{missing:?}"
    );
    let unreadable = run("() => {{").await;
    assert!(
        matches!(unreadable, Err(StepProblem::ScriptThrew(_))),
        "{unreadable:?}"
    );
    assert_eq!(run("async () => 1").await, Err(StepProblem::NotJson));
    let circle = run("() => { const a = {}; a.a = a; return a }").await;
    assert!(
        matches!(circle, Err(StepProblem::ScriptThrew(_))),
        "{circle:?}"
    );
}

#[cfg(unix)]
#[tokio::test]
async fn spec_workflow_011_ended_from_outside_it_runs_again() {
    use std::os::unix::fs::PermissionsExt;
    let folder = tempfile::tempdir().unwrap();
    let (program, once) = (folder.path().join("script"), folder.path().join("once"));
    let (once, real) = (once.display(), env!("CARGO_BIN_EXE_nessa-workflow-script"));
    let ends_once = format!(
        "#!/bin/sh\nif [ ! -e {once} ]; then : > {once}; kill -TERM $$; fi\nexec {real} \"$@\"\n"
    );
    std::fs::write(&program, ends_once).unwrap();
    std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o700)).unwrap();
    let scripts = ProcessScripts::new(program, ScriptLimits::default());
    let given = Given {
        start: Value::Null,
        steps: BTreeMap::new(),
        now: 0,
    };
    let code = "() => 1".into();
    assert_eq!(scripts.run(ScriptWork { code, given }).await, Ok(json!(1)));
}

#[tokio::test]
async fn a_program_that_is_not_there_is_told() {
    let scripts = ProcessScripts::new("/nowhere/nessa".into(), ScriptLimits::default());
    let given = Given {
        start: Value::Null,
        steps: BTreeMap::new(),
        now: 0,
    };
    let code = "() => 1".into();
    let ran = scripts.run(ScriptWork { code, given }).await;
    assert_eq!(ran, Err(StepProblem::ScriptsUnavailable));
}
