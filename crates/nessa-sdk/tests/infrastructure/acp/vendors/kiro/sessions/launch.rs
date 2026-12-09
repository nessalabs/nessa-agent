use super::*;

#[cfg(unix)]
#[test]
fn spec_kirosi_003_linked() {
    let root = tempfile::tempdir().unwrap();
    let home = root.path().join("private");
    let folder = root.path().join("login");
    std::fs::create_dir_all(&home).unwrap();
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join("data.sqlite3"), b"session").unwrap();
    let mut command = Command::new("kiro-cli");
    super::super::super::Kiro::isolate_command(&mut command, &home, None, Some(&folder));
    let link = private_sign_in_folder(&home);
    assert_eq!(std::fs::read_link(&link).unwrap(), folder);
    assert_eq!(
        std::fs::read(link.join("data.sqlite3")).unwrap(),
        b"session"
    );
    let data = command
        .as_std()
        .get_envs()
        .find_map(|(key, value)| (key == "XDG_DATA_HOME").then_some(value))
        .flatten()
        .map(PathBuf::from)
        .unwrap();
    if !cfg!(target_os = "macos") {
        assert_eq!(link.parent().unwrap(), data);
    }
}

#[test]
fn spec_kirosi_003_none() {
    let root = tempfile::tempdir().unwrap();
    let home = root.path().join("private");
    std::fs::create_dir_all(&home).unwrap();
    let mut command = Command::new("kiro-cli");
    super::super::super::Kiro::isolate_command(&mut command, &home, None, None);
    assert!(std::fs::symlink_metadata(private_sign_in_folder(&home)).is_err());
}
