use std::{fs, os::unix::fs::PermissionsExt, path::Path};

use nessa_sandbox_runner::{
    domain::paths::RunnerPaths,
    infrastructure::archive::{
        archive_sha256, live_tree_digest, unpack_archive, workspace_stamp, write_archive,
        ArchiveError, RestoreError,
    },
};

fn seed(paths: &RunnerPaths) {
    let workspace = paths.workspace();
    fs::create_dir_all(workspace.join("src")).unwrap();
    fs::create_dir_all(workspace.join(".git/objects")).unwrap();
    fs::write(workspace.join("src/main.rs"), "fn main() {}\n").unwrap();
    fs::write(workspace.join("untracked.txt"), "not committed").unwrap();
    fs::write(workspace.join(".git/HEAD"), "ref: refs/heads/main\n").unwrap();
    fs::write(workspace.join("run.sh"), "#!/bin/sh\n").unwrap();
    fs::set_permissions(workspace.join("run.sh"), fs::Permissions::from_mode(0o755)).unwrap();
    std::os::unix::fs::symlink("src/main.rs", workspace.join("link")).unwrap();
    let native = paths.native_store_of("claude").join("projects/p");
    fs::create_dir_all(&native).unwrap();
    fs::write(native.join("s.jsonl"), "{}\n").unwrap();
}

fn wipe(paths: &RunnerPaths) {
    for (_, root) in paths.archive_roots() {
        let _ = fs::remove_dir_all(root);
    }
}

#[test]
fn an_archive_restores_the_same_tree_digest() {
    let root = tempfile::tempdir().unwrap();
    let paths = RunnerPaths::under(root.path());
    seed(&paths);
    let before = live_tree_digest(&paths).unwrap();
    let file = root.path().join("snap.tar.zst");
    let written = write_archive(&paths, &file, 10 << 20).unwrap();
    assert_eq!(written.tree, before);
    assert_eq!(written.sha256, archive_sha256(&file).unwrap());
    assert_eq!(written.bytes, fs::metadata(&file).unwrap().len());

    wipe(&paths);
    assert_ne!(live_tree_digest(&paths).unwrap(), before);
    unpack_archive(&paths, &file, &written.sha256).unwrap();
    assert_eq!(live_tree_digest(&paths).unwrap(), before);
}

#[test]
fn the_digest_counts_modes_contents_links_and_git_state() {
    let root = tempfile::tempdir().unwrap();
    let paths = RunnerPaths::under(root.path());
    seed(&paths);
    let base = live_tree_digest(&paths).unwrap();
    let changes: [&dyn Fn(&Path); 4] = [
        &|w| fs::write(w.join("untracked.txt"), "changed").unwrap(),
        &|w| fs::set_permissions(w.join("run.sh"), fs::Permissions::from_mode(0o644)).unwrap(),
        &|w| fs::write(w.join(".git/index"), "dirty").unwrap(),
        &|w| {
            fs::remove_file(w.join("link")).unwrap();
            std::os::unix::fs::symlink("run.sh", w.join("link")).unwrap();
        },
    ];
    for change in changes {
        let copy = tempfile::tempdir().unwrap();
        let other = RunnerPaths::under(copy.path());
        seed(&other);
        assert_eq!(live_tree_digest(&other).unwrap(), base);
        change(&other.workspace());
        assert_ne!(live_tree_digest(&other).unwrap(), base);
    }
}

#[test]
fn an_archive_over_the_limit_leaves_nothing() {
    let root = tempfile::tempdir().unwrap();
    let paths = RunnerPaths::under(root.path());
    seed(&paths);
    let noise: Vec<u8> = (0..200_000u32)
        .map(|n| (n.wrapping_mul(2_654_435_761) >> 13) as u8)
        .collect();
    fs::write(paths.workspace().join("noise.bin"), noise).unwrap();
    let file = root.path().join("snap.tar.zst");
    assert!(matches!(
        write_archive(&paths, &file, 1024),
        Err(ArchiveError::TooLarge { max_bytes: 1024 })
    ));
    assert!(!file.exists());
}

#[test]
fn a_restore_refuses_another_archive_than_the_one_asked_for() {
    let root = tempfile::tempdir().unwrap();
    let paths = RunnerPaths::under(root.path());
    seed(&paths);
    let file = root.path().join("snap.tar.zst");
    write_archive(&paths, &file, 10 << 20).unwrap();
    assert!(matches!(
        unpack_archive(&paths, &file, &[0; 32]),
        Err(RestoreError::ShaMismatch)
    ));
}

#[test]
fn a_restore_refuses_paths_outside_its_two_roots() {
    let root = tempfile::tempdir().unwrap();
    let paths = RunnerPaths::under(root.path());
    let file = root.path().join("evil.tar.zst");
    {
        let encoder = zstd::Encoder::new(fs::File::create(&file).unwrap(), 3).unwrap();
        let mut builder = tar::Builder::new(encoder);
        let mut header = tar::Header::new_gnu();
        header.set_size(1);
        header.set_mode(0o644);
        header.set_cksum();
        builder
            .append_data(&mut header, "etc/passwd", &b"x"[..])
            .unwrap();
        builder.into_inner().unwrap().finish().unwrap();
    }
    let sha = archive_sha256(&file).unwrap();
    assert!(matches!(
        unpack_archive(&paths, &file, &sha),
        Err(RestoreError::UnsafePath(_))
    ));
}

#[test]
fn the_digest_tells_apart_names_that_are_not_utf8() {
    use std::{ffi::OsStr, os::unix::ffi::OsStrExt};
    let named = |byte: u8| {
        let root = tempfile::tempdir().unwrap();
        let paths = RunnerPaths::under(root.path());
        fs::create_dir_all(paths.workspace()).unwrap();
        fs::write(paths.workspace().join(OsStr::from_bytes(&[byte])), "same").unwrap();
        (root, paths)
    };
    let (_first_root, first) = named(0xFE);
    let (_second_root, second) = named(0xFF);
    assert_ne!(
        live_tree_digest(&first).unwrap(),
        live_tree_digest(&second).unwrap()
    );
    let before = live_tree_digest(&second).unwrap();
    let archive = second.at("/snap.tar.zst");
    let written = write_archive(&second, &archive, 10 << 20).unwrap();
    wipe(&second);
    unpack_archive(&second, &archive, &written.sha256).unwrap();
    assert_eq!(live_tree_digest(&second).unwrap(), before);
}

#[test]
fn every_archive_takes_a_home_a_failed_copy_out_left() {
    use nessa_agent_launch::spec::{launch_spec, LaunchAgent};
    use nessa_sandbox_runner::infrastructure::native_store::native_home;
    let root = tempfile::tempdir().unwrap();
    let paths = RunnerPaths::under(root.path());
    fs::create_dir_all(paths.workspace()).unwrap();
    let home =
        native_home(&paths, &launch_spec(LaunchAgent::named("claude").unwrap())).join("projects/p");
    fs::create_dir_all(&home).unwrap();
    fs::write(home.join("s.jsonl"), "newest\n").unwrap();
    let file = root.path().join("snap.tar.zst");
    let written = write_archive(&paths, &file, 10 << 20).unwrap();
    wipe(&paths);
    unpack_archive(&paths, &file, &written.sha256).unwrap();
    assert_eq!(
        fs::read_to_string(paths.native_store_of("claude").join("projects/p/s.jsonl")).unwrap(),
        "newest\n"
    );
}

#[test]
fn a_workspace_stamp_moves_with_every_change_and_reads_no_file() {
    let root = tempfile::tempdir().unwrap();
    let paths = RunnerPaths::under(root.path());
    seed(&paths);
    let workspace = paths.workspace();
    let file = workspace.join("src/main.rs");
    let first = workspace_stamp(&paths).unwrap();
    assert_eq!(fs::read_to_string(&file).unwrap(), "fn main() {}\n");
    fs::set_permissions(&file, fs::Permissions::from_mode(0o000)).unwrap();
    let unreadable = workspace_stamp(&paths).unwrap();
    assert_ne!(first, unreadable, "a mode change moves the stamp");
    assert_eq!(unreadable, workspace_stamp(&paths).unwrap());
    fs::set_permissions(&file, fs::Permissions::from_mode(0o644)).unwrap();

    let modified = fs::metadata(&file).unwrap().modified().unwrap();
    let before = workspace_stamp(&paths).unwrap();
    std::thread::sleep(std::time::Duration::from_millis(20));
    fs::write(&file, "fn main() {}\n").unwrap();
    fs::File::options()
        .write(true)
        .open(&file)
        .unwrap()
        .set_modified(modified)
        .unwrap();
    assert_ne!(
        before,
        workspace_stamp(&paths).unwrap(),
        "a rewrite with its old size and time put back still moves the stamp"
    );

    let before = workspace_stamp(&paths).unwrap();
    fs::write(workspace.join("src/new.rs"), "").unwrap();
    let added = workspace_stamp(&paths).unwrap();
    assert_ne!(before, added);
    fs::remove_file(workspace.join("link")).unwrap();
    assert_ne!(added, workspace_stamp(&paths).unwrap());
}

fn build_custom_archive(
    path: &Path,
    build: impl FnOnce(&mut tar::Builder<zstd::Encoder<'static, fs::File>>),
) -> [u8; 32] {
    let encoder = zstd::Encoder::new(fs::File::create(path).unwrap(), 3).unwrap();
    let mut builder = tar::Builder::new(encoder);
    build(&mut builder);
    builder.into_inner().unwrap().finish().unwrap();
    archive_sha256(path).unwrap()
}

#[test]
fn unpack_recreates_absolute_symlinks_without_following_and_rejects_traversal_hardlinks_and_fifos()
{
    let root = tempfile::tempdir().unwrap();
    let paths = RunnerPaths::under(root.path());

    let venv_symlink = root.path().join("venv-symlink.tar.zst");
    let sha = build_custom_archive(&venv_symlink, |builder| {
        let mut header = tar::Header::new_gnu();
        header.set_entry_type(tar::EntryType::Symlink);
        header.set_size(0);
        header.set_mode(0o777);
        builder
            .append_link(
                &mut header,
                "workspace/.venv/bin/python",
                "/usr/bin/python3",
            )
            .unwrap();
    });
    unpack_archive(&paths, &venv_symlink, &sha).unwrap();
    assert_eq!(
        fs::read_link(paths.workspace().join(".venv/bin/python")).unwrap(),
        Path::new("/usr/bin/python3")
    );

    let outside = root.path().join("outside-write-target");
    fs::create_dir_all(&outside).unwrap();
    let traverse_symlink = root.path().join("traverse-symlink.tar.zst");
    let sha = build_custom_archive(&traverse_symlink, |builder| {
        let mut h1 = tar::Header::new_gnu();
        h1.set_entry_type(tar::EntryType::Symlink);
        h1.set_size(0);
        h1.set_mode(0o777);
        builder
            .append_link(&mut h1, "workspace/escape", &outside)
            .unwrap();

        let mut h2 = tar::Header::new_gnu();
        h2.set_entry_type(tar::EntryType::Regular);
        h2.set_size(3);
        h2.set_mode(0o644);
        h2.set_cksum();
        builder
            .append_data(&mut h2, "workspace/escape/pwned", &b"bad"[..])
            .unwrap();
    });
    assert!(matches!(
        unpack_archive(&paths, &traverse_symlink, &sha),
        Err(RestoreError::UnsafePath(_))
    ));
    assert!(!outside.join("pwned").exists());

    let hardlink = root.path().join("hardlink.tar.zst");
    let sha = build_custom_archive(&hardlink, |builder| {
        let mut header = tar::Header::new_gnu();
        header.set_entry_type(tar::EntryType::Link);
        header.set_size(0);
        header.set_mode(0o644);
        builder
            .append_link(&mut header, "workspace/hl", "workspace/other")
            .unwrap();
    });
    assert!(matches!(
        unpack_archive(&paths, &hardlink, &sha),
        Err(RestoreError::UnsafePath(_))
    ));

    let fifo = root.path().join("fifo.tar.zst");
    let sha = build_custom_archive(&fifo, |builder| {
        let mut header = tar::Header::new_gnu();
        header.set_entry_type(tar::EntryType::Fifo);
        header.set_size(0);
        header.set_mode(0o644);
        header.set_cksum();
        builder
            .append_data(&mut header, "workspace/pipe", &b""[..])
            .unwrap();
    });
    assert!(matches!(
        unpack_archive(&paths, &fifo, &sha),
        Err(RestoreError::UnsafePath(_))
    ));

    let target_dir = root.path().join("outside-target");
    fs::create_dir_all(&target_dir).unwrap();
    fs::set_permissions(&target_dir, fs::Permissions::from_mode(0o700)).unwrap();
    fs::create_dir_all(paths.workspace()).unwrap();
    std::os::unix::fs::symlink(&target_dir, paths.workspace().join("linkdir")).unwrap();

    let chmod_symlink = root.path().join("chmod-symlink.tar.zst");
    let sha = build_custom_archive(&chmod_symlink, |builder| {
        let mut header = tar::Header::new_gnu();
        header.set_entry_type(tar::EntryType::Directory);
        header.set_size(0);
        header.set_mode(0o777);
        header.set_cksum();
        builder
            .append_data(&mut header, "workspace/linkdir", &b""[..])
            .unwrap();
    });
    assert!(matches!(
        unpack_archive(&paths, &chmod_symlink, &sha),
        Err(RestoreError::UnsafePath(_))
    ));
    assert_eq!(
        fs::metadata(&target_dir).unwrap().permissions().mode() & 0o7777,
        0o700
    );
}

#[test]
fn unpack_strips_suid_sgid_sticky_and_enforces_byte_and_entry_limits() {
    use nessa_sandbox_runner::infrastructure::archive::unpack_archive_with_limits;

    let root = tempfile::tempdir().unwrap();
    let paths = RunnerPaths::under(root.path());
    let suid = root.path().join("suid.tar.zst");
    let sha = build_custom_archive(&suid, |builder| {
        let mut header = tar::Header::new_gnu();
        header.set_entry_type(tar::EntryType::Regular);
        header.set_size(4);
        header.set_mode(0o6755);
        header.set_cksum();
        builder
            .append_data(&mut header, "workspace/tool", &b"bin\n"[..])
            .unwrap();
    });
    unpack_archive(&paths, &suid, &sha).unwrap();
    let mode = fs::symlink_metadata(paths.workspace().join("tool"))
        .unwrap()
        .permissions()
        .mode()
        & 0o7777;
    assert_eq!(mode, 0o0755);

    let bomb = root.path().join("bomb.tar.zst");
    let sha = build_custom_archive(&bomb, |builder| {
        let payload = vec![0u8; 64 * 1024];
        let mut header = tar::Header::new_gnu();
        header.set_entry_type(tar::EntryType::Regular);
        header.set_size(payload.len() as u64);
        header.set_mode(0o644);
        header.set_cksum();
        builder
            .append_data(&mut header, "workspace/zeros.bin", payload.as_slice())
            .unwrap();
    });
    assert!(matches!(
        unpack_archive_with_limits(&paths, &bomb, &sha, 4 * 1024, 100),
        Err(RestoreError::LimitExceeded(_))
    ));

    let many = root.path().join("many.tar.zst");
    let sha = build_custom_archive(&many, |builder| {
        for i in 0..5 {
            let mut header = tar::Header::new_gnu();
            header.set_entry_type(tar::EntryType::Regular);
            header.set_size(1);
            header.set_mode(0o644);
            header.set_cksum();
            builder
                .append_data(&mut header, format!("workspace/f{i}"), &b"x"[..])
                .unwrap();
        }
    });
    assert!(matches!(
        unpack_archive_with_limits(&paths, &many, &sha, 1024 * 1024, 3),
        Err(RestoreError::LimitExceeded(_))
    ));
}
