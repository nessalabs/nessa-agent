use std::{
    fs,
    os::unix::fs::PermissionsExt,
    path::{Path, PathBuf},
    process::Command,
};

pub(crate) fn install(path: &Path, text: &str) {
    let mut source = path.as_os_str().to_owned();
    source.push(".text");
    let source = PathBuf::from(source);
    fs::write(&source, text).unwrap();
    let copy = ["/bin/cp", "/usr/bin/cp"]
        .into_iter()
        .map(PathBuf::from)
        .find(|command| command.is_file())
        .expect("a Unix host has cp");
    let copied = Command::new(copy)
        .arg(&source)
        .arg(path)
        .status()
        .expect("cp runs");
    assert!(
        copied.success(),
        "the test executable could not be put in place"
    );
    fs::set_permissions(path, fs::Permissions::from_mode(0o700)).unwrap();
}
