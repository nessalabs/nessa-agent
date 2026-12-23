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
    super::super::super::Kiro::isolate_command(&mut command, &home, None, Some(&folder)).unwrap();
    let link = private_sign_in_folder(&home).unwrap();
    assert_eq!(std::fs::read_link(&link).unwrap(), folder);
    let launched: BTreeMap<OsString, OsString> = command
        .as_std()
        .get_envs()
        .filter_map(|(key, value)| Some((key.to_owned(), value?.to_owned())))
        .collect();
    assert_eq!(data_folder(&launched), Some(link.clone()));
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
    super::super::super::Kiro::isolate_command(&mut command, &home, None, None).unwrap();
    assert!(std::fs::symlink_metadata(private_sign_in_folder(&home).unwrap()).is_err());
}

#[cfg(unix)]
#[test]
fn spec_kirosi_003_link_refused() {
    let root = tempfile::tempdir().unwrap();
    let home = root.path().join("private");
    let folder = root.path().join("login");
    std::fs::create_dir_all(&folder).unwrap();
    let taken = private_sign_in_folder(&home).unwrap();
    std::fs::create_dir_all(&taken).unwrap();
    let mut command = Command::new("kiro-cli");
    let refused =
        super::super::super::Kiro::isolate_command(&mut command, &home, None, Some(&folder))
            .unwrap_err();
    let AgentError::Configuration(cause) = refused else {
        panic!("a refused link is a configuration failure, got {refused:?}");
    };
    assert!(
        cause.starts_with("Kiro's login folder could not be linked into its private home: "),
        "{cause}"
    );
    assert!(std::fs::read_link(&taken).is_err(), "no link was made");
}

#[test]
fn data_folder_is_kiros_folder_under_the_home() {
    let root = tempfile::tempdir().unwrap();
    let home = root.path().join("home").join("person");
    let data = root.path().join("data").join("person");
    let environment = BTreeMap::from([
        (OsString::from("HOME"), home.as_os_str().to_owned()),
        (OsString::from("XDG_DATA_HOME"), data.as_os_str().to_owned()),
    ]);
    let folder = data_folder(&environment).unwrap();
    if cfg!(target_os = "macos") {
        assert_eq!(
            folder,
            home.join("Library")
                .join("Application Support")
                .join("kiro-cli")
        );
    } else {
        assert_eq!(folder, data.join("kiro-cli"));
    }
}

#[test]
fn data_folder_needs_an_absolute_home() {
    assert_eq!(data_folder(&BTreeMap::new()), None);
    let relative = BTreeMap::from([(OsString::from("HOME"), OsString::from("person"))]);
    assert_eq!(data_folder(&relative), None);
}

#[test]
fn spec_kirosi_001_login_environment() {
    let root = tempfile::tempdir().unwrap();
    let home = root.path().join("home").join("person");
    let data = root.path().join("data");
    let environment = BTreeMap::from([
        (OsString::from("HOME"), home.as_os_str().to_owned()),
        (OsString::from("XDG_DATA_HOME"), data.as_os_str().to_owned()),
        (
            OsString::from("KIRO_DATA_DIR"),
            root.path().join("elsewhere").into_os_string(),
        ),
        (
            OsString::from("KIRO_HOME"),
            root.path().join("state").into_os_string(),
        ),
        (
            OsString::from("PATH"),
            root.path().join("bin").into_os_string(),
        ),
    ]);
    let asked = login_environment(&environment);
    assert_eq!(
        asked.keys().cloned().collect::<Vec<_>>(),
        ["HOME", "KIRO_NO_AUTO_UPDATE", "PATH", "XDG_DATA_HOME"].map(OsString::from)
    );
    assert_eq!(data_folder(&asked), data_folder(&environment));
}
