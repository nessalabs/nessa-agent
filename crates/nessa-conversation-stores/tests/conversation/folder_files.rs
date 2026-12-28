use super::*;
use std::fs;

async fn read_all(mut file: FolderFile) -> Vec<u8> {
    let mut bytes = Vec::new();
    while let Some(chunk) = file.chunks.next().await.unwrap() {
        bytes.extend(chunk);
    }
    bytes
}

fn refusal(result: Result<FolderFile, FolderFileRefusal>) -> FolderFileRefusal {
    match result {
        Ok(_) => panic!("expected a refusal"),
        Err(refusal) => refusal,
    }
}

#[tokio::test]
async fn a_file_inside_the_folder_is_read_hashed_and_named_by_its_path() {
    let folder = tempfile::tempdir().unwrap();
    fs::create_dir(folder.path().join("out")).unwrap();
    fs::write(folder.path().join("out/plan.md"), b"# Plan\n").unwrap();
    let file = LocalFolderFiles
        .open(folder.path(), "out/plan.md")
        .await
        .unwrap();
    assert_eq!(file.name, "plan.md");
    assert_eq!(file.size, 7);
    assert_eq!(
        file.digest,
        Sha256Digest::from_bytes(Sha256::digest(b"# Plan\n").into())
    );
    assert_eq!(read_all(file).await, b"# Plan\n");
    let absolute = folder.path().join("out/plan.md");
    let file = LocalFolderFiles
        .open(folder.path(), absolute.to_str().unwrap())
        .await
        .unwrap();
    assert_eq!(file.size, 7);
}

#[tokio::test]
async fn a_path_that_leads_outside_the_folder_is_refused() {
    let root = tempfile::tempdir().unwrap();
    let folder = root.path().join("chat");
    fs::create_dir(&folder).unwrap();
    fs::write(root.path().join("secret.txt"), b"secret").unwrap();
    assert_eq!(
        refusal(LocalFolderFiles.open(&folder, "../secret.txt").await),
        FolderFileRefusal::OutsideFolder
    );
    let absolute = root.path().join("secret.txt");
    assert_eq!(
        refusal(
            LocalFolderFiles
                .open(&folder, absolute.to_str().unwrap())
                .await
        ),
        FolderFileRefusal::OutsideFolder
    );
}

#[cfg(unix)]
#[tokio::test]
async fn a_link_that_escapes_the_folder_is_refused_and_one_inside_is_followed() {
    let root = tempfile::tempdir().unwrap();
    let folder = root.path().join("chat");
    fs::create_dir(&folder).unwrap();
    fs::write(root.path().join("secret.txt"), b"secret").unwrap();
    fs::write(folder.join("real.txt"), b"inside").unwrap();
    std::os::unix::fs::symlink(root.path().join("secret.txt"), folder.join("leak.txt")).unwrap();
    std::os::unix::fs::symlink(root.path(), folder.join("up")).unwrap();
    std::os::unix::fs::symlink(folder.join("real.txt"), folder.join("alias.txt")).unwrap();
    assert_eq!(
        refusal(LocalFolderFiles.open(&folder, "leak.txt").await),
        FolderFileRefusal::OutsideFolder
    );
    assert_eq!(
        refusal(LocalFolderFiles.open(&folder, "up/secret.txt").await),
        FolderFileRefusal::OutsideFolder
    );
    let alias = LocalFolderFiles.open(&folder, "alias.txt").await.unwrap();
    assert_eq!(alias.name, "alias.txt");
    assert_eq!(read_all(alias).await, b"inside");
}

#[tokio::test]
async fn a_missing_empty_or_non_file_path_is_refused_by_what_it_is() {
    let folder = tempfile::tempdir().unwrap();
    fs::create_dir(folder.path().join("dir")).unwrap();
    fs::write(folder.path().join("empty.txt"), b"").unwrap();
    assert_eq!(
        refusal(LocalFolderFiles.open(folder.path(), "missing.txt").await),
        FolderFileRefusal::NotFound
    );
    assert_eq!(
        refusal(LocalFolderFiles.open(folder.path(), "").await),
        FolderFileRefusal::NotFound
    );
    assert_eq!(
        refusal(LocalFolderFiles.open(folder.path(), "dir").await),
        FolderFileRefusal::NotAFile
    );
    assert_eq!(
        refusal(LocalFolderFiles.open(folder.path(), "empty.txt").await),
        FolderFileRefusal::Empty
    );
}

#[tokio::test]
async fn a_file_over_the_published_bound_is_refused_too_large() {
    let folder = tempfile::tempdir().unwrap();
    let file = File::create(folder.path().join("big.bin")).unwrap();
    file.set_len(PublishedFile::MAX_BYTES + 1).unwrap();
    assert_eq!(
        refusal(LocalFolderFiles.open(folder.path(), "big.bin").await),
        FolderFileRefusal::TooLarge
    );
}

#[tokio::test]
async fn bytes_that_change_after_hashing_are_read_as_they_are_now() {
    let folder = tempfile::tempdir().unwrap();
    fs::write(folder.path().join("draft.txt"), b"first").unwrap();
    let file = LocalFolderFiles
        .open(folder.path(), "draft.txt")
        .await
        .unwrap();
    let hashed = file.digest;
    fs::write(folder.path().join("draft.txt"), b"second!").unwrap();
    let bytes = read_all(file).await;
    assert_ne!(
        Sha256Digest::from_bytes(Sha256::digest(&bytes).into()),
        hashed
    );
}

#[cfg(unix)]
#[test]
fn a_folder_swapped_for_a_link_after_the_check_is_never_walked_through() {
    let root = tempfile::tempdir().unwrap();
    let folder = root.path().join("chat");
    let outside = root.path().join("outside");
    fs::create_dir_all(&folder).unwrap();
    fs::create_dir_all(&outside).unwrap();
    fs::write(outside.join("report.txt"), b"secret").unwrap();
    std::os::unix::fs::symlink(&outside, folder.join("out")).unwrap();
    let folder = folder.canonicalize().unwrap();
    let swapped = nessa_local_storage::open_in_folder(&folder, Path::new("out/report.txt"));
    assert_eq!(
        swapped.err().map(open_refusal),
        Some(FolderFileRefusal::OutsideFolder)
    );
    fs::create_dir(folder.join("real")).unwrap();
    fs::write(folder.join("real/report.txt"), b"inside").unwrap();
    let real = nessa_local_storage::open_in_folder(&folder, Path::new("real/report.txt"));
    let mut file = real.unwrap();
    let mut bytes = Vec::new();
    file.read_to_end(&mut bytes).unwrap();
    assert_eq!(bytes, b"inside");
}

#[tokio::test]
async fn spec_nudge_005_a_resolved_file_says_where_it_is_inside_the_folder() {
    let folder = tempfile::tempdir().unwrap();
    fs::create_dir_all(folder.path().join("out/sub dir")).unwrap();
    fs::write(folder.path().join("out/sub dir/brief.md"), b"# Brief\n").unwrap();
    let absolute = folder.path().join("out/sub dir/brief.md");
    for asked in ["out/sub dir/brief.md", absolute.to_str().unwrap()] {
        let found = LocalFolderFiles
            .resolve(folder.path(), asked)
            .await
            .unwrap();
        assert_eq!(found.inside, "out/sub dir/brief.md", "{asked}");
        assert_eq!(found.real, absolute.canonicalize().unwrap());
    }
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink("out/sub dir/brief.md", folder.path().join("link.md")).unwrap();
        let found = LocalFolderFiles
            .resolve(folder.path(), "link.md")
            .await
            .unwrap();
        assert_eq!(found.inside, "out/sub dir/brief.md");
    }
}
