use std::fs;
use std::path::Path;

use nessa_app_package::{
    read_package_folder, scaffold_page_package, verify_inline_package, FolderRefusal, APP_MANIFEST,
    MAX_MANIFEST_BYTES, MAX_PACKAGE_BYTES,
};

const PAGE: &[u8] = b"<!doctype html><title>Notes</title>";

fn app_in(folder: &Path) -> String {
    let package = scaffold_page_package("notes".into(), "1.0.0".into(), PAGE).unwrap();
    fs::write(folder.join(APP_MANIFEST), package.manifest().json()).unwrap();
    for (path, bytes) in package.assets() {
        let place = folder.join(path);
        fs::create_dir_all(place.parent().unwrap()).unwrap();
        fs::write(place, bytes).unwrap();
    }
    package.digest()
}

fn page_in(folder: &Path) -> std::path::PathBuf {
    let package = scaffold_page_package("notes".into(), "1.0.0".into(), PAGE).unwrap();
    folder.join(package.manifest().entrypoint())
}

fn refusal(folder: &Path) -> FolderRefusal {
    read_package_folder(folder).unwrap_err()
}

#[test]
fn spec_plugin_021_an_app_is_read_from_its_folder_byte_for_byte() {
    let folder = tempfile::tempdir().unwrap();
    let digest = app_in(folder.path());
    fs::write(folder.path().join("notes.txt"), "not part of the app").unwrap();
    let package = verify_inline_package(&read_package_folder(folder.path()).unwrap()).unwrap();
    assert_eq!(package.digest(), digest);
    assert!(package.asset("notes.txt").is_none());
}

#[test]
fn spec_plugin_021_the_sample_app_in_this_repository_is_read() {
    let sample = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../packages/nessa-client/examples/student-workspace");
    let package = verify_inline_package(&read_package_folder(&sample).unwrap()).unwrap();
    assert_eq!(package.manifest().app_id().as_str(), "student-workspace");
}

#[test]
fn spec_plugin_021_a_folder_that_holds_no_whole_app_says_which() {
    let folder = tempfile::tempdir().unwrap();
    assert_eq!(refusal(folder.path()), FolderRefusal::NoApp);
    assert_eq!(
        refusal(&folder.path().join("gone")),
        FolderRefusal::Unreadable
    );

    fs::write(folder.path().join(APP_MANIFEST), "{}").unwrap();
    assert_eq!(refusal(folder.path()), FolderRefusal::Invalid);
    fs::write(
        folder.path().join(APP_MANIFEST),
        " ".repeat(MAX_MANIFEST_BYTES + 1),
    )
    .unwrap();
    assert_eq!(refusal(folder.path()), FolderRefusal::Invalid);

    app_in(folder.path());
    let page = page_in(folder.path());
    fs::write(&page, b"<!doctype html><title>Edited</title>").unwrap();
    assert_eq!(refusal(folder.path()), FolderRefusal::Changed);
    fs::write(&page, vec![b'a'; MAX_PACKAGE_BYTES + 2]).unwrap();
    assert_eq!(refusal(folder.path()), FolderRefusal::Changed);
    fs::remove_file(&page).unwrap();
    assert_eq!(refusal(folder.path()), FolderRefusal::MissingFile);
    fs::create_dir(&page).unwrap();
    assert_eq!(refusal(folder.path()), FolderRefusal::Unreadable);
}

#[test]
fn spec_plugin_021_an_app_declared_past_the_profile_is_too_large() {
    let folder = tempfile::tempdir().unwrap();
    app_in(folder.path());
    let manifest = folder.path().join(APP_MANIFEST);
    let mut json: serde_json::Value =
        serde_json::from_slice(&fs::read(&manifest).unwrap()).unwrap();
    json["assets"][0]["sizeBytes"] = serde_json::json!(MAX_PACKAGE_BYTES);
    fs::write(&manifest, serde_json::to_vec(&json).unwrap()).unwrap();
    assert_eq!(refusal(folder.path()), FolderRefusal::TooLarge);
}

#[cfg(unix)]
#[test]
fn spec_plugin_021_a_link_out_of_the_folder_is_not_followed() {
    let folder = tempfile::tempdir().unwrap();
    let outside = tempfile::tempdir().unwrap();
    app_in(folder.path());
    let page = page_in(folder.path());
    let moved = outside.path().join("page.html");
    fs::rename(&page, &moved).unwrap();
    std::os::unix::fs::symlink(&moved, &page).unwrap();
    assert_eq!(refusal(folder.path()), FolderRefusal::Unreadable);
}
