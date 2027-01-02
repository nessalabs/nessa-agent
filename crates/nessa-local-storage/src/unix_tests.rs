use super::*;

fn created_directory(parent_path: &Path, name: &str) -> CreatedPrivateDirectory {
    let parent = OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NOFOLLOW | libc::O_DIRECTORY | libc::O_CLOEXEC)
        .open(parent_path)
        .unwrap();
    let name = CString::new(name).unwrap();
    let child = open_child_locator_directory(&parent, &name).unwrap();
    let metadata = child.metadata().unwrap();
    CreatedPrivateDirectory {
        parent,
        name,
        device: metadata.dev(),
        inode: metadata.ino(),
        directory: Some(child),
    }
}

#[test]
fn rollback_preserves_a_replacement_at_the_created_name() {
    let root = tempfile::tempdir_in(std::env::current_dir().unwrap()).unwrap();
    let child = root.path().join("child");
    create_directory(&child).unwrap();
    let created = created_directory(root.path(), "child");
    fs::rename(&child, root.path().join("original-child")).unwrap();
    create_directory(&child).unwrap();

    let failures = rollback_created_directories(vec![created]);
    assert_eq!(
        failures,
        ["created private directory was replaced before rollback"]
    );
    assert!(child.is_dir());
}

#[test]
fn sync_failure_rolls_back_the_exact_new_leaf() {
    let root = tempfile::tempdir_in(std::env::current_dir().unwrap()).unwrap();
    let private_root = root.path().join("private-root");
    let child = private_root.join("child");
    let mut syncs = 0;
    let error = create_private_directory_path_with(&child, open_child_locator_directory, |_| {
        syncs += 1;
        if syncs == 2 {
            Err(io::Error::other("injected sync failure"))
        } else {
            Ok(())
        }
    })
    .unwrap_err();

    assert_eq!(error.to_string(), "injected sync failure");
    assert!(!child.exists());
    assert!(!private_root.exists());
}

#[test]
fn reopen_failure_after_creation_preserves_the_unretained_leaf() {
    let root = tempfile::tempdir_in(std::env::current_dir().unwrap()).unwrap();
    let private_root = root.path().join("private-root");
    let child = private_root.join("child");
    let mut target_opens = 0;
    let error = create_private_directory_path_with(
        &child,
        |parent, name| {
            if name.as_bytes() == b"child" {
                target_opens += 1;
                if target_opens == 2 {
                    return Err(io::Error::other("injected reopen failure"));
                }
            }
            open_child_locator_directory(parent, name)
        },
        File::sync_all,
    )
    .unwrap_err();

    let message = error.to_string();
    assert!(message.contains("injected reopen failure"));
    assert!(message.contains("created private directory identity was not retained"));
    assert!(message.contains("private directory rollback failed"));
    assert!(child.is_dir());
    assert!(private_root.is_dir());
}

#[test]
fn retained_open_failure_rolls_back_root_and_child_as_one_transaction() {
    let parent = tempfile::tempdir_in(std::env::current_dir().unwrap()).unwrap();
    let private_root = parent.path().join("private-root");
    let directory = private_root.join("journal");

    let error = create_private_directory_path_and_then(&directory, || {
        Err::<(), _>(io::Error::other("injected retained-open failure"))
    })
    .unwrap_err();

    assert_eq!(error.to_string(), "injected retained-open failure");
    assert!(!directory.exists());
    assert!(!private_root.exists());
}

#[test]
fn retained_open_failure_preserves_a_preexisting_private_root() {
    let parent = tempfile::tempdir_in(std::env::current_dir().unwrap()).unwrap();
    let private_root = parent.path().join("private-root");
    create_directory(&private_root).unwrap();
    let directory = private_root.join("journal");

    create_private_directory_path_and_then(&directory, || {
        Err::<(), _>(io::Error::other("injected retained-open failure"))
    })
    .unwrap_err();

    assert!(private_root.is_dir());
    assert!(!directory.exists());
}

#[test]
fn retained_open_failure_preserves_replacement_and_reports_cleanup_failure() {
    let parent = tempfile::tempdir_in(std::env::current_dir().unwrap()).unwrap();
    let private_root = parent.path().join("private-root");
    let directory = private_root.join("journal");
    let original = private_root.join("original-journal");

    let error = create_private_directory_path_and_then(&directory, || {
        fs::rename(&directory, &original)?;
        create_directory(&directory)?;
        Err::<(), _>(io::Error::other("injected retained-open failure"))
    })
    .unwrap_err();

    assert!(directory.is_dir());
    let message = error.to_string();
    assert!(message.contains("injected retained-open failure"));
    assert!(message.contains("created private directory was replaced before rollback"));
    assert!(message.contains("private directory rollback failed"));
}

#[test]
fn retained_open_failure_preserves_nonempty_tree_and_combines_diagnostics() {
    let parent = tempfile::tempdir_in(std::env::current_dir().unwrap()).unwrap();
    let private_root = parent.path().join("private-root");
    let directory = private_root.join("journal");
    let occupant = directory.join("record");

    let error = create_private_directory_path_and_then(&directory, || {
        fs::write(&occupant, b"occupied")?;
        Err::<(), _>(io::Error::other("injected retained-open failure"))
    })
    .unwrap_err();

    assert!(occupant.is_file());
    let message = error.to_string();
    assert!(message.contains("injected retained-open failure"));
    assert!(message.contains("private directory rollback failed"));
}

#[test]
fn rollback_reports_a_created_directory_that_became_nonempty() {
    let root = tempfile::tempdir_in(std::env::current_dir().unwrap()).unwrap();
    let child = root.path().join("child");
    create_directory(&child).unwrap();
    let created = created_directory(root.path(), "child");
    fs::write(child.join("later"), b"occupied").unwrap();

    let failures = rollback_created_directories(vec![created]);
    assert_eq!(failures.len(), 1);
    assert!(child.join("later").is_file());
}
