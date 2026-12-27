use super::*;
use std::sync::{
    atomic::{AtomicU32, Ordering},
    Arc,
};

const SOON: Duration = Duration::from_millis(200);
const LONG: Duration = Duration::from_secs(10);
const LEAVES_A_CHILD_BEHIND: &str = "start /b ping -n 60 127.0.0.1";

struct Lease {
    named: Arc<AtomicU32>,
    refuses: bool,
}

impl OpeningLease for Lease {
    fn spawned(&mut self, group: u32) -> Result<(), OpeningRefusal> {
        self.named.store(group, Ordering::SeqCst);
        if self.refuses {
            Err(OpeningRefusal { code: "refused" })
        } else {
            Ok(())
        }
    }
}

fn shell(script: &str) -> Command {
    let mut command = Command::new("cmd");
    command.args(["/C", script]);
    command
}

#[tokio::test]
async fn cleanup_ends_what_the_harness_left_behind() {
    let named = Arc::new(AtomicU32::new(0));
    let lease = Lease {
        named: named.clone(),
        refuses: false,
    };
    let mut scope =
        ProcessScope::spawn_admitted(shell(LEAVES_A_CHILD_BEHIND), Box::new(lease)).unwrap();
    let group = named.load(Ordering::SeqCst);
    let started = groups::started(group).expect("the lease names a job that is kept");
    let ended = scope.cleanup(SOON, LONG).await.unwrap();
    assert!(ended.forced);
    assert!(!groups::still_runs(group, started));
}

#[tokio::test]
async fn a_harness_with_no_lease_is_cleaned_up_too() {
    let mut scope = ProcessScope::spawn(shell(LEAVES_A_CHILD_BEHIND)).unwrap();
    assert!(scope.cleanup(SOON, LONG).await.unwrap().forced);
}

#[tokio::test]
async fn a_harness_that_leaves_by_itself_is_not_forced() {
    let mut scope = ProcessScope::spawn(shell("exit 0")).unwrap();
    assert!(!scope.cleanup(LONG, LONG).await.unwrap().forced);
}

#[tokio::test]
async fn a_refused_lease_runs_nothing() {
    let folder = tempfile::tempdir().unwrap();
    let marker = folder.path().join("ran");
    let lease = Lease {
        named: Arc::default(),
        refuses: true,
    };
    let refused = ProcessScope::spawn_admitted(
        shell(&format!("mkdir {}", marker.display())),
        Box::new(lease),
    );
    assert!(matches!(refused, Err(AgentError::Configuration(_))));
    nessa_timer::clock::sleep(SOON).await;
    assert!(!marker.exists());
}
