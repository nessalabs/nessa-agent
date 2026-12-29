use super::*;
use nessa_catalog::domain::CliVersion;
use std::os::unix::fs::PermissionsExt;

fn root() -> tempfile::TempDir {
    let parent = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/runtime-probe");
    std::fs::create_dir_all(&parent).unwrap();
    tempfile::tempdir_in(std::fs::canonicalize(parent).unwrap()).unwrap()
}

fn probe(home: &Path) -> LocalRuntimeProbe {
    LocalRuntimeProbe::new(Some(home.to_path_buf()), Vec::new(), current_user())
}

fn program(folder: &Path, name: &str, body: &str, mode: u32) -> PathBuf {
    std::fs::create_dir_all(folder).unwrap();
    let path = folder.join(name);
    std::fs::write(&path, format!("#!/bin/sh\n{body}\n")).unwrap();
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(mode)).unwrap();
    path
}

#[test]
fn a_regular_executable_in_a_safe_folder_is_a_file_with_its_identity() {
    let root = root();
    let path = program(&root.path().join("bin"), "claude", "echo 1.2.3", 0o755);
    let Inspection::File {
        executable,
        identity,
    } = probe(root.path()).inspect(&path)
    else {
        panic!("not a file");
    };
    assert_eq!(executable, std::fs::canonicalize(&path).unwrap());
    assert_eq!(
        identity,
        identity_of(&std::fs::metadata(&executable).unwrap())
    );
}

#[test]
fn an_absent_candidate_is_absent() {
    let root = root();
    assert_eq!(
        probe(root.path()).inspect(&root.path().join("bin/claude")),
        Inspection::Absent
    );
}

#[test]
fn spec_hostrt_012_unsafe_folder() {
    let root = root();
    let folder = root.path().join("open");
    let path = program(&folder, "claude", "echo 1.2.3", 0o755);
    std::fs::set_permissions(&folder, std::fs::Permissions::from_mode(0o777)).unwrap();
    assert_eq!(
        probe(root.path()).inspect(&path),
        Inspection::Invalid(InvalidReason::UnsafeFolder)
    );
}

#[test]
fn spec_hostrt_012_unsafe_program() {
    let root = root();
    let path = program(&root.path().join("bin"), "claude", "echo 1.2.3", 0o757);
    assert_eq!(
        probe(root.path()).inspect(&path),
        Inspection::Invalid(InvalidReason::UnsafeFolder)
    );
}

#[test]
fn spec_hostrt_012_temporary_folder() {
    let root = root();
    let path = program(&root.path().join("bin"), "claude", "echo 1.2.3", 0o755);
    let temporary = LocalRuntimeProbe::new(
        Some(root.path().to_path_buf()),
        vec![std::fs::canonicalize(root.path()).unwrap()],
        current_user(),
    );
    assert_eq!(
        temporary.inspect(&path),
        Inspection::Invalid(InvalidReason::TemporaryFolder)
    );
}

#[test]
fn spec_hostrt_012_unsupported_shim() {
    let root = root();
    let path = program(&root.path().join("shims"), "claude", "echo 1.2.3", 0o755);
    assert_eq!(
        probe(root.path()).inspect(&path),
        Inspection::Invalid(InvalidReason::UnsupportedShim)
    );
    let target = program(
        &root.path().join("volta"),
        "volta-shim",
        "echo 1.2.3",
        0o755,
    );
    let link = root.path().join("bin-link");
    std::fs::create_dir_all(&link).unwrap();
    std::os::unix::fs::symlink(&target, link.join("claude")).unwrap();
    assert_eq!(
        probe(root.path()).inspect(&link.join("claude")),
        Inspection::Invalid(InvalidReason::UnsupportedShim)
    );
}

#[test]
fn spec_hostrt_012_not_regular_file() {
    let root = root();
    let folder = root.path().join("bin");
    std::fs::create_dir_all(folder.join("claude")).unwrap();
    assert_eq!(
        probe(root.path()).inspect(&folder.join("claude")),
        Inspection::Invalid(InvalidReason::NotRegularFile)
    );
    let plain = program(&root.path().join("plain"), "claude", "echo 1.2.3", 0o644);
    assert_eq!(
        probe(root.path()).inspect(&plain),
        Inspection::Invalid(InvalidReason::NotExecutable)
    );
}

#[test]
fn a_link_is_followed_to_the_file_it_names() {
    let root = root();
    let target = program(&root.path().join("versions"), "2.0.0", "echo 2.0.0", 0o755);
    let bin = root.path().join("bin");
    std::fs::create_dir_all(&bin).unwrap();
    std::os::unix::fs::symlink(&target, bin.join("claude")).unwrap();
    let Inspection::File { executable, .. } = probe(root.path()).inspect(&bin.join("claude"))
    else {
        panic!("not a file");
    };
    assert_eq!(executable, std::fs::canonicalize(&target).unwrap());
}

#[tokio::test]
async fn the_version_answer_runs_with_a_cleared_environment_from_home() {
    let root = root();
    let path = program(
        &root.path().join("bin"),
        "claude",
        r#"[ "$1" = "--version" ] && [ -z "$SECRET" ] && [ "$(pwd)" = "$HOME" ] || exit 9
echo "2.1.300 (Claude Code)""#,
        0o755,
    );
    let answer = probe(root.path())
        .version(
            &path,
            &["--version".to_owned()],
            &[PathBuf::from("/usr/bin"), PathBuf::from("/bin")],
        )
        .await;
    assert_eq!(answer.as_deref(), Some("2.1.300 (Claude Code)\n"));
}

#[tokio::test]
async fn a_failing_or_silent_version_answer_is_no_answer() {
    let root = root();
    let path = program(&root.path().join("bin"), "claude", "exit 3", 0o755);
    assert_eq!(
        probe(root.path())
            .version(&path, &[], &[PathBuf::from("/bin")])
            .await,
        None
    );
}

#[tokio::test]
async fn spec_hostrt_042_multiplexer_answers_by_name() {
    let root = root();
    let launcher = program(
        &root.path().join("tools"),
        "launcher",
        "case \"$(basename \"$0\")\" in claude) echo 2.1.345 ;; *) echo unknown tool >&2; exit 2 ;; esac",
        0o755,
    );
    let bin = root.path().join("bin");
    std::fs::create_dir_all(&bin).unwrap();
    let found = bin.join("claude");
    std::os::unix::fs::symlink(&launcher, &found).unwrap();
    let probe = probe(root.path());
    let Inspection::File { executable, .. } = probe.inspect(&found) else {
        panic!("not a file");
    };
    assert_eq!(executable, std::fs::canonicalize(&launcher).unwrap());
    let search = [PathBuf::from("/bin"), PathBuf::from("/usr/bin")];
    assert_eq!(
        probe.version(&found, &[], &search).await.as_deref(),
        Some("2.1.345\n")
    );
    assert_eq!(probe.version(&executable, &[], &search).await, None);
}

#[test]
fn spec_hostrt_042_a_link_through_a_folder_others_can_change_is_unsafe() {
    let root = root();
    let real = program(&root.path().join("tools"), "claude", "echo 2.1.345", 0o755);
    let open = root.path().join("open");
    std::fs::create_dir_all(&open).unwrap();
    std::fs::set_permissions(&open, std::fs::Permissions::from_mode(0o777)).unwrap();
    let middle = open.join("claude");
    std::os::unix::fs::symlink(&real, &middle).unwrap();
    let bin = root.path().join("bin");
    std::fs::create_dir_all(&bin).unwrap();
    let found = bin.join("claude");
    std::os::unix::fs::symlink(&middle, &found).unwrap();
    assert_eq!(
        probe(root.path()).inspect(&found),
        Inspection::Invalid(InvalidReason::UnsafeFolder)
    );
}

#[test]
fn spec_hostrt_042_a_link_through_a_temporary_folder_is_refused() {
    let root = root();
    let real = program(&root.path().join("tools"), "claude", "echo 2.1.345", 0o755);
    let scratch = root.path().join("scratch");
    std::fs::create_dir_all(&scratch).unwrap();
    let middle = scratch.join("claude");
    std::os::unix::fs::symlink(&real, &middle).unwrap();
    let bin = root.path().join("bin");
    std::fs::create_dir_all(&bin).unwrap();
    let found = bin.join("claude");
    std::os::unix::fs::symlink(Path::new("../scratch/claude"), &found).unwrap();
    let probe = LocalRuntimeProbe::new(
        Some(root.path().to_path_buf()),
        vec![scratch.clone()],
        current_user(),
    );
    assert_eq!(
        probe.inspect(&found),
        Inspection::Invalid(InvalidReason::TemporaryFolder)
    );
}

#[test]
fn spec_hostrt_042_a_folder_link_inside_an_open_folder_is_unsafe() {
    let root = root();
    let tools = root.path().join("tools");
    program(&tools, "claude", "echo 2.1.345", 0o755);
    let open = root.path().join("open");
    std::fs::create_dir_all(&open).unwrap();
    std::fs::set_permissions(&open, std::fs::Permissions::from_mode(0o777)).unwrap();
    std::os::unix::fs::symlink(&tools, open.join("linked")).unwrap();
    assert_eq!(
        probe(root.path()).inspect(&open.join("linked/claude")),
        Inspection::Invalid(InvalidReason::UnsafeFolder)
    );
}

fn updating(program: PathBuf, arguments: &[&str]) -> RuntimeUpdate {
    use crate::agents::application::{CaptureState, UpdatePlan};
    RuntimeUpdate {
        agent: AgentId::KIRO,
        generation: 2,
        plan: UpdatePlan {
            program,
            identity: FileIdentity {
                device: 1,
                inode: 1,
                length: 1,
                modified_nanoseconds: 0,
            },
            version: CliVersion::parse("1.0.0").unwrap(),
            arguments: arguments.iter().map(ToString::to_string).collect(),
        },
        search_path: vec!["/usr/bin".into(), "/bin".into()],
        capture: Capture {
            generation: crate::agents::application::CaptureGeneration::FIRST,
            state: CaptureState::InFlight,
        },
    }
}

fn updater(home: &Path, deadline: Duration) -> LocalRuntimeUpdater {
    LocalRuntimeUpdater {
        home: Some(home.to_path_buf()),
        environment: Arc::new(|agent, _| {
            BTreeMap::from([
                ("AGENT".into(), agent.name().into()),
                ("HOME".into(), "/elsewhere".into()),
                ("PATH".into(), "/elsewhere".into()),
            ])
        }),
        deadline,
    }
}

#[tokio::test]
async fn spec_runupd_024_the_updater_runs_as_the_person_would_and_answers_no_question() {
    let root = root();
    let path = program(
        &root.path().join("bin"),
        "kiro-cli",
        "read answer; echo \"$*|$HOME|$PATH|$AGENT|$answer|${CARGO_MANIFEST_DIR-unset}\" > \"$HOME/ran\"; exit \"${2:-0}\"",
        0o755,
    );
    let updater = updater(root.path(), Duration::from_secs(20));
    let run = |arguments| updater.run(&updating(path.clone(), arguments));
    assert_eq!(run(&["update"]).await, UpdaterEnd::Finished);
    assert_eq!(
        std::fs::read_to_string(root.path().join("ran")).unwrap(),
        format!(
            "update|{}|/usr/bin:/bin|kiro||unset\n",
            root.path().display()
        )
    );
    assert_eq!(run(&["update", "3"]).await, UpdaterEnd::Failed);
    let gone = updating(root.path().join("gone"), &["update"]);
    assert_eq!(updater.run(&gone).await, UpdaterEnd::Failed);
}

#[tokio::test]
async fn spec_runupd_024_an_updater_that_never_ends_is_stopped_with_what_it_started() {
    let root = root();
    let path = program(
        &root.path().join("bin"),
        "kiro-cli",
        "(sleep 3; echo late > \"$HOME/late\") & echo up > \"$HOME/up\"; wait",
        0o755,
    );
    let updater = updater(root.path(), Duration::from_secs(1));
    let end = updater.run(&updating(path, &["update"])).await;
    assert_eq!(end, UpdaterEnd::TimedOut);
    assert!(root.path().join("up").exists());
    tokio::time::sleep(Duration::from_secs(3)).await;
    assert!(!root.path().join("late").exists());
}

#[tokio::test]
async fn spec_runupd_024_an_updater_has_ended_only_with_what_it_started() {
    let root = root();
    let path = program(
        &root.path().join("bin"),
        "kiro-cli",
        "(sleep 1; echo done > \"$HOME/done\") & exit 0",
        0o755,
    );
    let updater = updater(root.path(), Duration::from_secs(20));
    let end = updater.run(&updating(path, &["update"])).await;
    assert_eq!(end, UpdaterEnd::Finished);
    assert!(root.path().join("done").exists());
}

#[tokio::test]
async fn spec_runupd_024_what_an_updater_leaves_past_its_time_is_stopped_and_told() {
    let root = root();
    let path = program(
        &root.path().join("bin"),
        "kiro-cli",
        "(sleep 3; echo late > \"$HOME/late\") & exit 0",
        0o755,
    );
    let updater = updater(root.path(), Duration::from_secs(1));
    let end = updater.run(&updating(path, &["update"])).await;
    assert_eq!(end, UpdaterEnd::TimedOut);
    tokio::time::sleep(Duration::from_secs(3)).await;
    assert!(!root.path().join("late").exists());
}
