use super::*;

fn noise(len: usize) -> Vec<u8> {
    let mut out = Vec::with_capacity(len + 32);
    let mut block = Sha256::digest(b"noise").to_vec();
    while out.len() < len {
        block = Sha256::digest(&block).to_vec();
        out.extend_from_slice(&block);
    }
    out.truncate(len);
    out
}

fn copy_all(copies: &Copies, key: &str, pack: &FolderPack, twin: &Path) -> SeedState {
    let mut offset = 0;
    loop {
        let data = copies.read(key, &pack.digest, offset).unwrap();
        let state = copies
            .receive(
                "twin",
                twin,
                &SeedChunk {
                    digest: pack.digest.clone(),
                    size: pack.size,
                    offset,
                    data: data.clone(),
                },
            )
            .unwrap();
        match state {
            SeedState::Seeded => return state,
            SeedState::Receiving { received } => {
                assert!(!data.is_empty(), "the pack ended before the copy landed");
                offset = received;
            }
        }
    }
}

#[test]
fn a_folder_lands_in_its_twin_once_and_never_over_what_the_twin_holds() {
    let data = tempfile::tempdir().unwrap();
    let folder = tempfile::tempdir().unwrap();
    let twin = tempfile::tempdir().unwrap();
    fs::create_dir_all(folder.path().join("src/deep")).unwrap();
    fs::write(folder.path().join("README.md"), "hello").unwrap();
    let big = noise(200_000);
    fs::write(folder.path().join("src/deep/big.bin"), &big).unwrap();
    #[cfg(unix)]
    std::os::unix::fs::symlink("/etc/hosts", folder.path().join("outside")).unwrap();
    fs::write(twin.path().join("README.md"), "the twin's own").unwrap();
    fs::write(folder.path().join("run.sh"), "#!/bin/sh\n").unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(
            folder.path().join("run.sh"),
            fs::Permissions::from_mode(0o755),
        )
        .unwrap();
    }

    let copies = Copies::new(data.path());
    let pack = copies.pack("root", folder.path()).unwrap();
    assert!(!pack.history);
    assert!(pack.size > COPY_CHUNK_BYTES as u64);
    assert_eq!(
        copy_all(&copies, "root", &pack, twin.path()),
        SeedState::Seeded
    );

    assert_eq!(fs::read(twin.path().join("src/deep/big.bin")).unwrap(), big);
    assert_eq!(
        fs::read_to_string(twin.path().join("README.md")).unwrap(),
        "the twin's own"
    );
    assert!(fs::symlink_metadata(twin.path().join("outside")).is_err());
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = fs::metadata(twin.path().join("run.sh"))
            .unwrap()
            .permissions()
            .mode();
        assert_eq!(mode & 0o777, 0o755, "a program stays one");
    }
    let mut left = Vec::new();
    let mut dirs = vec![twin.path().to_path_buf()];
    while let Some(dir) = dirs.pop() {
        for entry in fs::read_dir(dir).unwrap().flatten() {
            if entry.file_type().unwrap().is_dir() {
                dirs.push(entry.path());
            } else if entry
                .file_name()
                .to_string_lossy()
                .starts_with(".nessa-copy-")
            {
                left.push(entry.path());
            }
        }
    }
    assert!(left.is_empty(), "staged files left behind: {left:?}");

    fs::write(folder.path().join("later.txt"), "later").unwrap();
    let again = copies.pack("root", folder.path()).unwrap();
    assert_eq!(
        copy_all(&copies, "root", &again, twin.path()),
        SeedState::Seeded
    );
    assert!(!twin.path().join("later.txt").exists());
}

#[test]
fn a_piece_out_of_order_is_not_taken_and_the_answer_says_where_to_go_on() {
    let data = tempfile::tempdir().unwrap();
    let folder = tempfile::tempdir().unwrap();
    let twin = tempfile::tempdir().unwrap();
    let big = noise(100_000);
    fs::write(folder.path().join("big.bin"), big).unwrap();
    let copies = Copies::new(data.path());
    let pack = copies.pack("root", folder.path()).unwrap();
    let first = copies.read("root", &pack.digest, 0).unwrap();
    let chunk = |offset: u64, data: Vec<u8>| SeedChunk {
        digest: pack.digest.clone(),
        size: pack.size,
        offset,
        data,
    };
    assert_eq!(
        copies
            .receive("twin", twin.path(), &chunk(0, first.clone()))
            .unwrap(),
        SeedState::Receiving {
            received: first.len() as u64
        }
    );
    assert_eq!(
        copies
            .receive("twin", twin.path(), &chunk(0, first.clone()))
            .unwrap(),
        SeedState::Receiving {
            received: first.len() as u64
        }
    );
    assert_eq!(
        copies
            .receive("twin", twin.path(), &chunk(0, Vec::new()))
            .unwrap(),
        SeedState::Receiving {
            received: first.len() as u64
        }
    );
    let unknown = SeedChunk {
        digest: format!("sha256:{}", "0".repeat(64)),
        size: 1,
        offset: 0,
        data: Vec::new(),
    };
    assert_eq!(
        copies.receive("twin", twin.path(), &unknown).unwrap(),
        SeedState::Receiving { received: 0 }
    );
    assert!(!copies
        .seeds("twin")
        .join(format!("{}.part", "0".repeat(64)))
        .exists());
    fs::write(folder.path().join("more.bin"), noise(10)).unwrap();
    let newer = copies.pack("root", folder.path()).unwrap();
    let piece = copies.read("root", &newer.digest, 0).unwrap();
    copies
        .receive(
            "twin",
            twin.path(),
            &SeedChunk {
                digest: newer.digest.clone(),
                size: newer.size,
                offset: 0,
                data: piece,
            },
        )
        .unwrap();
    assert!(!copies
        .seeds("twin")
        .join(format!("{}.part", &pack.digest["sha256:".len()..]))
        .exists());
}

#[test]
fn bytes_that_are_not_the_ones_named_are_let_go() {
    let data = tempfile::tempdir().unwrap();
    let twin = tempfile::tempdir().unwrap();
    let copies = Copies::new(data.path());
    let named = format!("sha256:{}", "0".repeat(64));
    let chunk = SeedChunk {
        digest: named.clone(),
        size: 3,
        offset: 0,
        data: b"abc".to_vec(),
    };
    assert_eq!(
        copies.receive("twin", twin.path(), &chunk),
        Err(CopyRefusal::Mismatch)
    );
    assert_eq!(
        copies
            .receive(
                "twin",
                twin.path(),
                &SeedChunk {
                    data: Vec::new(),
                    ..chunk
                }
            )
            .unwrap(),
        SeedState::Receiving { received: 0 }
    );
}

#[test]
fn a_pack_read_by_an_older_digest_is_gone() {
    let data = tempfile::tempdir().unwrap();
    let folder = tempfile::tempdir().unwrap();
    fs::write(folder.path().join("a.txt"), "one").unwrap();
    let copies = Copies::new(data.path());
    let first = copies.pack("root", folder.path()).unwrap();
    fs::write(folder.path().join("a.txt"), "two").unwrap();
    let second = copies.pack("root", folder.path()).unwrap();
    assert_ne!(first.digest, second.digest);
    assert_eq!(
        copies.read("root", &first.digest, 0),
        Err(CopyRefusal::Gone)
    );
    assert!(copies.read("root", &second.digest, 0).is_ok());
}

#[test]
fn spec_projplace_004_a_git_work_tree_is_copied_with_its_history_and_ignored_secrets() {
    let git = |dir: &Path, args: &[&str]| {
        #[allow(clippy::disallowed_types)]
        let status = std::process::Command::new("git")
            .current_dir(dir)
            .args(args)
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .env("HOME", dir)
            .status();
        status.map(|status| status.success()).unwrap_or(false)
    };
    let data = tempfile::tempdir().unwrap();
    let folder = tempfile::tempdir().unwrap();
    let twin = tempfile::tempdir().unwrap();
    if !git(folder.path(), &["init", "-q"]) {
        return;
    }
    fs::write(folder.path().join(".gitignore"), "target/\n.env\n").unwrap();
    fs::create_dir_all(folder.path().join("target")).unwrap();
    fs::write(folder.path().join("target/built.o"), "ignored").unwrap();
    fs::write(folder.path().join("kept.rs"), "fn main() {}").unwrap();
    fs::write(folder.path().join(".env"), "KEY=1").unwrap();
    fs::create_dir_all(folder.path().join("app")).unwrap();
    fs::write(folder.path().join("app/.env"), "KEY=2").unwrap();
    let copies = Copies::new(data.path());
    let pack = copies.pack("root", folder.path()).unwrap();
    assert!(pack.history);
    assert_eq!(
        copy_all(&copies, "root", &pack, twin.path()),
        SeedState::Seeded
    );
    assert!(twin.path().join("kept.rs").is_file());
    assert!(twin.path().join(".gitignore").is_file());
    assert!(twin.path().join(".git/HEAD").is_file());
    assert!(!twin.path().join("target").exists());
    #[cfg(unix)]
    {
        assert_eq!(fs::read(twin.path().join(".env")).unwrap(), b"KEY=1");
        let part = tempfile::tempdir().unwrap();
        let pack = copies.pack("app", &folder.path().join("app")).unwrap();
        let data = tempfile::tempdir().unwrap();
        let copies_there = Copies::new(data.path());
        let whole = copies.read("app", &pack.digest, 0).unwrap();
        let landed = copies_there.receive(
            "twin",
            part.path(),
            &SeedChunk {
                digest: pack.digest,
                size: pack.size,
                offset: 0,
                data: whole,
            },
        );
        assert_eq!(landed, Ok(SeedState::Seeded));
        assert_eq!(fs::read(part.path().join(".env")).unwrap(), b"KEY=2");
        assert_eq!(fs::read_dir(part.path()).unwrap().count(), 1);
    }
}

#[test]
fn a_copy_never_writes_through_a_link_the_twin_holds() {
    let data = tempfile::tempdir().unwrap();
    let folder = tempfile::tempdir().unwrap();
    let twin = tempfile::tempdir().unwrap();
    let outside = tempfile::tempdir().unwrap();
    fs::create_dir_all(folder.path().join("src")).unwrap();
    fs::write(folder.path().join("src/new.txt"), "new").unwrap();
    fs::write(folder.path().join("kept.txt"), "kept").unwrap();
    #[cfg(unix)]
    std::os::unix::fs::symlink(outside.path(), twin.path().join("src")).unwrap();
    let copies = Copies::new(data.path());
    let pack = copies.pack("root", folder.path()).unwrap();
    assert_eq!(
        copy_all(&copies, "root", &pack, twin.path()),
        SeedState::Seeded
    );
    assert_eq!(
        fs::read_to_string(twin.path().join("kept.txt")).unwrap(),
        "kept"
    );
    assert!(
        !outside.path().join("new.txt").exists(),
        "written through the link"
    );
}

#[test]
fn a_pack_that_would_unpack_past_the_bound_writes_nothing() {
    let data = tempfile::tempdir().unwrap();
    let folder = tempfile::tempdir().unwrap();
    let twin = tempfile::tempdir().unwrap();
    fs::write(folder.path().join("small.txt"), "small").unwrap();
    fs::write(
        folder.path().join("zeros.bin"),
        vec![0u8; (MAX_UNPACKED_BYTES + 1) as usize],
    )
    .unwrap();
    let copies = Copies::new(data.path());
    let pack = copies.pack("root", folder.path()).unwrap();
    assert!(pack.size < COPY_CHUNK_BYTES as u64);
    let piece = copies.read("root", &pack.digest, 0).unwrap();
    let chunk = SeedChunk {
        digest: pack.digest.clone(),
        size: pack.size,
        offset: 0,
        data: piece,
    };
    assert_eq!(
        copies.receive("twin", twin.path(), &chunk),
        Err(CopyRefusal::TooLarge)
    );
    assert!(
        fs::read_dir(twin.path()).unwrap().next().is_none(),
        "nothing written"
    );
}

#[cfg(unix)]
#[test]
fn a_file_under_a_linked_folder_is_left_behind() {
    let data = tempfile::tempdir().unwrap();
    let folder = tempfile::tempdir().unwrap();
    let outside = tempfile::tempdir().unwrap();
    fs::write(outside.path().join("secret.txt"), "secret").unwrap();
    fs::write(folder.path().join("kept.txt"), "kept").unwrap();
    std::os::unix::fs::symlink(outside.path(), folder.path().join("src")).unwrap();
    let listed = [PathBuf::from("kept.txt"), PathBuf::from("src/secret.txt")];
    let (staged, size, digest) = write_pack(data.path(), folder.path(), &listed, false)
        .unwrap()
        .unwrap();
    let mut names = Vec::new();
    let mut archive = tar::Archive::new(flate2::read::GzDecoder::new(
        File::open(staged.path()).unwrap(),
    ));
    for entry in archive.entries().unwrap() {
        names.push(entry.unwrap().path().unwrap().into_owned());
    }
    assert_eq!(names, vec![PathBuf::from("kept.txt")]);
    assert!(size > 0 && valid_digest(&digest));
}

#[test]
fn a_work_tree_git_cannot_list_is_not_copied_whole() {
    let data = tempfile::tempdir().unwrap();
    let folder = tempfile::tempdir().unwrap();
    fs::create_dir(folder.path().join(".git")).unwrap();
    fs::write(folder.path().join(".env"), "SECRET=1").unwrap();
    let mut copies = Copies::new(data.path());
    copies.git = PathBuf::from("/nonexistent/git");
    assert_eq!(
        copies.pack("root", folder.path()).map(|_| ()),
        Err(CopyRefusal::Unavailable)
    );
}
