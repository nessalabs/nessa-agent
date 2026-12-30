use super::*;

fn test_places() -> Places {
    Places {
        model_base_url: "http://127.0.0.1:9".to_owned(),
        token_helper: "/bin/true".to_owned(),
        git_credential_helper: "/bin/true".to_owned(),
        egress_proxy: "http://127.0.0.1:9".to_owned(),
        workspace: "/workspace".to_owned(),
        runner_root: None,
        git_system_config: None,
    }
}

#[test]
fn prepare_home_sanitizes_traversal_run_names() {
    let root = tempfile::tempdir().unwrap();
    let paths = RunnerPaths::under(root.path());
    let victim = paths.at("/run/nessa/victim");
    fs::create_dir_all(&victim).unwrap();
    fs::write(victim.join("keep.txt"), "keep").unwrap();

    let processes = LocalProcesses::new(
        paths.clone(),
        test_places(),
        Isolation::Shared,
        Default::default(),
    );
    let home = processes.prepare_home("../victim", 1000).unwrap();
    assert!(home.starts_with(paths.at("/run/nessa/turns")));
    assert!(victim.join("keep.txt").exists());
}

#[tokio::test]
async fn control_entry_is_removed_when_task_exits() {
    let root = tempfile::tempdir().unwrap();
    let paths = RunnerPaths::under(root.path());
    fs::create_dir_all(paths.workspace()).unwrap();
    let processes =
        LocalProcesses::new(paths, test_places(), Isolation::Shared, Default::default());
    let (tx, mut rx) = unbounded_channel();
    processes.start_task(
        "run-clean".to_owned(),
        1000,
        StartTask {
            run: "run-clean".to_owned(),
            cmd_epoch: 1,
            argv: vec!["/bin/true".to_owned()],
            cwd: "/workspace".to_owned(),
            timeout_ms: 5_000,
        },
        tx,
    );
    while let Some(event) = rx.recv().await {
        if matches!(event, Event::TaskGone { .. }) {
            break;
        }
    }
    tokio::task::yield_now().await;
    for _ in 0..50 {
        if processes.controls.lock().unwrap().is_empty() {
            break;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    assert!(!processes.controls.lock().unwrap().contains_key("run-clean"));
}

#[tokio::test]
async fn spawn_fails_when_cgroup_procs_cannot_be_opened() {
    let root = tempfile::tempdir().unwrap();
    let missing_cgroup = root.path().join("does-not-exist");
    let result = spawn(Spawn {
        program: "/bin/true".to_owned(),
        arguments: Vec::new(),
        environment: BTreeMap::new(),
        directory: root.path().to_path_buf(),
        uid: 1000,
        isolation: Isolation::Shared,
        cgroup: Some(missing_cgroup),
        stdin: false,
    });
    assert!(result.is_err());
}
