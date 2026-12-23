#![cfg(target_os = "linux")]

use std::{
    sync::Arc,
    time::{Duration, Instant, UNIX_EPOCH},
};

use nessa_compute::{
    application::{Compute, Initiator},
    domain::{
        Command, ComputeError, GroupName, GroupRequest, Job, JobName, JobRead, JobState, Machine,
        Refusal, MOST_OUTPUT_BYTES,
    },
    infrastructure::memory::{MemoryAudit, MemoryProvider, SHAPE},
};
use tempfile::TempDir;

struct World {
    homes: TempDir,
    compute: Compute,
    machine: Machine,
}

async fn world() -> World {
    let homes = tempfile::tempdir().unwrap();
    let compute = Compute::new(
        Arc::new(MemoryProvider::new(homes.path().to_owned())),
        Arc::new(MemoryAudit::default()),
    );
    let ask = GroupRequest {
        name: GroupName::parse("one").unwrap(),
        size: 1,
        shape: SHAPE.to_owned(),
        region: None,
        image: None,
        time: Duration::from_secs(600),
    };
    let group = compute
        .start(&ask, &Initiator("test".to_owned()), UNIX_EPOCH)
        .await
        .unwrap();
    World {
        homes,
        compute,
        machine: group.machines[0].clone(),
    }
}

impl World {
    async fn start(&self, name: &str, script: &str) -> Result<Job, ComputeError> {
        self.compute
            .start_job(&self.machine, &JobName::parse(name).unwrap(), script)
            .await
    }

    async fn until(&self, job: &Job, wanted: impl Fn(&JobRead) -> bool) -> JobRead {
        let deadline = Instant::now() + Duration::from_secs(20);
        loop {
            let read = self.compute.read_job(job, 0).await.unwrap();
            if wanted(&read) {
                return read;
            }
            assert!(Instant::now() < deadline, "{read:?}");
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    }

    async fn run(&self, script: &str) -> String {
        let command = Command::new(script, Vec::new(), Duration::from_secs(20)).unwrap();
        let end = self.compute.run(&self.machine, &command).await.unwrap();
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
        .read_job(&job, end.output_bytes - 5)
        .await
        .unwrap();
    assert_eq!(rest.output, b"last\n");
    let past = world.compute.read_job(&job, end.output_bytes).await;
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
        .read_job(&job, first.output.len() as u64)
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
    world.compute.stop_job(&job).await.unwrap();
    let read = world.compute.read_job(&job, 0).await.unwrap();
    assert_eq!(read.state, JobState::Stopped);
    let child = world
        .run("p=$(cat \"$HOME/child\"); cut -d' ' -f3 /proc/$p/stat 2>/dev/null || echo gone")
        .await;
    assert!(["gone\n", "Z\n"].contains(&child.as_str()), "{child:?}");
    world.compute.stop_job(&job).await.unwrap();
}

#[tokio::test]
async fn spec_compute_009_a_job_that_ended_stays_ended() {
    let world = world().await;
    let job = world.start("train", "exit 0").await.unwrap();
    world.until(&job, ended).await;
    world.compute.stop_job(&job).await.unwrap();
    let read = world.compute.read_job(&job, 0).await.unwrap();
    assert_eq!(read.state, JobState::Ended(0));
}

#[tokio::test]
async fn spec_compute_009_a_killed_or_unknown_job_says_so() {
    let world = world().await;
    let job = world.start("train", "sleep 300").await.unwrap();
    world
        .run("kill -s KILL -- -$(cat \"$HOME/.nessa/jobs/train/pid\")")
        .await;
    assert_eq!(world.until(&job, ended).await.state, JobState::Lost);
    let unknown = Job {
        name: JobName::parse("nothing").unwrap(),
        ..job
    };
    assert_eq!(
        world.compute.read_job(&unknown, 0).await,
        Err(ComputeError::NotFound)
    );
    assert_eq!(
        world.compute.stop_job(&unknown).await,
        Err(ComputeError::NotFound)
    );
}
