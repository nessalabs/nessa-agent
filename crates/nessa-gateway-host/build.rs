//! Publish the release version the app's updater carries as this build's version.
use std::fs;
fn main() {
    let release = "../../src-tauri/tauri.conf.json";
    println!("cargo:rerun-if-changed={release}");
    let release: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(release).expect("tauri.conf.json readable"))
            .expect("tauri.conf.json JSON");
    let version = release["version"]
        .as_str()
        .filter(|version| !version.is_empty() && version.len() <= 64)
        .expect("tauri.conf.json names the release version");
    println!("cargo:rustc-env=NESSA_BUILD_VERSION={version}");
}
