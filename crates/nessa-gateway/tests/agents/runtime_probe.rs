use super::*;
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
    assert_eq!(probe(root.path()).identity(&executable), Some(identity));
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
