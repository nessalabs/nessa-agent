#![cfg(target_os = "linux")]

use std::{
    sync::Arc,
    time::{Duration, Instant, UNIX_EPOCH},
};

use nessa_compute::{
    application::{Action, Compute, Initiator},
    domain::{
        Command, ComputeError, GroupName, GroupRequest, Job, JobName, JobRead, JobState, Machine,
        Refusal, MOST_OUTPUT_BYTES,
    },
    infrastructure::memory::{MemoryAudit, MemoryProvider, SHAPE},
};
use tempfile::TempDir;

struct World {
    homes: TempDir,
    provider: Arc<MemoryProvider>,
    audit: Arc<MemoryAudit>,
    compute: Compute,
    machine: Machine,
}

fn by() -> Initiator {
    Initiator::Person("saurav".to_owned())
}

async fn world() -> World {
    let homes = tempfile::tempdir().unwrap();
    let provider = Arc::new(MemoryProvider::new(homes.path().to_owned()));
    let audit = Arc::new(MemoryAudit::default());
    let compute = Compute::new(provider.clone(), audit.clone());
    let ask = GroupRequest {
        name: GroupName::parse("one").unwrap(),
        size: 1,
        shape: SHAPE.to_owned(),
        region: None,
        image: None,
        time: Duration::from_secs(600),
    };
    let group = compute.start(&ask, &by(), UNIX_EPOCH).await.unwrap();
    World {
        homes,
        provider,
        audit,
        compute,
        machine: group.machines[0].clone(),
    }
}

impl World {
    async fn start(&self, name: &str, script: &str) -> Result<Job, ComputeError> {
        self.compute
            .start_job(&self.machine, &JobName::parse(name).unwrap(), script, &by())
            .await
    }

    async fn until(&self, job: &Job, wanted: impl Fn(&JobRead) -> bool) -> JobRead {
        let deadline = Instant::now() + Duration::from_secs(20);
        loop {
            let read = self.compute.read_job(job, 0, usize::MAX).await.unwrap();
            if wanted(&read) {
                return read;
            }
            assert!(Instant::now() < deadline, "{read:?}");
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    }

    async fn run(&self, script: &str) -> String {
        let command = Command::new(script, Vec::new(), Duration::from_secs(20)).unwrap();
        let end = self
            .compute
            .run(&self.machine, &command, &by())
            .await
            .unwrap();
        String::from_utf8(end.stdout.bytes).unwrap()
    }
}

fn ended(read: &JobRead) -> bool {
    read.state != JobState::Running
}

#[tokio::test]
async fn spec_compute_007_a_job_outlives_the_call_and_tells_how_it_ended() {
    let world = world().await;
    let script = "echo \"it's $HOME\"; echo two >&2; while [ ! -e go ]; do sleep 0.05; done; echo last; exit 7";
    let job = world.start("train", script).await.unwrap();
    let running = world
        .until(&job, |read| read.output.ends_with(b"two\n"))
        .await;
    assert_eq!(running.state, JobState::Running);
    world.run("touch \"$HOME/go\"").await;
    let end = world.until(&job, ended).await;
    assert_eq!(end.state, JobState::Ended(7));
    let home = world.homes.path().join(world.machine.id.as_str());
    assert_eq!(
        String::from_utf8(end.output.clone()).unwrap(),
        format!("it's {}\ntwo\nlast\n", home.display())
    );
    assert_eq!(end.output_bytes, end.output.len() as u64);
    let rest = world
        .compute
        .read_job(&job, end.output_bytes - 5, usize::MAX)
        .await
        .unwrap();
    assert_eq!(rest.output, b"last\n");
    let past = world
        .compute
        .read_job(&job, end.output_bytes, usize::MAX)
        .await;
    assert_eq!(past.unwrap().output, b"");
}

#[tokio::test]
async fn spec_compute_007_output_is_read_in_bounded_parts() {
    let world = world().await;
    let size = MOST_OUTPUT_BYTES as u64 + 5_000;
    let script = format!("head -c {size} /dev/zero | tr '\\0' '\\377'");
    let job = world.start("noise", &script).await.unwrap();
    let first = world.until(&job, ended).await;
    assert_eq!(first.output_bytes, size);
    assert!(first.output.len() < MOST_OUTPUT_BYTES);
    let rest = world
        .compute
        .read_job(&job, first.output.len() as u64, usize::MAX)
        .await
        .unwrap();
    assert_eq!((first.output.len() + rest.output.len()) as u64, size);
    assert!(rest.output.iter().all(|byte| *byte == 0xff));
}

#[tokio::test]
async fn spec_compute_008_starting_a_job_again_runs_it_once() {
    let world = world().await;
    let script = "echo ran >>\"$HOME/ran\"";
    let job = world.start("train", script).await.unwrap();
    world.until(&job, ended).await;
    let (one, two) = tokio::join!(world.start("train", script), world.start("train", script));
    assert_eq!((one.unwrap(), two.unwrap()), (job.clone(), job));
    assert_eq!(world.run("cat \"$HOME/ran\"").await, "ran\n");
    assert_eq!(
        world.start("train", "echo other").await,
        Err(Refusal::JobDiffers.into())
    );
    assert_eq!(world.run("ls -A \"$HOME/.nessa/jobs\"").await, "train\n");
}

#[tokio::test]
async fn spec_compute_008_racing_starts_run_a_job_once() {
    let world = world().await;
    let script = "echo ran >>\"$HOME/ran\"";
    let (a, b, c) = tokio::join!(
        world.start("train", script),
        world.start("train", script),
        world.start("train", script)
    );
    let job = a.unwrap();
    assert!(b.is_ok() && c.is_ok());
    world.until(&job, ended).await;
    assert_eq!(world.run("cat \"$HOME/ran\"").await, "ran\n");
}

#[tokio::test]
async fn spec_compute_009_a_stop_ends_everything_the_job_started() {
    let world = world().await;
    let script = "trap '' TERM; sleep 300 & echo $! >\"$HOME/child\"; sleep 300";
    let job = world.start("train", script).await.unwrap();
    world
        .run("while [ ! -s \"$HOME/child\" ]; do sleep 0.05; done")
        .await;
    world.compute.stop_job(&job, &by()).await.unwrap();
    let read = world.compute.read_job(&job, 0, usize::MAX).await.unwrap();
    assert_eq!(read.state, JobState::Stopped);
    let child = world
        .run("p=$(cat \"$HOME/child\"); cut -d' ' -f3 /proc/$p/stat 2>/dev/null || echo gone")
        .await;
    assert!(["gone\n", "Z\n"].contains(&child.as_str()), "{child:?}");
    world.compute.stop_job(&job, &by()).await.unwrap();
}

#[tokio::test]
async fn spec_compute_009_a_job_that_ended_stays_ended() {
    let world = world().await;
    let job = world.start("train", "exit 0").await.unwrap();
    world.until(&job, ended).await;
    world.compute.stop_job(&job, &by()).await.unwrap();
    let read = world.compute.read_job(&job, 0, usize::MAX).await.unwrap();
    assert_eq!(read.state, JobState::Ended(0));
}

#[tokio::test]
async fn spec_compute_009_a_killed_or_unknown_job_says_so() {
    let world = world().await;
    let job = world.start("train", "sleep 300").await.unwrap();
    world
        .run("read -r pid rest <\"$HOME/.nessa/jobs/train/pid\"; kill -s KILL -- \"-$pid\"")
        .await;
    assert_eq!(world.until(&job, ended).await.state, JobState::Lost);
    let unknown = Job {
        name: JobName::parse("nothing").unwrap(),
        ..job
    };
    assert_eq!(
        world.compute.read_job(&unknown, 0, usize::MAX).await,
        Err(ComputeError::NotFound)
    );
    assert_eq!(
        world.compute.stop_job(&unknown, &by()).await,
        Err(ComputeError::NotFound)
    );
}

impl World {
    async fn state(&self, job: &Job) -> JobState {
        self.compute
            .read_job(job, 0, usize::MAX)
            .await
            .unwrap()
            .state
    }

    async fn alive(&self, file: &str) -> bool {
        let script = format!(
            "p=$(cat \"$HOME/{file}\"); cut -d' ' -f3 /proc/$p/stat 2>/dev/null || echo gone"
        );
        !["gone\n", "Z\n"].contains(&self.run(&script).await.as_str())
    }
}

#[tokio::test]
async fn spec_compute_008_a_cut_script_never_runs() {
    let world = world().await;
    let script = "echo ran >\"$HOME/ran\"; rm -rf \"$HOME/run\"";
    world.provider.cut_next_input(20);
    assert!(matches!(
        world.start("train", script).await,
        Err(ComputeError::Unavailable(_))
    ));
    assert_eq!(world.run("ls \"$HOME\"").await, "");
    let job = world.start("train", script).await.unwrap();
    assert_eq!(world.until(&job, ended).await.state, JobState::Ended(0));
}

#[tokio::test]
async fn spec_compute_009_what_a_job_left_behind_is_ended_too() {
    let world = world().await;
    let script = "sleep 300 & echo $! >\"$HOME/child\"";
    let job = world.start("train", script).await.unwrap();
    assert_eq!(world.until(&job, ended).await.state, JobState::Ended(0));
    assert!(world.alive("child").await);
    world.compute.stop_job(&job, &by()).await.unwrap();
    assert!(!world.alive("child").await);
    assert_eq!(world.state(&job).await, JobState::Ended(0));
}

#[tokio::test]
async fn spec_compute_009_a_stop_before_the_job_runs_keeps_it_from_running() {
    let world = world().await;
    world
        .run("mkdir -p \"$HOME/.nessa/jobs/train\"; echo 'echo ran >\"$HOME/ran\"' >\"$HOME/.nessa/jobs/train/script\"")
        .await;
    let job = Job {
        machine: world.machine.clone(),
        name: JobName::parse("train").unwrap(),
    };
    world.compute.stop_job(&job, &by()).await.unwrap();
    assert_eq!(world.state(&job).await, JobState::Stopped);
    let leader = include_str!("../src/application/jobs/start.sh");
    let from = leader.find("setsid").unwrap();
    let to = leader.find("elif").unwrap();
    let late = format!(
        "folder=\"$HOME/.nessa/jobs/train\"\n{}wait",
        &leader[from..to]
    );
    world.run(&late).await;
    assert_eq!(world.state(&job).await, JobState::Stopped);
    assert_eq!(world.run("ls \"$HOME\"").await, "");
}

#[tokio::test]
async fn spec_compute_009_another_process_is_never_taken_for_the_job() {
    let world = world().await;
    let job = world.start("train", "sleep 300").await.unwrap();
    let kept = "$HOME/.nessa/jobs/train/pid";
    world
        .run(&format!(
            "cp \"{kept}\" \"$HOME/pid\"; cut -d' ' -f1 \"{kept}\" >\"$HOME/leader\""
        ))
        .await;
    for other in ["{ print $1, $2, \"boot\" }", "{ print $1, $2 + 1, $3 }"] {
        world
            .run(&format!("awk '{other}' \"$HOME/pid\" >\"{kept}\""))
            .await;
        assert_eq!(world.state(&job).await, JobState::Lost, "{other}");
        world.compute.stop_job(&job, &by()).await.unwrap();
        assert!(world.alive("leader").await, "{other}");
        world.run("rm \"$HOME/.nessa/jobs/train/stopped\"").await;
    }
    world.run(&format!("cp \"$HOME/pid\" \"{kept}\"")).await;
    assert_eq!(world.state(&job).await, JobState::Running);
    world.compute.stop_job(&job, &by()).await.unwrap();
    assert!(!world.alive("leader").await);
}

#[tokio::test]
async fn spec_compute_006_commands_and_jobs_are_recorded_with_who_asked() {
    let world = world().await;
    let before = world.audit.events().len();
    world.run("exit 0").await;
    let job = world.start("train", "sleep 300").await.unwrap();
    world.compute.stop_job(&job, &by()).await.unwrap();
    let events = world.audit.events().split_off(before);
    let actions: Vec<Action> = events.iter().map(|event| event.action.clone()).collect();
    let name = job.name.clone();
    assert_eq!(
        actions,
        [
            Action::CommandAsked,
            Action::CommandEnded(0),
            Action::JobStartAsked(name.clone()),
            Action::JobStarted(name.clone()),
            Action::JobStopped(name),
        ]
    );
    for event in &events {
        assert_eq!((&event.by, &event.group), (&by(), &world.machine.group));
        assert_eq!(event.machines, std::slice::from_ref(&world.machine.id));
    }
    let done = |audit: &ComputeError| matches!(audit, ComputeError::AuditFailed { cause: Some(cause), .. } if matches!(**cause, ComputeError::Uncertain(_)));
    world.audit.fail_after(1);
    let started = world.start("told", "exit 0").await;
    assert!(done(&started.unwrap_err()));
    let nothing = Command::new("exit 0", Vec::new(), Duration::from_secs(5)).unwrap();
    world.audit.fail_after(1);
    let ran = world.compute.run(&world.machine, &nothing, &by()).await;
    assert!(done(&ran.unwrap_err()));
    world.audit.fail(true);
    let unrecorded = world.start("other", "echo ran >\"$HOME/ran\"").await;
    assert!(matches!(
        unrecorded,
        Err(ComputeError::AuditFailed { cause: None, .. })
    ));
    let asked = Command::new(
        "echo ran >\"$HOME/ran\"",
        Vec::new(),
        Duration::from_secs(5),
    );
    let ran = world
        .compute
        .run(&world.machine, &asked.unwrap(), &by())
        .await;
    assert!(ran.is_err());
    world.audit.fail(false);
    assert_eq!(world.run("ls \"$HOME\"").await, "");
}
