use super::*;
use crate::{create_private_directory_tree_beneath, PrivateTempFile};
use std::{
    io::{Read, Write},
    os::windows::fs::{symlink_file, FileExt, OpenOptionsExt},
};

fn stored_dacl_receipt(file: &File) -> (Vec<u8>, SECURITY_DESCRIPTOR_CONTROL) {
    let (descriptor, length) = query_stored_dacl(file).unwrap();
    let mut control = 0;
    let mut revision = 0;
    unsafe {
        check(GetSecurityDescriptorControl(
            descriptor.as_ptr().cast_mut().cast(),
            &mut control,
            &mut revision,
        ))
        .unwrap();
    }
    let bytes =
        unsafe { std::slice::from_raw_parts(descriptor.as_ptr().cast::<u8>(), length) }.to_vec();
    (bytes, control)
}

#[test]
fn stored_protection_refuses_a_single_link_inode_accepted_by_the_provider_policy() {
    let root = tempfile::tempdir().unwrap();
    let legacy = root.path().join("legacy");
    crate::create_directory_exclusive(&legacy).unwrap();
    let external_name = legacy.join("external");
    let payload = b"single-link inode unchanged";
    fs::write(&external_name, payload).unwrap();
    let external = fs::OpenOptions::new()
        .read(true)
        .share_mode(FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE)
        .open(&external_name)
        .unwrap();
    let original_id = NativeObjectId::capture(&external).unwrap();
    let original = stored_dacl_receipt(&external);
    assert_eq!(original.1 & SE_DACL_PROTECTED, 0);
    let parent = raw_open(root.path(), GENERIC_READ, OPEN_EXISTING, null()).unwrap();
    let owner = create_protected_directory_at(&parent, OsStr::new("owned")).unwrap();
    let _destination = create_protected_subdirectory_at(&owner, OsStr::new("destination")).unwrap();
    let target_name = root.path().join("owned/destination/linked");
    fs::hard_link(&external_name, &target_name).unwrap();
    assert_eq!(information(&external).unwrap().nNumberOfLinks, 2);
    assert!(verify_file(&external).is_err());
    assert!(
        stored_dacl_receipt(&external) == original,
        "stored security changed after multi-link refusal"
    );
    fs::remove_file(&external_name).unwrap();
    let linked = fs::OpenOptions::new()
        .read(true)
        .share_mode(FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE)
        .open(&target_name)
        .unwrap();
    assert_eq!(information(&linked).unwrap().nNumberOfLinks, 1);
    assert_eq!(NativeObjectId::capture(&linked).unwrap(), original_id);
    assert!(
        stored_dacl_receipt(&linked) == original,
        "stored security changed before old provider policy"
    );
    verify_provider_acl(&linked).unwrap();
    assert!(
        stored_dacl_receipt(&linked) == original,
        "stored security changed after old provider policy"
    );
    assert!(verify_file(&linked).is_err());
    assert!(
        stored_dacl_receipt(&linked) == original,
        "stored security changed after stored-protection refusal"
    );
    assert!(
        stored_dacl_receipt(&external) == original,
        "stored security changed on original handle after refusal"
    );
    assert!(!external_name.exists());
    assert_eq!(fs::read(&target_name).unwrap(), payload);
    fs::write(&target_name, payload).unwrap();
    let mut bytes = vec![0; payload.len()];
    assert_eq!(external.seek_read(&mut bytes, 0).unwrap(), payload.len());
    assert_eq!(bytes, payload);
    assert_eq!(information(&linked).unwrap().nNumberOfLinks, 1);
    assert_eq!(NativeObjectId::capture(&linked).unwrap(), original_id);
    assert!(
        stored_dacl_receipt(&linked) == original,
        "stored security changed on linked handle after writes"
    );
    assert!(
        stored_dacl_receipt(&external) == original,
        "stored security changed on original handle after writes"
    );
}

#[test]
fn stored_protection_accepts_fresh_and_existing_private_files() {
    let root = tempfile::tempdir().unwrap();
    let private = root.path().join("private");
    create_directory(&private).unwrap();
    let path = private.join("owned");
    let mut created = open(&path, OpenMode::CreateNew).unwrap();
    created.write_all(b"private bytes").unwrap();
    let before = stored_dacl_receipt(&created);
    assert_ne!(before.1 & SE_DACL_PROTECTED, 0);
    verify_provider_acl(&created).unwrap();
    verify_file(&created).unwrap();
    assert!(
        stored_dacl_receipt(&created) == before,
        "stored security changed after fresh-file verification"
    );
    drop(created);
    let mut existing = open(&path, OpenMode::Read).unwrap();
    assert!(
        stored_dacl_receipt(&existing) == before,
        "stored security changed after reopening private file"
    );
    let mut bytes = Vec::new();
    existing.read_to_end(&mut bytes).unwrap();
    assert_eq!(bytes, b"private bytes");
    let directory = raw_open(&private, GENERIC_READ, OPEN_EXISTING, null()).unwrap();
    let pinned = create_pinned_file_at(&directory, OsStr::new("pinned")).unwrap();
    let pinned_before = stored_dacl_receipt(&pinned);
    assert_ne!(pinned_before.1 & SE_DACL_PROTECTED, 0);
    verify_provider_acl(&pinned).unwrap();
    verify_file(&pinned).unwrap();
    assert!(
        stored_dacl_receipt(&pinned) == pinned_before,
        "stored security changed after pinned-file verification"
    );
}

#[test]
fn win32_paths_use_normalized_extended_spelling_without_namespace_bypasses() {
    let actual = wide(Path::new(r"C:/private/./session.jsonl")).unwrap();
    assert_eq!(
        String::from_utf16(&actual[..actual.len() - 1]).unwrap(),
        r"\\?\C:\private\session.jsonl"
    );
    assert_eq!(actual.last(), Some(&0));
    for invalid in [
        r"C:\private\NUL.txt",
        r"C:\private\com1",
        r"C:\private\lpt¹.log",
        r"C:\private\CONOUT$",
        r"C:\private.\file",
        r"C:\private\file ",
        r"relative",
        r"C:relative",
        r"C:\private\..\other",
        r"C:\private\file:stream",
        r"\\server\share\file",
        r"\\?\C:\private\file",
        r"\\.\NUL",
        "C:\\private\\nul\0",
    ] {
        assert!(wide(Path::new(invalid)).is_err(), "{invalid:?}");
    }
}

#[test]
fn long_absolute_paths_support_private_creation_open_and_replacement() {
    let root = tempfile::tempdir().unwrap();
    let directory = root.path().join("a".repeat(120)).join("b".repeat(120));
    assert!(directory.as_os_str().encode_wide().count() > 260);
    create_directory(&directory).unwrap();
    verify_directory(&directory).unwrap();
    let from = directory.join("s".repeat(213));
    let to = directory.join("t".repeat(213));
    let mut source = open(&from, OpenMode::CreateNew).unwrap();
    source.write_all(b"replacement").unwrap();
    source.sync_all().unwrap();
    drop(source);
    drop(open(&to, OpenMode::CreateNew).unwrap());
    replace(&from, &to).unwrap();
    let mut restored = open(&to, OpenMode::Read).unwrap();
    let mut contents = String::new();
    restored.read_to_string(&mut contents).unwrap();
    assert_eq!(contents, "replacement");
    assert_eq!(
        open(&from, OpenMode::Read).unwrap_err().kind(),
        io::ErrorKind::NotFound
    );
}

#[test]
fn private_temporary_drop_has_the_capability_to_remove_its_reservation() {
    let temporary = tempfile::tempdir().unwrap();
    let root = temporary.path().join("root");
    create_directory(&root).unwrap();
    create_private_directory_tree_beneath(&root, Path::new("audit")).unwrap();

    let reserved = PrivateTempFile::new_beneath(&root, Path::new("audit")).unwrap();
    assert_eq!(fs::read_dir(root.join("audit")).unwrap().count(), 1);
    drop(reserved);

    assert_eq!(fs::read_dir(root.join("audit")).unwrap().count(), 0);
}

#[test]
fn failed_private_publication_cleans_its_reservation_without_replacing_the_winner() {
    let temporary = tempfile::tempdir().unwrap();
    let root = temporary.path().join("root");
    create_directory(&root).unwrap();
    create_private_directory_tree_beneath(&root, Path::new("audit")).unwrap();
    let destination = Path::new("audit/record.json");
    let mut winner = PrivateTempFile::new_beneath(&root, Path::new("audit")).unwrap();
    winner.as_file_mut().write_all(b"winner").unwrap();
    winner.publish_new_beneath(destination).unwrap();
    let mut loser = PrivateTempFile::new_beneath(&root, Path::new("audit")).unwrap();
    loser.as_file_mut().write_all(b"loser").unwrap();

    let error = loser.publish_new_beneath(destination).unwrap_err();

    assert_eq!(error.kind(), io::ErrorKind::AlreadyExists);
    assert_eq!(fs::read(root.join(destination)).unwrap(), b"winner");
    assert_eq!(fs::read_dir(root.join("audit")).unwrap().count(), 1);
}

fn replace_acl(file: &File, sddl: &str) {
    unsafe {
        let text: Vec<u16> = sddl.encode_utf16().chain(Some(0)).collect();
        let mut sd = null_mut();
        assert_ne!(
            ConvertStringSecurityDescriptorToSecurityDescriptorW(
                text.as_ptr(),
                1,
                &mut sd,
                null_mut()
            ),
            0
        );
        let _allocation = LocalAllocation(sd);
        let mut present = 0;
        let mut defaulted = 0;
        let mut acl = null_mut();
        assert_ne!(
            GetSecurityDescriptorDacl(sd, &mut present, &mut acl, &mut defaulted),
            0
        );
        assert_eq!(
            SetSecurityInfo(
                file.as_raw_handle(),
                SE_FILE_OBJECT,
                DACL_SECURITY_INFORMATION | PROTECTED_DACL_SECURITY_INFORMATION,
                null_mut(),
                null_mut(),
                acl,
                null_mut()
            ),
            0
        );
    }
}
#[test]
fn rejects_broad_or_inherited_permissions_and_reparse_points() {
    let root = tempfile::tempdir().unwrap();
    let directory = root.path().join("private");
    create_directory(&directory).unwrap();
    let path = directory.join("token");
    drop(open(&path, OpenMode::CreateNew).unwrap());
    let handle = raw_open(&path, GENERIC_READ | WRITE_DAC, OPEN_EXISTING, null()).unwrap();
    replace_acl(&handle, "D:P(A;;FA;;;WD)");
    assert!(open(&path, OpenMode::Read).is_err());
    drop(handle);
    let inherited = directory.join("inherited");
    std::fs::write(&inherited, b"fixture").unwrap();
    assert!(open(&inherited, OpenMode::Read).is_err());
    let safe_target = directory.join("safe-target");
    drop(open(&safe_target, OpenMode::CreateNew).unwrap());
    let link = directory.join("link");
    match symlink_file(&safe_target, &link) {
        Ok(()) => assert!(open(&link, OpenMode::Read).is_err()),
        Err(error) if error.raw_os_error() == Some(1314) => {}
        Err(error) => panic!("could not create reparse fixture: {error}"),
    }
    assert!(verify_directory(root.path()).is_err());
}
