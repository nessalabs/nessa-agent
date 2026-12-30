use super::super::named_files::{files_named, FilesAsked};
use super::*;
use crate::workspace_paths::FilesystemPaths;
use nessa_agent_domain::agent_execution::tools::{FileLocation, FilePath};
use nessa_agent_ports::clock::RuntimeClock;
use serde_json::{json, Value};
use std::fs;
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc,
};
use tokio::time::timeout;

fn location(path: &Path) -> FileLocation {
    FileLocation::new(FilePath::new(path.to_str().unwrap()).unwrap(), None)
}

fn at_paths(kind: ToolKind, locations: Option<Vec<FileLocation>>) -> ReviewSubject {
    ReviewSubject {
        kind: Some(kind),
        located: locations.as_ref().is_some_and(|places| !places.is_empty()),
        saves_rules: false,
        named: files_named(&FilesAsked {
            arguments_json: "{}",
            locations: locations.as_deref(),
            ..FilesAsked::default()
        }),
    }
}

fn review_class(
    kind: Option<ToolKind>,
    locations: &Option<Vec<FileLocation>>,
    workspace: &Path,
) -> PermissionToolClass {
    let subject = ReviewSubject {
        kind,
        ..at_paths(ToolKind::Read, locations.clone())
    };
    super::read(&subject, workspace, &FilesystemPaths).class
}

fn link_outside(target: &Path, link: &Path) {
    #[cfg(unix)]
    std::os::unix::fs::symlink(target, link).unwrap();
    #[cfg(windows)]
    std::os::windows::fs::symlink_file(target, link).unwrap();
}

fn at(root: &Path, name: &str) -> std::path::PathBuf {
    let path = root.join(name);
    fs::write(&path, "contents").unwrap();
    path
}

#[cfg(unix)]
#[tokio::test]
async fn spec_lasting_002_links_are_followed() {
    let root = tempfile::tempdir().unwrap();
    let real = root.path().canonicalize().unwrap();
    fs::create_dir(real.join("project")).unwrap();
    fs::create_dir(real.join("notes")).unwrap();
    let link = |to: &str, from: &str| {
        std::os::unix::fs::symlink(real.join(to), real.join(from)).unwrap();
    };
    link("project", "here");
    link("notes", "project/linked");
    link("nowhere", "project/broken");
    fs::create_dir(real.join("project/sub")).unwrap();
    fs::create_dir(real.join("notes/inner")).unwrap();
    link("notes/inner", "project/deep");
    let read = |arguments: Value| {
        let real = real.clone();
        async move {
            let clock = RuntimeClock::new();
            let budget = Arc::new(Semaphore::new(1));
            let subject = ReviewSubject {
                named: files_named(&FilesAsked {
                    tool: "edit",
                    arguments_json: &arguments.to_string(),
                    ..FilesAsked::default()
                }),
                ..ReviewSubject::default()
            };
            let paths = Arc::new(FilesystemPaths);
            let here = real.join("here");
            super::bounded_review(&clock, &budget, subject, here, paths)
                .await
                .places
        }
    };
    let edit = |file: &str| json!({ "file_path": file });
    let changes = |changes: Value| json!({ "changes": changes });
    let moved = json!({ "a.md": { "type": "update", "move_path": "linked/b.md" } });
    let odd = json!({ "a.md": { "destination": "linked/b.md" } });
    let two = json!({ "file_path": "a.md", "path": "linked/b.md" });
    let wider = json!({ "file_path": "a.md", "grant_root": "/" });
    let repeated = json!({
        "toolCall": { "content": [{ "path": "b.md" }], "locations": [{ "path": "a.md" }] },
        "metadata": null,
    });
    let both = vec!["project/a.md", "notes/b.md"];
    for (arguments, files, all) in [
        (edit("a.md"), vec!["project/a.md"], true),
        (edit("linked/new.md"), vec!["notes/new.md"], true),
        (edit("broken"), vec![], false),
        (edit("broken/"), vec![], false),
        (edit("broken/."), vec![], false),
        (edit("gone/../b.md"), vec!["project/b.md"], false),
        (edit("sub/../b.md"), vec!["project/b.md"], true),
        (
            edit("deep/../new.md"),
            vec!["notes/new.md", "project/new.md"],
            false,
        ),
        (edit("~/a.md"), vec![], false),
        (edit(" a.md"), vec![], false),
        (edit(""), vec![], false),
        (
            changes(json!({ "a.md": {}, "linked/b.md": {} })),
            both.clone(),
            true,
        ),
        (changes(moved), both.clone(), true),
        (changes(odd), vec!["project/a.md"], false),
        (two, both, true),
        (wider, vec!["project/a.md"], false),
        (repeated, vec!["project/b.md", "project/a.md"], true),
        (json!({ "command": "ls" }), vec![], false),
    ] {
        let files = files.iter().map(|file| real.join(file)).collect();
        let places = CallPlaces::new(real.join("project"), files, all);
        assert_eq!(read(arguments.clone()).await, Some(places), "{arguments}");
    }
}

#[test]
fn only_an_in_workspace_read_or_search_is_read_only() {
    let root = tempfile::tempdir().unwrap();
    let workspace = root.path().join("workspace");
    fs::create_dir(&workspace).unwrap();
    let inside = at(&workspace, "notes.txt");
    let outside_dir = root.path().join("home");
    fs::create_dir(&outside_dir).unwrap();
    let ssh = at(&outside_dir, ".ssh");
    let locations = Some(vec![location(&inside)]);
    assert_eq!(
        review_class(Some(ToolKind::Read), &locations, &workspace),
        PermissionToolClass::ReadOnly
    );
    assert_eq!(
        review_class(Some(ToolKind::Search), &locations, &workspace),
        PermissionToolClass::ReadOnly
    );
    let relative = Some(vec![FileLocation::new(
        FilePath::new("notes.txt").unwrap(),
        None,
    )]);
    assert_eq!(
        review_class(Some(ToolKind::Read), &relative, &workspace),
        PermissionToolClass::ReadOnly
    );
    let climbed = workspace.join("sub");
    fs::create_dir(&climbed).unwrap();
    let stayed = Some(vec![FileLocation::new(
        FilePath::new("sub/../notes.txt").unwrap(),
        None,
    )]);
    assert_eq!(
        review_class(Some(ToolKind::Read), &stayed, &workspace),
        PermissionToolClass::ReadOnly
    );

    let ssh_locations = Some(vec![location(&ssh)]);
    assert_eq!(
        review_class(Some(ToolKind::Read), &ssh_locations, &workspace),
        PermissionToolClass::Other,
        "~/.ssh-style path"
    );
    let climbed_out = Some(vec![FileLocation::new(
        FilePath::new("../home/.ssh").unwrap(),
        None,
    )]);
    assert_eq!(
        review_class(Some(ToolKind::Read), &climbed_out, &workspace),
        PermissionToolClass::Other,
        ".."
    );
    link_outside(&ssh, &workspace.join("looks-inside"));
    let escaped = Some(vec![location(&workspace.join("looks-inside"))]);
    assert_eq!(
        review_class(Some(ToolKind::Read), &escaped, &workspace),
        PermissionToolClass::Other,
        "symlink escape"
    );
    assert_eq!(
        review_class(Some(ToolKind::Read), &None, &workspace),
        PermissionToolClass::Other,
        "no path"
    );
    assert_eq!(
        review_class(Some(ToolKind::Read), &Some(vec![]), &workspace),
        PermissionToolClass::Other
    );
    let mixed = Some(vec![location(&inside), location(&ssh)]);
    assert_eq!(
        review_class(Some(ToolKind::Search), &mixed, &workspace),
        PermissionToolClass::Other
    );
    let missing = Some(vec![FileLocation::new(
        FilePath::new(workspace.join("missing.txt").to_str().unwrap()).unwrap(),
        None,
    )]);
    assert_eq!(
        review_class(Some(ToolKind::Read), &missing, &workspace),
        PermissionToolClass::Other
    );
}

#[cfg(unix)]
struct Tree {
    _root: tempfile::TempDir,
    real: PathBuf,
}

#[cfg(unix)]
impl Tree {
    fn new() -> Self {
        let root = tempfile::tempdir().unwrap();
        let real = root.path().canonicalize().unwrap();
        fs::create_dir_all(real.join("kai/app/src")).unwrap();
        fs::create_dir_all(real.join("kai/Private/deep")).unwrap();
        for file in ["kai/app/a.md", "kai/app/src/a.md", "kai/Private/a.md"] {
            fs::write(real.join(file), "a").unwrap();
        }
        link_outside(&real.join("kai/Private"), &real.join("kai/app/linked"));
        link_outside(&real.join("kai/Private/deep"), &real.join("kai/app/inner"));
        Self { _root: root, real }
    }

    fn read(&self, tool: &str, kind: ToolKind, arguments: &Value) -> ReviewReading {
        let inside = self.real.join("kai/app/a.md");
        let reported = [location(&inside)];
        let named = files_named(&FilesAsked {
            tool,
            kind: Some(kind),
            arguments_json: &arguments.to_string(),
            locations: Some(&reported),
            ..FilesAsked::default()
        });
        let subject = ReviewSubject {
            kind: Some(kind),
            located: true,
            saves_rules: true,
            named,
        };
        super::read(&subject, &self.real.join("kai/app"), &FilesystemPaths)
    }

    fn private(&self) -> PathBuf {
        self.real.join("kai/Private")
    }
}

#[cfg(unix)]
fn meets(reading: &ReviewReading, folder: &Path) -> bool {
    let places = reading.places.as_ref().unwrap();
    places.any().iter().any(|place| place.starts_with(folder))
}

#[cfg(unix)]
fn guarded(reading: &ReviewReading) -> bool {
    let places = reading.places.as_ref().unwrap();
    places.every().is_none() && reading.class == PermissionToolClass::Other
}

#[cfg(unix)]
#[test]
fn spec_lasting_005_a_place_is_known_or_the_call_is_not_understood() {
    let tree = Tree::new();
    let private = tree.private();
    let whole = private.to_str().unwrap();
    let spellings = [
        whole.to_owned(),
        format!("{whole}/a.md"),
        format!("{whole}/new.md"),
        format!("{whole}/./deep/../a.md"),
        "../Private/a.md".to_owned(),
        "src/../../Private/a.md".to_owned(),
        "linked/a.md".to_owned(),
        "linked".to_owned(),
        "inner/../a.md".to_owned(),
        "~/Private/a.md".to_owned(),
        format!(" {whole}/a.md"),
        format!("{whole}/a.md "),
    ];
    let tools = [
        ("Read", ToolKind::Read),
        ("Edit", ToolKind::Edit),
        ("Write", ToolKind::Edit),
        ("MultiEdit", ToolKind::Edit),
        ("NotebookEdit", ToolKind::Edit),
        ("apply_patch", ToolKind::Edit),
        ("edit", ToolKind::Edit),
        ("delete", ToolKind::Delete),
        ("move", ToolKind::Move),
        ("Grep", ToolKind::Search),
        ("Glob", ToolKind::Search),
        ("LS", ToolKind::Search),
        ("LSP", ToolKind::Read),
        ("Unheard", ToolKind::Other),
        ("mcp__fs__read", ToolKind::Read),
    ];
    let mut checked = 0;
    for spelling in &spellings {
        let file = spelling.as_str();
        let positions = [
            json!({ "file_path": file }),
            json!({ "file_path": "a.md", "path": file }),
            json!({ "path": { "of": file } }),
            json!({ "path": [file] }),
            json!({ "file_path": "a.md", "to": file }),
            json!({ "file_path": "a.md", "edits": [{ "file_path": file }] }),
            json!({ "file_path": "a.md", "edits": [{ "to": file }] }),
            json!({ "file_path": "a.md", "content": { "to": file } }),
            json!({ "changes": { file: {} } }),
            json!({ "changes": { "a.md": { "move_path": file } } }),
            json!({ "changes": { "a.md": { "to": file } } }),
            json!({ "changes": [file] }),
            json!({ "toolCall": { "locations": [{ "path": file }] } }),
            json!({ "toolCall": { "content": [{ "uri": file }] } }),
            json!({ "file_path": "a.md", "metadata": { "params": { "grantRoot": file } } }),
        ];
        for (tool, kind) in tools {
            for arguments in &positions {
                let reading = tree.read(tool, kind, arguments);
                assert!(
                    meets(&reading, &private) || guarded(&reading),
                    "{tool} {arguments}"
                );
                let class = reading.class;
                assert_eq!(class, PermissionToolClass::Other, "{tool} {arguments}");
                checked += 1;
            }
        }
    }
    assert_eq!(checked, spellings.len() * tools.len() * 15);
}

#[cfg(unix)]
#[test]
fn spec_lasting_005_a_pattern_is_known_or_not_understood() {
    let tree = Tree::new();
    let private = tree.private();
    let whole = private.to_str().unwrap();
    let app = tree.real.join("kai/app");
    let source = app.join("src");
    for pattern in [
        format!("{whole}/*"),
        format!("{whole}/**/*.md"),
        format!("{whole}/a.md"),
        "../../Private/*".to_owned(),
        "../Private/*".to_owned(),
        "*/../../../Private/*".to_owned(),
        format!("{{{whole},src}}/*"),
        format!("{{src,{whole}}}/*"),
        "~/Private/*".to_owned(),
        "linke?/*.md".to_owned(),
        "*/a.md".to_owned(),
        "**/linked/*.md".to_owned(),
        "{linked,src}/*.md".to_owned(),
        "[l]inked/*.md".to_owned(),
        "@(linked)/*.md".to_owned(),
        "+(linked)/*.md".to_owned(),
        "!(src)/*.md".to_owned(),
        r"linke\d/*.md".to_owned(),
    ] {
        for path in [None, source.to_str(), Some(".")] {
            let mut arguments = json!({ "pattern": pattern });
            if let Some(path) = path {
                arguments["path"] = path.into();
            }
            let reading = tree.read("Glob", ToolKind::Search, &arguments);
            assert!(
                meets(&reading, &private) || guarded(&reading),
                "{arguments}"
            );
            assert_eq!(reading.class, PermissionToolClass::Other, "{arguments}");
        }
    }
    for arguments in [
        json!({ "pattern": "linked/*.md" }),
        json!({ "pattern": "app/linked/*.md", "path": tree.real.join("kai") }),
    ] {
        let reading = tree.read("Glob", ToolKind::Search, &arguments);
        assert!(meets(&reading, &private), "{arguments}");
    }
    let plain = tree.read(
        "Glob",
        ToolKind::Search,
        &json!({ "pattern": "**/*.{md,rs}" }),
    );
    assert_eq!(plain.class, PermissionToolClass::ReadOnly);
}

#[cfg(unix)]
#[test]
fn spec_lasting_002_what_is_not_understood_never_helps() {
    let tree = Tree::new();
    for (tool, kind, arguments) in [
        (
            "Read",
            ToolKind::Read,
            json!({ "file_path": "a.md", "offset": 1 }),
        ),
        (
            "Grep",
            ToolKind::Search,
            json!({ "pattern": "a", "path": "src", "-n": true }),
        ),
        ("Glob", ToolKind::Search, json!({ "pattern": "*.md" })),
        (
            "Write",
            ToolKind::Edit,
            json!({ "file_path": "a.md", "content": "a" }),
        ),
        (
            "MultiEdit",
            ToolKind::Edit,
            json!({ "file_path": "a.md", "edits": [{ "old_string": "a", "new_string": "b" }] }),
        ),
        (
            "apply_patch",
            ToolKind::Edit,
            json!({ "changes": { "a.md": { "type": "update", "unified_diff": "a" } } }),
        ),
        (
            "edit",
            ToolKind::Edit,
            json!({ "toolCall": { "kind": "edit", "locations": [{ "path": "a.md" }] } }),
        ),
    ] {
        let reading = tree.read(tool, kind, &arguments);
        assert!(reading.places.unwrap().every().is_some(), "{arguments}");
        let reads = matches!(kind, ToolKind::Read | ToolKind::Search);
        assert_eq!(
            reading.class == PermissionToolClass::ReadOnly,
            reads,
            "{arguments}"
        );
        for odd in changed(&arguments) {
            assert!(guarded(&tree.read(tool, kind, &odd)), "{tool} {odd}");
        }
    }
}

#[cfg(unix)]
fn changed(value: &Value) -> Vec<Value> {
    let mut all = Vec::new();
    match value {
        Value::Object(fields) => {
            let mut more = fields.clone();
            more.insert("unheard".into(), "x".into());
            all.push(Value::Object(more));
            for (key, inner) in fields {
                for odd in changed(inner) {
                    let mut fields = fields.clone();
                    fields.insert(key.clone(), odd);
                    all.push(Value::Object(fields));
                }
            }
        }
        Value::Array(parts) => {
            for (index, inner) in parts.iter().enumerate() {
                for odd in changed(inner) {
                    let mut parts = parts.clone();
                    parts[index] = odd;
                    all.push(Value::Array(parts));
                }
            }
        }
        _ => all.push(json!({ "unheard": "x" })),
    }
    all
}

#[tokio::test]
async fn classification_reads_paths_only_through_the_injected_resolver() {
    let root = tempfile::tempdir().unwrap();
    let workspace = root.path().join("absent-workspace");
    let elsewhere = root.path().join("elsewhere");
    let budget = Arc::new(Semaphore::new(1));
    let clock = RuntimeClock::new();
    let read = |name: &str| {
        let elsewhere = elsewhere.clone();
        super::bounded_review(
            &clock,
            &budget,
            at_paths(ToolKind::Read, Some(vec![location(&workspace.join(name))])),
            workspace.clone(),
            Arc::new(move |path: &Path| {
                Some(if path.ends_with("link") {
                    elsewhere.join("secret")
                } else {
                    path.to_path_buf()
                })
            }),
        )
    };
    assert!(!workspace.exists());
    assert_eq!(read("notes.txt").await.class, PermissionToolClass::ReadOnly);
    assert_eq!(read("link").await.class, PermissionToolClass::Other);
}

#[tokio::test]
async fn a_stuck_filesystem_is_the_deny_class_and_does_not_hold_classification() {
    let root = tempfile::tempdir().unwrap();
    let workspace = root.path().join("workspace");
    fs::create_dir(&workspace).unwrap();
    let inside = at(&workspace, "notes.txt");
    let locations = Some(vec![location(&inside)]);
    let budget = Arc::new(Semaphore::new(1));
    let stop = Arc::new(AtomicBool::new(false));
    let stop_for_read = Arc::clone(&stop);
    let started = std::time::Instant::now();
    let class = super::bounded_review(
        &RuntimeClock::new(),
        &budget,
        at_paths(ToolKind::Read, locations),
        workspace,
        Arc::new(move |_: &Path| {
            let began = std::time::Instant::now();
            while began.elapsed() < Duration::from_secs(5) {
                if stop_for_read.load(Ordering::Relaxed) {
                    return None;
                }
                std::thread::sleep(Duration::from_millis(20));
            }
            None
        }),
    )
    .await;
    assert_eq!(class.class, PermissionToolClass::Other);
    assert!(
        started.elapsed() < Duration::from_secs(2),
        "classification waited on the filesystem for {:?}",
        started.elapsed()
    );
    stop.store(true, Ordering::Relaxed);
}

#[tokio::test]
async fn a_classification_still_running_is_not_started_again() {
    let root = tempfile::tempdir().unwrap();
    let workspace = root.path().join("workspace");
    fs::create_dir(&workspace).unwrap();
    let inside = at(&workspace, "notes.txt");
    let budget = Arc::new(Semaphore::new(1));
    let stop = Arc::new(AtomicBool::new(false));
    let stop_for_read = Arc::clone(&stop);
    let first = {
        let budget = Arc::clone(&budget);
        let locations = Some(vec![location(&inside)]);
        let workspace = workspace.clone();
        tokio::spawn(async move {
            super::bounded_review(
                &RuntimeClock::new(),
                &budget,
                at_paths(ToolKind::Read, locations),
                workspace,
                Arc::new(move |_: &Path| {
                    while !stop_for_read.load(Ordering::Relaxed) {
                        std::thread::sleep(Duration::from_millis(20));
                    }
                    None
                }),
            )
            .await
        })
    };
    timeout(Duration::from_secs(1), async {
        loop {
            if budget.available_permits() == 0 {
                return;
            }
            tokio::task::yield_now().await;
        }
    })
    .await
    .expect("the first classification never took its permit");
    let started = std::time::Instant::now();
    let second = super::bounded_review(
        &RuntimeClock::new(),
        &budget,
        at_paths(ToolKind::Read, Some(vec![location(&inside)])),
        workspace,
        Arc::new(|_: &Path| Some(std::path::PathBuf::from("/"))),
    )
    .await;
    assert_eq!(second.class, PermissionToolClass::Other);
    assert!(
        started.elapsed() < Duration::from_millis(100),
        "a second classification waited {:?}",
        started.elapsed()
    );
    stop.store(true, Ordering::Relaxed);
    assert_eq!(
        timeout(Duration::from_secs(2), first)
            .await
            .expect("the first classification did not finish")
            .expect("the first classification panicked")
            .class,
        PermissionToolClass::Other
    );
}

#[tokio::test]
async fn stuck_reads_across_workers_share_one_bound() {
    let root = tempfile::tempdir().unwrap();
    let workspace = root.path().join("workspace");
    fs::create_dir(&workspace).unwrap();
    let inside = at(&workspace, "notes.txt");
    let threads: &'static Semaphore = Box::leak(Box::new(Semaphore::new(1)));
    let stop = Arc::new(AtomicBool::new(false));
    let stop_for_read = Arc::clone(&stop);
    struct Release(Arc<AtomicBool>);
    impl Drop for Release {
        fn drop(&mut self) {
            self.0.store(true, Ordering::Relaxed);
        }
    }
    let _release = Release(Arc::clone(&stop));
    let stuck = {
        let locations = Some(vec![location(&inside)]);
        let workspace = workspace.clone();
        tokio::spawn(async move {
            super::review_on(
                threads,
                &RuntimeClock::new(),
                &Arc::new(Semaphore::new(1)),
                at_paths(ToolKind::Read, locations),
                workspace,
                Arc::new(move |_: &Path| {
                    while !stop_for_read.load(Ordering::Relaxed) {
                        std::thread::sleep(Duration::from_millis(20));
                    }
                    None
                }),
            )
            .await
        })
    };
    timeout(Duration::from_secs(1), async {
        while threads.available_permits() != 0 {
            tokio::task::yield_now().await;
        }
    })
    .await
    .expect("the stuck read never took its thread");
    let read = Arc::new(AtomicBool::new(false));
    let read_for_resolver = Arc::clone(&read);
    let other = super::review_on(
        threads,
        &RuntimeClock::new(),
        &Arc::new(Semaphore::new(1)),
        at_paths(ToolKind::Read, Some(vec![location(&inside)])),
        workspace,
        Arc::new(move |_: &Path| {
            read_for_resolver.store(true, Ordering::Relaxed);
            Some(std::path::PathBuf::from("/"))
        }),
    )
    .await;
    assert_eq!(other.class, PermissionToolClass::Other);
    assert!(
        !read.load(Ordering::Relaxed),
        "a second read thread started"
    );
    assert_eq!(stuck.await.unwrap().class, PermissionToolClass::Other);
}

#[cfg(unix)]
#[test]
fn a_stuck_read_does_not_hold_runtime_shutdown() {
    use nessa_agent_ports::clock::manual::ManualClock;
    let root = tempfile::tempdir().unwrap();
    let workspace = root.path().join("workspace");
    fs::create_dir(&workspace).unwrap();
    let inside = at(&workspace, "notes.txt");
    let stop = Arc::new(AtomicBool::new(false));
    let stop_for_read = Arc::clone(&stop);
    let (dropped_sender, dropped) = std::sync::mpsc::channel();
    let shutdown = std::thread::spawn(move || {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        let class = runtime.block_on(async {
            let clock = ManualClock::default();
            let budget = Arc::new(Semaphore::new(1));
            let classification = super::bounded_review(
                &clock,
                &budget,
                at_paths(ToolKind::Read, Some(vec![location(&inside)])),
                workspace,
                Arc::new(move |_: &Path| {
                    while !stop_for_read.load(Ordering::Relaxed) {
                        std::thread::sleep(Duration::from_millis(20));
                    }
                    None
                }),
            );
            tokio::join!(classification, clock.run_out(|_| true)).0
        });
        drop(runtime);
        let _ = dropped_sender.send(class);
    });
    let class = dropped.recv_timeout(Duration::from_secs(5));
    stop.store(true, Ordering::Relaxed);
    shutdown.join().unwrap();
    assert_eq!(
        class.expect("dropping the runtime waited for the stuck read"),
        ReviewReading::UNREAD
    );
}

#[cfg(unix)]
#[tokio::test]
async fn a_stuck_filesystem_gives_up_on_the_injected_clock() {
    use nessa_agent_ports::clock::manual::ManualClock;
    let root = tempfile::tempdir().unwrap();
    let workspace = root.path().join("workspace");
    fs::create_dir(&workspace).unwrap();
    let inside = at(&workspace, "notes.txt");
    let budget = Arc::new(Semaphore::new(1));
    let stop = Arc::new(AtomicBool::new(false));
    let stop_for_read = Arc::clone(&stop);
    struct Release(Arc<AtomicBool>);
    impl Drop for Release {
        fn drop(&mut self) {
            self.0.store(true, Ordering::Relaxed);
        }
    }
    let _release = Release(stop);
    let clock = ManualClock::default();
    let mut classifying = Box::pin(super::bounded_review(
        &clock,
        &budget,
        at_paths(ToolKind::Read, Some(vec![location(&inside)])),
        workspace,
        Arc::new(move |_: &Path| {
            while !stop_for_read.load(Ordering::Relaxed) {
                std::thread::sleep(Duration::from_millis(20));
            }
            None
        }),
    ));
    assert!(
        timeout(PATH_RESOLUTION_BOUND * 4, &mut classifying)
            .await
            .is_err(),
        "classification gave up before the injected clock moved"
    );
    let wait = clock.run_out(|_| true).await;
    assert_eq!(wait.limit(), PATH_RESOLUTION_BOUND);
    assert_eq!(
        timeout(Duration::from_secs(1), classifying)
            .await
            .expect("classification outlived the injected bound"),
        ReviewReading::UNREAD
    );
}
