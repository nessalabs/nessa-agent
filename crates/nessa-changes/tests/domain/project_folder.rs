use super::*;

fn folder(path: &str) -> FolderPath {
    FolderPath::parse(path).unwrap()
}

fn words(text: &str) -> SearchWords {
    SearchWords::parse(text).unwrap()
}

#[test]
fn spec_sessarea_100_a_path_never_leaves_the_folder_or_reaches_its_history() {
    for path in [
        "..",
        "../a",
        "a/../../b",
        "/etc",
        "a//b",
        "a/",
        ".",
        ".git",
        "a/.git/config",
        ".GIT/HEAD",
        "a\0b",
        "a\\b",
    ] {
        assert_eq!(FolderPath::parse(path), None, "{path}");
    }
    assert!(folder("").is_whole_folder());
    assert_eq!(folder("src/a").child("b.rs").as_deref(), Some("src/a/b.rs"));
    assert_eq!(
        folder("").child(".gitignore").as_deref(),
        Some(".gitignore")
    );
    assert_eq!(folder("src").child(".git"), None);
}

#[test]
fn spec_sessarea_101_folders_come_first_then_names_whatever_their_case() {
    let mut places = [
        EntryPlace::new(EntryKind::File, "a.rs"),
        EntryPlace::new(EntryKind::Folder, "zoo"),
        EntryPlace::new(EntryKind::File, "B.rs"),
        EntryPlace::new(EntryKind::Folder, "Api"),
    ];
    places.sort();
    let names = places.map(|place| place.name);
    assert_eq!(names, ["Api", "zoo", "a.rs", "B.rs"]);
}

#[test]
fn spec_sessarea_101_a_cursor_names_an_entry_of_the_folder_it_was_told_for() {
    let place = |kind, name| Some(EntryPlace::new(kind, name));
    let next = cursor_after(EntryKind::Folder, "src/api");
    assert_eq!(next, "src/api/");
    let read = EntryPlace::from_cursor(&folder("src"), &next);
    assert_eq!(read, place(EntryKind::Folder, "api"));
    let read = EntryPlace::from_cursor(&folder(""), &cursor_after(EntryKind::File, "a.rs"));
    assert_eq!(read, place(EntryKind::File, "a.rs"));
    for cursor in ["", "/", "other/a.rs", "src", "src/api/a.rs", "../a"] {
        assert_eq!(
            EntryPlace::from_cursor(&folder("src"), cursor),
            None,
            "{cursor}"
        );
    }
}

#[test]
fn spec_sessarea_102_the_best_names_come_first() {
    let found = |path| words("Reader").name_match(path);
    assert_eq!(found("src/reader.rs"), Some(NameMatch::WholeName));
    assert_eq!(found("src/reader_tests.rs"), Some(NameMatch::NameStart));
    assert_eq!(found("src/FileReader.rs"), Some(NameMatch::InName));
    assert_eq!(found("reader/mod.rs"), Some(NameMatch::InPath));
    assert_eq!(found("src/writer.rs"), None);
    assert_eq!(
        words("git reader").name_match("git/reader.rs"),
        Some(NameMatch::InPath)
    );
    assert_eq!(words("git reader").name_match("git/writer.rs"), None);
}

#[test]
fn spec_sessarea_102_a_search_needs_a_word() {
    for text in ["", "  \n", "a\0b", &"a ".repeat(MAX_SEARCH_WORDS + 1)] {
        assert_eq!(SearchWords::parse(text), None);
    }
}

#[test]
fn spec_sessarea_102_a_long_line_is_told_around_the_word() {
    assert_eq!(words("let").shown("    let a = 1;  "), "let a = 1;");
    let long = format!("{}NEEDLE{}", "é".repeat(900), "b".repeat(900));
    let shown = words("needle").shown(&long);
    assert_eq!(shown.chars().count(), MAX_SHOWN_LINE_CHARS);
    assert!(shown.contains("NEEDLE"));
}

#[test]
fn spec_sessarea_104_a_github_remote_is_read_from_each_kind_of_address() {
    for address in [
        "https://github.com/acme/app.git",
        "https://github.com/acme/app/",
        "https://token@github.com/acme/app",
        "git@github.com:acme/app.git",
        "ssh://git@github.com/acme/app.git",
        "ssh://git@ssh.github.com:443/acme/app.git",
        "git://GitHub.com/acme/app",
    ] {
        assert_eq!(
            github_repository(address).as_deref(),
            Some("acme/app"),
            "{address}"
        );
    }
    for address in [
        "https://gitlab.com/acme/app.git",
        "https://github.com.evil.example/acme/app",
        "https://github.com/acme",
        "https://github.com/acme/app/more",
        "file://github.com/acme/app",
        "/srv/github.com/acme/app",
        "",
    ] {
        assert_eq!(github_repository(address), None, "{address}");
    }
}
