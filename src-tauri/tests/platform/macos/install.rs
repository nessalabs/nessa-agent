use std::{
    os::unix::fs::{symlink, PermissionsExt},
    panic::catch_unwind,
};

use serde_json::{json, to_value};
use tempfile::{tempdir, TempDir};

use super::*;

#[test]
fn fallback_diagnostic_preserves_both_steps_without_io_details() {
    let report = InstallCopyReport {
        copy: CopyOutcome::Failed(CopyStep::Publish.io(io::Error::other("/private/sample/source"))),
        cleanup: CleanupOutcome::NotConfirmed(
            CopyStep::Cleanup.io(io::Error::other("/private/sample/cleanup")),
        ),
    };
    let diagnostic = to_value(report.into_diagnostic()).unwrap();
    assert_eq!(diagnostic["copy"]["state"], "failed");
    assert_eq!(diagnostic["copy"]["cause"]["step"], "publish");
    assert_eq!(diagnostic["cleanup"]["state"], "not-confirmed");
    assert_eq!(diagnostic["cleanup"]["cause"]["step"], "cleanup");
    assert!(!diagnostic.to_string().contains("/private/sample/"));
}

struct Fixture {
    _root: TempDir,
    executable: PathBuf,
    staging: PathBuf,
    applications: PathBuf,
}

impl Fixture {
    fn new() -> Self {
        let root = tempdir().unwrap();
        let executable = root.path().join("Mounted Nessa.app/Contents/MacOS/Nessa");
        fs::create_dir_all(executable.parent().unwrap()).unwrap();
        fs::write(&executable, b"executable").unwrap();
        fs::set_permissions(&executable, fs::Permissions::from_mode(0o755)).unwrap();
        let staging = root.path().join("private staging");
        fs::create_dir(&staging).unwrap();
        fs::set_permissions(&staging, fs::Permissions::from_mode(0o700)).unwrap();
        let applications = root.path().join("Applications");
        fs::create_dir(&applications).unwrap();
        Self {
            _root: root,
            executable,
            staging,
            applications,
        }
    }

    fn destination(&self) -> PathBuf {
        self.applications
            .join(Path::new(APP_INSTALL_DESTINATION).file_name().unwrap())
    }

    fn source(&self) -> InstallSource {
        InstallSource::capture_bound(self.executable.clone(), |_| Ok(true)).unwrap()
    }

    fn copy(
        &self,
        copy: impl FnOnce(&Path, &Path) -> Result<(), CopyCause>,
        publish: impl FnOnce(&AttemptDirectory, &Path, &Path) -> io::Result<()>,
    ) -> Result<(), InstallCopyError> {
        let result = copy_bundle(
            &self.source(),
            &self.staging,
            &self.destination(),
            |_| Ok(true),
            copy,
            publish,
        );
        assert_eq!(fs::read_dir(&self.staging).unwrap().count(), 0);
        assert_eq!(fs::read(&self.executable).unwrap(), b"executable");
        result.result()
    }
}

#[test]
fn foundation_copy_publishes_bundle_without_removing_the_source() {
    let fixture = Fixture::new();
    let bundle = bundle_containing(&fixture.executable).unwrap();
    symlink("MacOS/Nessa", bundle.join("Contents/Executable Link")).unwrap();
    let path = CString::new(fixture.executable.as_os_str().as_bytes()).unwrap();
    let name = c"so.nessa.install-fixture";
    let value = b"metadata";
    assert_eq!(
        unsafe {
            libc::setxattr(
                path.as_ptr(),
                name.as_ptr(),
                value.as_ptr().cast(),
                value.len(),
                0,
                0,
            )
        },
        0
    );

    assert_eq!(
        fixture.copy(foundation_copy, AttemptDirectory::publish),
        Ok(())
    );
    let destination = fixture.destination();
    let installed = destination.join("Contents/MacOS/Nessa");
    assert_eq!(fs::read(&installed).unwrap(), b"executable");
    assert_eq!(fs::metadata(&installed).unwrap().mode() & 0o777, 0o755);
    assert_eq!(
        fs::read_link(destination.join("Contents/Executable Link")).unwrap(),
        Path::new("MacOS/Nessa")
    );
    for path in [&fixture.executable, &installed] {
        let path = CString::new(path.as_os_str().as_bytes()).unwrap();
        let mut observed = [0u8; 8];
        let size = unsafe {
            libc::getxattr(
                path.as_ptr(),
                name.as_ptr(),
                observed.as_mut_ptr().cast(),
                observed.len(),
                0,
                0,
            )
        };
        assert_eq!(size, value.len() as isize);
        assert_eq!(&observed, value);
    }
}

#[test]
fn preexisting_empty_directory_file_and_dangling_symlink_prevent_copy() {
    let fixture = Fixture::new();
    let destination = fixture.destination();
    let check = || {
        let before = fs::symlink_metadata(&destination).unwrap();
        assert_eq!(
            fixture.copy(
                |_, _| panic!("copy must not run"),
                AttemptDirectory::publish
            ),
            Err(InstallCopyError::Existing)
        );
        let after = fs::symlink_metadata(&destination).unwrap();
        assert_eq!(before.ino(), after.ino());
        assert_eq!(before.file_type(), after.file_type());
    };
    fs::create_dir(&destination).unwrap();
    check();
    fs::remove_dir(&destination).unwrap();
    fs::write(&destination, b"installed").unwrap();
    check();
    assert_eq!(fs::read(&destination).unwrap(), b"installed");
    fs::remove_file(&destination).unwrap();
    symlink("absent", &destination).unwrap();
    check();
    assert_eq!(fs::read_link(&destination).unwrap(), Path::new("absent"));
}

#[test]
fn copy_failure_cleans_its_private_partial_copy_without_publishing() {
    let fixture = Fixture::new();
    assert_eq!(
        fixture.copy(
            |_, staged| {
                assert_eq!(
                    fs::metadata(staged.parent().unwrap()).unwrap().mode() & 0o777,
                    0o700
                );
                fs::create_dir(staged).unwrap();
                fs::write(staged.join("partial"), b"partial").unwrap();
                Err(CopyCause::Foundation {
                    domain: "test-copy".into(),
                    code: 12,
                })
            },
            |_, _, _| panic!("publish must not run")
        ),
        Err(InstallCopyError::Failed)
    );
    assert!(!fixture.destination().exists());
}

#[test]
fn exclusive_rename_leaves_an_empty_directory_that_won_the_race() {
    let fixture = Fixture::new();
    assert_eq!(
        fixture.copy(foundation_copy, |attempt, staged, destination| {
            fs::create_dir(destination)?;
            let winner = fs::metadata(destination)?.ino();
            let result = attempt.publish(staged, destination);
            assert_eq!(fs::metadata(destination)?.ino(), winner);
            result
        }),
        Err(InstallCopyError::Existing)
    );
    assert_eq!(fs::read_dir(fixture.destination()).unwrap().count(), 0);
}

#[test]
fn unverified_publication_preserves_both_the_moved_bundle_and_the_new_occupant() {
    let fixture = Fixture::new();
    let moved = fixture.applications.join("Moved.app");
    assert_eq!(
        fixture.copy(foundation_copy, |attempt, staged, destination| {
            attempt.publish(staged, destination)?;
            fs::rename(destination, &moved)?;
            symlink(&moved, destination)
        }),
        Err(InstallCopyError::Uncertain)
    );
    assert_eq!(fs::read_link(fixture.destination()).unwrap(), moved);
    assert_eq!(
        fs::read(moved.join("Contents/MacOS/Nessa")).unwrap(),
        b"executable"
    );
}

#[test]
fn wrong_bundle_layout_and_executable_symlink_are_refused() {
    let fixture = Fixture::new();
    let wrong = fixture
        .executable
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .join("Nessa");
    fs::rename(&fixture.executable, &wrong).unwrap();
    assert!(bundle_containing(&wrong).is_none());
    symlink(&wrong, &fixture.executable).unwrap();
    assert!(bundle_containing(&fixture.executable).is_none());
}

#[test]
fn writable_fixture_is_not_a_read_only_install_source() {
    let fixture = Fixture::new();
    assert_eq!(
        InstallSource::capture_bound(fixture.executable.clone(), read_only_volume).unwrap_err(),
        CopyCause::WritableSource
    );
}

#[test]
fn unconfirmed_cleanup_does_not_report_success_or_remove_the_published_bundle() {
    let fixture = Fixture::new();
    let destination = fixture.destination();
    let report = copy_bundle(
        &fixture.source(),
        &fixture.staging,
        &destination,
        |_| Ok(true),
        foundation_copy,
        |attempt, staged, destination| {
            attempt.publish(staged, destination)?;
            fs::remove_dir(&attempt.path)?;
            fs::create_dir(&attempt.path)?;
            fs::write(attempt.path.join("untouched"), b"replacement")
        },
    );
    assert_eq!(report.result(), Err(InstallCopyError::Uncertain));
    assert_eq!(
        to_value(report).unwrap(),
        json!({
            "copy": { "state": "published" },
            "cleanup": { "state": "not-confirmed", "cause": { "kind": "staging-changed" } }
        })
    );
    assert_eq!(
        fs::read(destination.join("Contents/MacOS/Nessa")).unwrap(),
        b"executable"
    );
    let replacement = fs::read_dir(&fixture.staging)
        .unwrap()
        .next()
        .unwrap()
        .unwrap();
    assert_eq!(
        fs::read(replacement.path().join("untouched")).unwrap(),
        b"replacement"
    );
    assert_eq!(fs::read(&fixture.executable).unwrap(), b"executable");
}

#[test]
fn a_rebound_bundle_at_the_captured_path_is_refused_before_copy() {
    let fixture = Fixture::new();
    let source = fixture.source();
    let identity = to_value(source.identity()).unwrap();
    let bundle = bundle_containing(&fixture.executable).unwrap();
    for (key, path) in [
        ("executable", fixture.executable.as_path()),
        ("bundle", bundle),
    ] {
        let metadata = fs::symlink_metadata(path).unwrap();
        assert_eq!(
            identity[key],
            json!({
                "path": path, "dev": metadata.dev(), "inode": metadata.ino()
            })
        );
    }
    fs::rename(bundle, bundle.with_extension("original")).unwrap();
    fs::create_dir_all(fixture.executable.parent().unwrap()).unwrap();
    fs::write(&fixture.executable, b"replacement").unwrap();
    fs::set_permissions(&fixture.executable, fs::Permissions::from_mode(0o755)).unwrap();
    let report = copy_bundle(
        &source,
        &fixture.staging,
        &fixture.destination(),
        |_| Ok(true),
        |_, _| panic!("copy must not run for a rebound source"),
        |_, _, _| panic!("publish must not run for a rebound source"),
    );
    assert_eq!(report.copy, CopyOutcome::Failed(CopyCause::SourceChanged));
    assert_eq!(report.cleanup, CleanupOutcome::Removed);
    assert!(!fixture.destination().exists());
}

#[test]
fn an_executable_rebound_during_copy_prevents_publication() {
    let fixture = Fixture::new();
    let source = fixture.source();
    let report = copy_bundle(
        &source,
        &fixture.staging,
        &fixture.destination(),
        |_| Ok(true),
        |bundle, staged| {
            foundation_copy(bundle, staged)?;
            fs::rename(
                &fixture.executable,
                fixture.executable.with_extension("original"),
            )
            .unwrap();
            fs::write(&fixture.executable, b"replacement").unwrap();
            fs::set_permissions(&fixture.executable, fs::Permissions::from_mode(0o755)).unwrap();
            Ok(())
        },
        |_, _, _| panic!("publish must not run after source rebinding"),
    );
    assert_eq!(report.copy, CopyOutcome::Failed(CopyCause::SourceChanged));
    assert_eq!(report.cleanup, CleanupOutcome::Removed);
    assert!(!fixture.destination().exists());
}

#[test]
fn unwinding_cleans_owned_staging_but_leaves_a_rebound_directory() {
    for rebound in [false, true] {
        let fixture = Fixture::new();
        let displaced = fixture.staging.join("displaced");
        let result = catch_unwind(|| {
            copy_bundle(
                &fixture.source(),
                &fixture.staging,
                &fixture.destination(),
                |_| Ok(true),
                |_, staged| {
                    fs::create_dir(staged).unwrap();
                    fs::write(staged.join("partial"), b"partial").unwrap();
                    symlink(&fixture.applications, staged.join("external")).unwrap();
                    if rebound {
                        let attempt = staged.parent().unwrap();
                        fs::rename(attempt, &displaced).unwrap();
                        fs::create_dir(attempt).unwrap();
                        fs::write(attempt.join("untouched"), b"replacement").unwrap();
                    }
                    panic!("copy interrupted");
                },
                |_, _, _| panic!("publish must not run"),
            )
        });
        let report = result.unwrap_or_else(|_| InstallCopyReport::uncertain());
        assert_eq!(
            to_value(report).unwrap(),
            json!({
                "copy": { "state": "uncertain", "cause": { "kind": "effect-unknown" } },
                "cleanup": { "state": "unknown" }
            })
        );
        assert!(!fixture.destination().exists());
        assert!(fixture.applications.is_dir());
        let entries: Vec<_> = fs::read_dir(&fixture.staging).unwrap().collect();
        if rebound {
            assert_eq!(entries.len(), 2);
            let replacement = entries
                .into_iter()
                .map(Result::unwrap)
                .find(|entry| entry.path() != displaced)
                .unwrap();
            assert_eq!(
                fs::read(replacement.path().join("untouched")).unwrap(),
                b"replacement"
            );
            assert_eq!(
                fs::read(displaced.join("Nessa.app/partial")).unwrap(),
                b"partial"
            );
        } else {
            assert!(entries.is_empty());
        }
    }
}

#[test]
fn copy_failure_and_cleanup_failure_keep_both_causes() {
    let fixture = Fixture::new();
    let report = copy_bundle(
        &fixture.source(),
        &fixture.staging,
        &fixture.destination(),
        |_| Ok(true),
        |_, staged| {
            let attempt = staged.parent().unwrap();
            fs::remove_dir(attempt).unwrap();
            fs::create_dir(attempt).unwrap();
            fs::write(attempt.join("untouched"), b"replacement").unwrap();
            Err(CopyCause::Foundation {
                domain: "test-copy".into(),
                code: 12,
            })
        },
        |_, _, _| panic!("publish must not run"),
    );
    assert_eq!(report.result(), Err(InstallCopyError::Uncertain));
    assert_eq!(
        to_value(report).unwrap(),
        json!({
            "copy": { "state": "failed", "cause": { "kind": "foundation", "domain": "test-copy", "code": 12 } },
            "cleanup": { "state": "not-confirmed", "cause": { "kind": "staging-changed" } }
        })
    );
    let replacement = fs::read_dir(&fixture.staging)
        .unwrap()
        .next()
        .unwrap()
        .unwrap();
    assert_eq!(
        fs::read(replacement.path().join("untouched")).unwrap(),
        b"replacement"
    );
}

#[test]
fn a_rebound_attempt_after_copy_is_not_published_or_cleaned_by_name() {
    let fixture = Fixture::new();
    let displaced = fixture.staging.join("displaced");
    let report = copy_bundle(
        &fixture.source(),
        &fixture.staging,
        &fixture.destination(),
        |_| Ok(true),
        |bundle, staged| {
            foundation_copy(bundle, staged)?;
            let attempt = staged.parent().unwrap();
            fs::rename(attempt, &displaced).unwrap();
            fs::create_dir(attempt).unwrap();
            foundation_copy(bundle, staged)?;
            Ok(())
        },
        |_, _, _| panic!("publish must not run after staging rebinding"),
    );
    assert_eq!(report.copy, CopyOutcome::Failed(CopyCause::StagingChanged));
    assert_eq!(
        report.cleanup,
        CleanupOutcome::NotConfirmed(CopyCause::StagingChanged)
    );
    assert!(!fixture.destination().exists());
    for entry in fs::read_dir(&fixture.staging).unwrap() {
        assert_eq!(
            fs::read(entry.unwrap().path().join("Nessa.app/Contents/MacOS/Nessa")).unwrap(),
            b"executable"
        );
    }
    assert_eq!(fs::read_dir(&fixture.staging).unwrap().count(), 2);
}

#[test]
fn a_rename_io_error_retains_publication_uncertainty_and_confirmed_cleanup() {
    let fixture = Fixture::new();
    let report = copy_bundle(
        &fixture.source(),
        &fixture.staging,
        &fixture.destination(),
        |_| Ok(true),
        foundation_copy,
        |_, _, _| Err(io::Error::from_raw_os_error(libc::EIO)),
    );
    assert_eq!(report.result(), Err(InstallCopyError::Uncertain));
    let value = to_value(report).unwrap();
    assert_eq!(value["copy"]["state"], "uncertain");
    assert_eq!(value["copy"]["cause"]["step"], "publish");
    assert_eq!(value["copy"]["cause"]["os_error"], libc::EIO);
    assert_eq!(value["cleanup"]["state"], "removed");
    assert_eq!(fs::read_dir(&fixture.staging).unwrap().count(), 0);
}
