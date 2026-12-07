use std::fs;

use nessa_agent_launch::spec::{launch_spec, LaunchAgent, Placeholder};
use nessa_sandbox_runner::{
    domain::paths::RunnerPaths,
    infrastructure::native_store::{copy_in, native_home, recover_all, Ownership},
};

fn nowhere(_: Placeholder) -> String {
    String::new()
}

#[test]
fn a_home_left_by_a_failed_copy_out_is_copied_out_before_the_next_copy_in() {
    let root = tempfile::tempdir().unwrap();
    let paths = RunnerPaths::under(root.path());
    let spec = launch_spec(LaunchAgent::named("claude").unwrap());
    let store = paths.native_store_of("claude").join("projects/p");
    fs::create_dir_all(&store).unwrap();
    fs::write(store.join("s.jsonl"), "old\n").unwrap();
    let home = native_home(&paths, &spec).join("projects/p");
    fs::create_dir_all(&home).unwrap();
    fs::write(home.join("s.jsonl"), "old\nnewer\n").unwrap();

    copy_in(&paths, &spec, Ownership::Unchanged, &nowhere).unwrap();

    assert_eq!(
        fs::read_to_string(store.join("s.jsonl")).unwrap(),
        "old\nnewer\n"
    );
    assert_eq!(
        fs::read_to_string(home.join("s.jsonl")).unwrap(),
        "old\nnewer\n"
    );
}

#[test]
fn a_snapshot_recovers_every_agent_home_left_behind() {
    let root = tempfile::tempdir().unwrap();
    let paths = RunnerPaths::under(root.path());
    let spec = launch_spec(LaunchAgent::named("codex").unwrap());
    let home = native_home(&paths, &spec).join("sessions/2026");
    fs::create_dir_all(&home).unwrap();
    fs::write(home.join("r.jsonl"), "kept\n").unwrap();

    recover_all(&paths).unwrap();

    assert!(!native_home(&paths, &spec).exists());
    assert_eq!(
        fs::read_to_string(paths.native_store_of("codex").join("sessions/2026/r.jsonl")).unwrap(),
        "kept\n"
    );
}
