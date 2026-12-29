use super::*;
use crate::domain::TaskInitiator;

struct Finding(watch::Sender<Option<OsString>>);
#[async_trait::async_trait]
impl LaunchSearchPath for Finding {
    async fn search_path(&self) -> Option<OsString> {
        let mut found = self.0.subscribe();
        let found = found.wait_for(Option::is_some).await.unwrap();
        found.clone()
    }
}

fn runner(environment: Vec<(OsString, OsString)>) -> (Arc<ShepherdBackgroundTasks>, Arc<Finding>) {
    let finding = Arc::new(Finding(watch::channel(None).0));
    let runner = ShepherdBackgroundTasks::new(
        shepherd::SupervisorBuilder::new().build(),
        environment,
        finding.clone(),
        Arc::new(shepherd::SystemClock),
    );
    (Arc::new(runner), finding)
}

fn started(
    runner: &Arc<ShepherdBackgroundTasks>,
    stop: watch::Receiver<Option<TaskStop>>,
) -> tokio::task::JoinHandle<TaskOutcome> {
    let runner = runner.clone();
    tokio::spawn(async move {
        let command = BackgroundCommand::new("printf %s \"$PATH\"", 20).unwrap();
        let folder = BackgroundTarget::Local(std::env::temp_dir().to_str().unwrap().into());
        runner.run(command, folder, stop).await
    })
}

#[tokio::test]
async fn spec_hostrt_011_a_task_waits_for_the_search_path_and_runs_with_it() {
    let (runner, finding) = runner(Vec::new());
    let (_stop, stop) = watch::channel(None);
    let task = started(&runner, stop);
    tokio::time::sleep(Duration::from_millis(50)).await;
    assert!(!task.is_finished());
    finding
        .0
        .send_replace(Some("/login/bin:/usr/bin:/bin".into()));
    assert_eq!(task.await.unwrap().stdout, "/login/bin:/usr/bin:/bin");
}

#[tokio::test]
async fn spec_hostrt_011_a_task_with_its_own_path_does_not_wait() {
    let (runner, _finding) = runner(vec![("PATH".into(), "/own/bin".into())]);
    let (_stop, stop) = watch::channel(None);
    assert_eq!(started(&runner, stop).await.unwrap().stdout, "/own/bin");
}

#[tokio::test]
async fn spec_hostrt_011_a_task_stopped_while_it_waits_never_starts() {
    let (runner, finding) = runner(Vec::new());
    let (stop, stopping) = watch::channel(None);
    let task = started(&runner, stopping);
    while finding.0.receiver_count() == 0 {
        tokio::task::yield_now().await;
    }
    let by = TaskInitiator::new("nessa".into(), "gateway".into(), "stop".into()).unwrap();
    stop.send_replace(Some(TaskStop::GatewayStopped(by)));
    let outcome = task.await.unwrap();
    assert_eq!(outcome.cause, TaskCause::Cancelled);
    assert_eq!(outcome.os_pid, None);
}

#[tokio::test]
async fn spec_hostrt_011_a_task_stopped_as_the_search_path_arrives_never_starts() {
    for _ in 0..32 {
        let (runner, finding) = runner(Vec::new());
        let (stop, stopping) = watch::channel(None);
        let task = started(&runner, stopping);
        while finding.0.receiver_count() == 0 {
            tokio::task::yield_now().await;
        }
        let by = TaskInitiator::new("nessa".into(), "gateway".into(), "stop".into()).unwrap();
        finding.0.send_replace(Some("/login/bin".into()));
        stop.send_replace(Some(TaskStop::GatewayStopped(by)));
        let outcome = task.await.unwrap();
        assert_eq!(outcome.cause, TaskCause::Cancelled);
        assert_eq!(outcome.scope, None, "nothing was handed to the supervisor");
    }
}
