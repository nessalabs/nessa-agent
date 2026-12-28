use super::*;
use std::os::unix::fs::{symlink, MetadataExt, PermissionsExt};

fn folder() -> (tempfile::TempDir, String) {
    let dir = tempfile::tempdir().unwrap();
    let root = std::fs::canonicalize(dir.path()).unwrap();
    std::fs::create_dir(root.join("shared")).unwrap();
    std::fs::write(root.join("shared/a.txt"), b"inside").unwrap();
    std::fs::create_dir(root.join("sharedextra")).unwrap();
    std::fs::write(root.join("sharedextra/secret"), b"outside").unwrap();
    let shared = root.join("shared").to_str().unwrap().to_owned();
    (dir, shared)
}

fn refused(root: &str, path: &str) -> WalkRefusal {
    match LocalDirectoryFiles.walk(root, path) {
        Err(refusal) => refusal,
        Ok(walked) => walked.read(1024).unwrap_err(),
    }
}

#[test]
fn lists_and_reads_inside_the_folder() {
    let (_dir, root) = folder();
    let listed = LocalDirectoryFiles
        .walk(&root, "")
        .unwrap()
        .list(10)
        .unwrap();
    assert_eq!(listed.len(), 1);
    assert_eq!(listed[0].name, "a.txt");
    assert!(listed[0].file);
    let read = LocalDirectoryFiles.walk(&root, "./a.txt").unwrap();
    assert_eq!(read.read(1024).unwrap(), b"inside");
    assert_eq!(read.read(3), Err(WalkRefusal::TooLarge));
}

#[test]
fn never_leaves_the_folder() {
    let (_dir, root) = folder();
    assert_eq!(refused(&root, "../sharedextra/secret"), WalkRefusal::Leaves);
    assert_eq!(refused(&root, "/etc/hostname"), WalkRefusal::Leaves);
    symlink("../sharedextra/secret", format!("{root}/link")).unwrap();
    assert_eq!(refused(&root, "link"), WalkRefusal::Leaves);
    symlink("../sharedextra", format!("{root}/dir")).unwrap();
    assert_eq!(refused(&root, "dir/secret"), WalkRefusal::Leaves);
    let walked = LocalDirectoryFiles.walk(&root, "link").unwrap();
    assert_eq!(walked.write(b"x"), Err(WalkRefusal::Leaves));
    assert_eq!(
        std::fs::read(format!("{root}extra/secret")).unwrap(),
        b"outside"
    );
}

#[test]
fn a_file_used_as_a_folder_is_not_a_folder() {
    let (_dir, root) = folder();
    assert_eq!(refused(&root, "a.txt/b"), WalkRefusal::NotFolder);
    let listed = LocalDirectoryFiles.walk(&root, "a.txt").unwrap().list(10);
    assert_eq!(listed.unwrap_err(), WalkRefusal::NotFolder);
}

#[test]
fn a_folder_moved_out_after_the_walk_is_refused() {
    let (_dir, root) = folder();
    std::fs::create_dir(format!("{root}/sub")).unwrap();
    std::fs::write(format!("{root}/sub/a.txt"), b"inside").unwrap();
    let walked = LocalDirectoryFiles.walk(&root, "sub/a.txt").unwrap();
    std::fs::rename(format!("{root}/sub"), format!("{root}extra/sub")).unwrap();
    assert_eq!(walked.write(b"x"), Err(WalkRefusal::Leaves));
    assert_eq!(walked.read(1024), Err(WalkRefusal::Leaves));
    assert_eq!(
        std::fs::read(format!("{root}extra/sub/a.txt")).unwrap(),
        b"inside"
    );
}

#[test]
fn a_symlinked_root_is_refused() {
    let (dir, root) = folder();
    let alias = dir.path().join("alias");
    symlink(&root, &alias).unwrap();
    assert!(matches!(
        LocalDirectoryFiles.walk(alias.to_str().unwrap(), "a.txt"),
        Err(WalkRefusal::Leaves)
    ));
}

#[test]
fn a_name_swapped_after_the_walk_is_refused() {
    let (_dir, root) = folder();
    std::fs::create_dir(format!("{root}/sub")).unwrap();
    std::fs::write(format!("{root}/sub/b"), b"b").unwrap();
    let walked = LocalDirectoryFiles.walk(&root, "sub/b").unwrap();
    std::fs::remove_file(format!("{root}/sub/b")).unwrap();
    symlink(format!("{root}extra/secret"), format!("{root}/sub/b")).unwrap();
    assert_eq!(walked.read(1024), Err(WalkRefusal::Leaves));
    assert_eq!(walked.write(b"x"), Err(WalkRefusal::Leaves));
    assert_eq!(
        std::fs::read(format!("{root}extra/secret")).unwrap(),
        b"outside"
    );
}

#[test]
fn special_files_are_refused_without_blocking() {
    let (_dir, root) = folder();
    let fifo = std::ffi::CString::new(format!("{root}/fifo")).unwrap();
    // SAFETY: a NUL-terminated path.
    assert_eq!(unsafe { libc::mkfifo(fifo.as_ptr(), 0o600) }, 0);
    let walked = LocalDirectoryFiles.walk(&root, "fifo").unwrap();
    assert_eq!(walked.read(1024), Err(WalkRefusal::Special));
    assert_eq!(walked.write(b"x"), Err(WalkRefusal::Special));
    let _socket = std::os::unix::net::UnixListener::bind(format!("{root}/sock")).unwrap();
    assert_eq!(refused(&root, "sock"), WalkRefusal::Special);
}

#[test]
fn writes_create_or_replace_only_under_an_existing_parent() {
    let (_dir, root) = folder();
    LocalDirectoryFiles
        .walk(&root, "new.txt")
        .unwrap()
        .write(b"made")
        .unwrap();
    assert_eq!(std::fs::read(format!("{root}/new.txt")).unwrap(), b"made");
    LocalDirectoryFiles
        .walk(&root, "a.txt")
        .unwrap()
        .write(b"b")
        .unwrap();
    assert_eq!(std::fs::read(format!("{root}/a.txt")).unwrap(), b"b");
    assert!(matches!(
        LocalDirectoryFiles.walk(&root, "missing/new.txt"),
        Err(WalkRefusal::Missing)
    ));
}

#[test]
fn a_file_is_replaced_in_place_only_while_it_is_what_was_read() {
    let (_dir, root) = folder();
    let path = format!("{root}/a.txt");
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o640)).unwrap();
    let before = std::fs::metadata(&path).unwrap();
    let walked = LocalDirectoryFiles.walk(&root, "a.txt").unwrap();
    walked.replace(b"inside", b"it").unwrap();
    assert_eq!(std::fs::read(&path).unwrap(), b"it");
    let after = std::fs::metadata(&path).unwrap();
    assert_eq!((after.ino(), after.mode()), (before.ino(), before.mode()));

    let changed = Err(WalkRefusal::Changed);
    std::fs::write(&path, b"the person's").unwrap();
    assert_eq!(walked.replace(b"it", b"mine"), changed);
    assert_eq!(walked.replace(b"the person", b"mine"), changed);
    assert_eq!(std::fs::read(&path).unwrap(), b"the person's");
    std::fs::remove_file(&path).unwrap();
    let missing = Err(WalkRefusal::Missing);
    assert_eq!(walked.replace(b"the person's", b"mine"), missing);
    symlink(format!("{root}extra/secret"), &path).unwrap();
    let leaves = Err(WalkRefusal::Leaves);
    assert_eq!(walked.replace(b"outside", b"mine"), leaves);
}
