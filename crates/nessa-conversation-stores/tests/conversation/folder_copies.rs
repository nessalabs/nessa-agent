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
        assert!(!pack.history);
        assert_eq!(fs::read_dir(part.path()).unwrap().count(), 2);
        assert!(git(part.path(), &["init", "-q"]));
        assert!(git(part.path(), &["check-ignore", "-q", ".env"]));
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
    let listed = Carried {
        files: vec![PathBuf::from("kept.txt"), PathBuf::from("src/secret.txt")],
        ..Carried::default()
    };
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

#[cfg(unix)]
#[test]
fn spec_projplace_004_a_copy_ignores_every_secret_it_holds() {
    use std::os::unix::fs::PermissionsExt;
    let git = |dir: &Path, args: &[&str]| {
        #[allow(clippy::disallowed_types)]
        let ran = std::process::Command::new("git")
            .current_dir(dir)
            .args(args)
            .output()
            .unwrap();
        assert!(ran.status.success(), "{ran:?}");
        String::from_utf8(ran.stdout).unwrap()
    };
    let data = tempfile::tempdir().unwrap();
    let project = tempfile::tempdir().unwrap();
    let twin = tempfile::tempdir().unwrap();
    let at = project.path();
    git(at, &["init", "-q"]);
    let write = |path: &str, text: &str| {
        fs::create_dir_all(at.join(path).parent().unwrap()).unwrap();
        fs::write(at.join(path), text).unwrap();
    };
    let first = [
        "-c",
        "user.name=T",
        "-c",
        "user.email=t@example.com",
        "commit",
        "-qm",
        "First",
        "--allow-empty",
    ];
    git(at, &first);
    write(".git/mine", ".env\n");
    let mine = at.join(".git/mine");
    git(at, &["config", "core.excludesFile", mine.to_str().unwrap()]);
    write(".env", "only this computer ignores it");
    write("own/.gitignore", "*\n");
    write("own/server.pem", "ignored by a rule that stays");
    write("own/back.pem", "a rule that travels takes it back");
    write(".git/info/exclude", "*.key\n");
    write("a.key", "ignored there too");
    write(".gitignore", "*.pfx\n!own/back.pem\n");
    write("own/both.pfx", "ignored by both");
    write(":(odd)y.key", "an odd name");
    write("own/[a] \\*?.pem", "an odder name");
    write("app/.gitignore", ".env.local\n");
    write("app/.env.local", "KEY=1");
    fs::set_permissions(at.join("app/.env.local"), fs::Permissions::from_mode(0o600)).unwrap();
    let copies = Copies::new(data.path());
    let pack = copies.pack("root", at).unwrap();
    copy_all(&copies, "root", &pack, twin.path());
    let there = twin.path();
    let mode = fs::metadata(there.join("app/.env.local"))
        .unwrap()
        .permissions();
    assert_eq!(mode.mode() & 0o777, 0o600);
    assert!(there.join("a.key").exists());
    assert!(there.join(".env").exists());
    assert!(there.join(":(odd)y.key").exists());
    assert!(there.join("own/both.pfx").exists());
    assert!(there.join("own/server.pem").exists());
    assert!(there.join("own/[a] \\*?.pem").exists());
    assert!(!there.join("own/back.pem").exists());
    git(there, &["config", "--unset", "core.excludesFile"]);
    git(there, &["add", "-A"]);
    assert_eq!(git(there, &["ls-files"]), ".gitignore\napp/.gitignore\n");

    let fresh = tempfile::tempdir().unwrap();
    let fresh = fresh.path();
    let carried = copies.carried(at).unwrap();
    let packed = write_pack(data.path(), at, &carried, false).unwrap();
    let (staged, ..) = packed.unwrap();
    copies.unpack(staged.reopen().unwrap(), fresh).unwrap();
    assert!(!fresh.join(".git/HEAD").exists());
    assert!(fresh.join("a.key").exists());
    git(fresh, &["init", "-q"]);
    git(fresh, &["add", "-A"]);
    assert_eq!(git(fresh, &["ls-files"]), ".gitignore\napp/.gitignore\n");

    let begun = tempfile::tempdir().unwrap();
    let begun = begun.path();
    git(begun, &["init", "-q"]);
    fs::create_dir_all(begun.join(".git/info")).unwrap();
    fs::write(begun.join(EXCLUDE), "*.mine").unwrap();
    for _ in 0..2 {
        copies.unpack(staged.reopen().unwrap(), begun).unwrap();
    }
    let rules = fs::read_to_string(begun.join(EXCLUDE)).unwrap();
    assert!(rules.starts_with("*.mine\n"));
    assert_eq!(rules.matches("/a.key\n").count(), 1);
    git(begun, &["add", "-A"]);
    assert_eq!(git(begun, &["ls-files"]), ".gitignore\napp/.gitignore\n");

    for starts in [true, false] {
        let taken = tempfile::tempdir().unwrap();
        let taken = taken.path();
        if starts {
            git(taken, &["init", "-q"]);
        }
        fs::create_dir_all(taken.join("app")).unwrap();
        fs::write(taken.join(".gitignore"), "!.env\n").unwrap();
        fs::write(taken.join("app/.gitignore"), "!.env.local\n").unwrap();
        copies.unpack(staged.reopen().unwrap(), taken).unwrap();
        assert!(!taken.join(".env").exists());
        assert!(!taken.join("app/.env.local").exists());
        assert!(taken.join("a.key").exists());
        git(taken, &["init", "-q"]);
        git(taken, &["add", "-A"]);
        assert_eq!(git(taken, &["ls-files"]), ".gitignore\napp/.gitignore\n");
    }

    let inside = tempfile::tempdir().unwrap();
    git(inside.path(), &["init", "-q"]);
    fs::write(inside.path().join(".gitignore"), "*.key\n").unwrap();
    let below = inside.path().join("project");
    fs::create_dir(&below).unwrap();
    copies.unpack(staged.reopen().unwrap(), &below).unwrap();
    assert!(below.join("a.key").exists());
    assert!(!below.join(".env").exists());

    let linked = tempfile::tempdir().unwrap();
    fs::create_dir_all(linked.path().join(".git/info")).unwrap();
    std::os::unix::fs::symlink(at.join("a.key"), linked.path().join(EXCLUDE)).unwrap();
    assert_eq!(
        copies.unpack(staged.reopen().unwrap(), linked.path()),
        Err(CopyRefusal::Unavailable)
    );
    assert!(!linked.path().join("a.key").exists());
}

#[cfg(unix)]
#[test]
fn spec_projplace_004_nothing_is_copied_when_the_list_of_secrets_is_refused() {
    let data = tempfile::tempdir().unwrap();
    let project = tempfile::tempdir().unwrap();
    #[allow(clippy::disallowed_types)]
    let ran = std::process::Command::new("git")
        .args(["init", "-q"])
        .current_dir(project.path())
        .status();
    assert!(ran.unwrap().success());
    fs::write(project.path().join("kept.txt"), "1").unwrap();
    use std::os::unix::fs::PermissionsExt;
    let secret = project.path().join("a.key");
    fs::write(&secret, "1").unwrap();
    fs::write(project.path().join(".gitignore"), "*.key\n").unwrap();
    fs::set_permissions(&secret, fs::Permissions::from_mode(0o000)).unwrap();
    if File::open(&secret).is_err() {
        let refused = Copies::new(data.path()).pack("root", project.path());
        assert_eq!(refused.map(|_| ()), Err(CopyRefusal::Unavailable));
    }
    fs::create_dir(project.path().join(".workspaceignore")).unwrap();
    assert_eq!(
        Copies::new(data.path())
            .pack("root", project.path())
            .map(|_| ()),
        Err(CopyRefusal::Unavailable)
    );
}

#[test]
fn a_gzip_bomb_in_non_file_pax_headers_is_refused_as_too_large() {
    let data = tempfile::tempdir().unwrap();
    let twin = tempfile::tempdir().unwrap();
    let copies = Copies::new(data.path());

    // Build a tar with an oversized PAX extension exceeding MAX_DECOMPRESSED_STREAM_BYTES
    // attached to a tiny regular file. Summing only is_file() entry sizes misses the PAX
    // payload; CappedUnpack stops GzDecoder and reports CopyRefusal::TooLarge.
    let mut staged = tempfile::NamedTempFile::new_in(data.path()).unwrap();
    {
        let gz = flate2::write::GzEncoder::new(&mut staged, flate2::Compression::fast());
        let mut builder = tar::Builder::new(gz);
        let huge_pax = vec![b'a'; (MAX_DECOMPRESSED_STREAM_BYTES + 64 * 1024) as usize];
        builder
            .append_pax_extensions([("NESSA.pad", huge_pax.as_slice())])
            .unwrap();
        let mut header = tar::Header::new_gnu();
        header.set_size(4);
        header.set_mode(0o644);
        builder
            .append_data(&mut header, "tiny.txt", b"tiny".as_slice())
            .unwrap();
        let gz = builder.into_inner().unwrap();
        gz.finish().unwrap();
    }
    let file = staged.reopen().unwrap();
    assert_eq!(copies.unpack(file, twin.path()), Err(CopyRefusal::TooLarge));
    assert!(fs::read_dir(twin.path()).unwrap().next().is_none());
}

#[test]
fn also_exclude_refuses_oversized_existing_or_arriving_exclude_file() {
    let twin = tempfile::tempdir().unwrap();
    fs::create_dir_all(twin.path().join(".git/info")).unwrap();
    fs::write(
        twin.path().join(EXCLUDE),
        vec![b'a'; (MAX_EXCLUDE_BYTES + 1) as usize],
    )
    .unwrap();
    let parent = dir_beneath(twin.path(), Path::new(".git/info"))
        .unwrap()
        .unwrap();
    let exceeded = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    let mut incoming = io::Cursor::new(b"*.secret\n");
    assert_eq!(
        also_exclude(&parent, std::ffi::OsStr::new("exclude"), &mut incoming, &exceeded),
        Err(CopyRefusal::TooLarge)
    );

    // Small existing exclude + oversized arriving exclude is also refused.
    fs::write(twin.path().join(EXCLUDE), b"*.old\n").unwrap();
    let big_incoming = vec![b'b'; (MAX_EXCLUDE_BYTES + 1) as usize];
    let mut incoming = io::Cursor::new(big_incoming);
    assert_eq!(
        also_exclude(&parent, std::ffi::OsStr::new("exclude"), &mut incoming, &exceeded),
        Err(CopyRefusal::TooLarge)
    );
}

#[cfg(unix)]
#[test]
fn anchored_write_noclobber_does_not_overwrite_a_dangling_or_live_symlink() {
    let twin = tempfile::tempdir().unwrap();
    let outside = tempfile::tempdir().unwrap();
    let live_outside = outside.path().join("live.txt");
    fs::write(&live_outside, "original").unwrap();
    std::os::unix::fs::symlink(&live_outside, twin.path().join("live-link.txt")).unwrap();
    std::os::unix::fs::symlink(
        outside.path().join("dangling.txt"),
        twin.path().join("dangling-link.txt"),
    )
    .unwrap();

    let root = AnchoredDir::open_root(twin.path()).unwrap();
    let exceeded = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    root.write_noclobber(
        std::ffi::OsStr::new("live-link.txt"),
        Some(0o644),
        &mut io::Cursor::new(b"overwritten"),
        &exceeded,
    )
    .unwrap();
    root.write_noclobber(
        std::ffi::OsStr::new("dangling-link.txt"),
        Some(0o644),
        &mut io::Cursor::new(b"created-outside"),
        &exceeded,
    )
    .unwrap();

    assert_eq!(fs::read_to_string(&live_outside).unwrap(), "original");
    assert!(!outside.path().join("dangling.txt").exists());
}
