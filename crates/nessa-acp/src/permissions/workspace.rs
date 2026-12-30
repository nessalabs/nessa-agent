//! Whether a read or a search stays inside the session workspace.
//!
//! Auto-allow is only for that case. A path that cannot be resolved, that
//! climbs out with `..`, or that follows a symlink outside the workspace is
//! the deny class. The bytes a read returns are sent to the model provider;
//! staying inside the workspace is not a claim that they stay on the machine.
use crate::workspace_paths::WorkspacePaths;
use nessa_agent_domain::agent_execution::{
    permissions::{PermissionToolClass, RealPlaces},
    tools::{FileLocation, ToolKind},
};
use nessa_agent_ports::clock::{within, Clock};
use serde_json::{Map, Value};
use std::{
    path::{Path, PathBuf},
    sync::Arc,
    time::Duration,
};
use tokio::sync::Semaphore;

/// How long path classification may wait on the filesystem. A canonicalize
/// that has not returned by then is the deny class, so a stuck mount cannot
/// hold the worker that also polls close and deadlines
/// (`a_stuck_filesystem_is_the_deny_class_and_does_not_hold_classification`).
pub(crate) const PATH_RESOLUTION_BOUND: Duration = Duration::from_millis(250);

/// The deadline class for a review of `kind` touching `locations` in `workspace`.
///
/// Read and search are read-only only when every target path canonicalizes to
/// a path inside `workspace`. No path, a missing file, a symlink that leaves,
/// or any other kind is [`PermissionToolClass::Other`]. The worker classifies
/// through [`bounded_review`]; this wrapper is what the tests call.
#[cfg(test)]
pub(crate) fn review_class(
    kind: Option<ToolKind>,
    locations: &Option<Vec<FileLocation>>,
    workspace: &Path,
) -> PermissionToolClass {
    use crate::workspace_paths::{FilesystemPaths, WorkspacePaths};
    review_class_with(kind, locations, workspace, &mut |path| {
        FilesystemPaths.resolve(path)
    })
}

/// Classify `kind` and `locations` by resolving paths through `canonicalize`.
///
/// `canonicalize` is the filesystem read. The worker passes one that runs off
/// its task and gives up at [`PATH_RESOLUTION_BOUND`]. A path that does not
/// resolve is outside the read-only class.
pub(crate) fn review_class_with(
    kind: Option<ToolKind>,
    locations: &Option<Vec<FileLocation>>,
    workspace: &Path,
    canonicalize: &mut dyn FnMut(&Path) -> Option<PathBuf>,
) -> PermissionToolClass {
    if !matches!(kind, Some(ToolKind::Read | ToolKind::Search)) {
        return PermissionToolClass::Other;
    }
    let Some(locations) = locations.as_ref().filter(|paths| !paths.is_empty()) else {
        return PermissionToolClass::Other;
    };
    let Some(workspace) = canonicalize(workspace) else {
        return PermissionToolClass::Other;
    };
    if locations
        .iter()
        .all(|location| path_inside(location.path().as_str(), &workspace, canonicalize))
    {
        PermissionToolClass::ReadOnly
    } else {
        PermissionToolClass::Other
    }
}

/// What the disk says about a review: its deadline class, and where the files
/// it names really are.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct ReviewReading {
    pub(crate) class: PermissionToolClass,
    /// Absent when a place could not be read in time, or at all.
    pub(crate) places: Option<RealPlaces>,
}

impl ReviewReading {
    const UNREAD: Self = Self {
        class: PermissionToolClass::Other,
        places: None,
    };
}

/// What of a review is read from the disk.
#[derive(Clone, Debug, Default)]
pub(crate) struct ReviewSubject {
    pub(crate) kind: Option<ToolKind>,
    pub(crate) locations: Option<Vec<FileLocation>>,
    pub(crate) named: NamedFiles,
}

/// The files a call names, as it wrote them.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct NamedFiles {
    pub(crate) files: Vec<String>,
    /// Whether every part of the call was understood, so that no other file
    /// can be hiding in it.
    pub(crate) all: bool,
}

const FILE_KEYS: [&str; 4] = ["file_path", "filePath", "path", "notebook_path"];
/// Arguments of the file tools of Claude and Codex that name no file.
const KEYS_THAT_NAME_NO_FILE: [&str; 14] = [
    "offset",
    "limit",
    "pages",
    "old_string",
    "new_string",
    "replace_all",
    "edits",
    "content",
    "cell_id",
    "cell_type",
    "edit_mode",
    "new_source",
    "type",
    "unified_diff",
];

/// Every file a call names: in its arguments, in a patch, in the call a sparse
/// Codex approval repeats, and in the locations the agent reported.
pub(crate) fn files_named(arguments_json: &str, locations: Option<&[FileLocation]>) -> NamedFiles {
    let parsed = serde_json::from_str::<Map<String, Value>>(arguments_json);
    let mut named = NamedFiles {
        files: Vec::new(),
        all: parsed.is_ok(),
    };
    for (key, value) in &parsed.unwrap_or_default() {
        match (key.as_str(), value) {
            ("changes", Value::Object(changes)) => {
                for (file, change) in changes {
                    named.file(file);
                    named.change(change);
                }
            }
            ("toolCall", Value::Object(call)) => named.repeated(call),
            ("metadata", _) => {}
            (key, value) => named.argument(key, value),
        }
    }
    for location in locations.unwrap_or_default() {
        named.file(location.path().as_str());
    }
    named
}

impl NamedFiles {
    fn file(&mut self, file: &str) {
        if !self.files.iter().any(|known| known == file) {
            self.files.push(file.to_owned());
        }
    }

    fn argument(&mut self, key: &str, value: &Value) {
        if FILE_KEYS.contains(&key) {
            self.path(value);
        } else {
            self.all &= KEYS_THAT_NAME_NO_FILE.contains(&key);
        }
    }

    fn path(&mut self, value: &Value) {
        match value.as_str() {
            Some(file) => self.file(file),
            None => self.all = false,
        }
    }

    fn change(&mut self, change: &Value) {
        let Value::Object(change) = change else {
            self.all = false;
            return;
        };
        for (key, value) in change {
            match (key.as_str(), value) {
                ("move_path", Value::Null) => {}
                ("move_path", value) => self.path(value),
                (key, value) => self.argument(key, value),
            }
        }
    }

    fn repeated(&mut self, call: &Map<String, Value>) {
        let each = |key: &str| {
            call.get(key)
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
        };
        for part in each("locations").chain(each("content")) {
            if let Some(file) = part.get("path").and_then(Value::as_str) {
                self.file(file);
            }
        }
    }
}

/// A path another program may read differently than Nessa does.
fn unsure(file: &str) -> bool {
    file.is_empty() || file.trim() != file || file.starts_with('~')
}

fn real_places(
    named: &NamedFiles,
    workspace: &Path,
    paths: &dyn WorkspacePaths,
) -> Option<RealPlaces> {
    let place = |file: &String| {
        (!unsure(file))
            .then(|| paths.place(&workspace.join(file)))
            .flatten()
    };
    let files: Vec<PathBuf> = named.files.iter().filter_map(place).collect();
    Some(RealPlaces {
        project: paths.resolve(workspace)?,
        all: named.all && files.len() == named.files.len(),
        files,
    })
}

/// Classify off the worker task through the injected `paths`. A filesystem
/// read that outlasts [`PATH_RESOLUTION_BOUND`] on `clock`, the clock the
/// worker's other waits are measured on, is the deny class
/// (`a_stuck_filesystem_gives_up_on_the_injected_clock`).
///
/// `in_flight` is this worker's one classification. The permit stays with the
/// read until the read returns, including after the wait has given up, so a
/// later review does not start another
/// (`a_classification_still_running_is_not_started_again`).
pub(crate) async fn bounded_review(
    clock: &dyn Clock,
    in_flight: &Arc<Semaphore>,
    subject: ReviewSubject,
    workspace: PathBuf,
    paths: Arc<dyn WorkspacePaths>,
) -> ReviewReading {
    review_on(
        &RESOLVER_THREADS,
        clock,
        in_flight,
        subject,
        workspace,
        paths,
    )
    .await
}

/// The most path reads that run at once in this process. A read stuck on a
/// hung mount keeps its thread, and each worker holds at most one, so this is
/// what bounds the threads stuck reads keep across every worker
/// (`stuck_reads_across_workers_share_one_bound`).
const MAX_RESOLVER_THREADS: usize = 16;
static RESOLVER_THREADS: Semaphore = Semaphore::const_new(MAX_RESOLVER_THREADS);

/// [`bounded_review`] with `threads` as the process's read bound.
async fn review_on(
    threads: &'static Semaphore,
    clock: &dyn Clock,
    in_flight: &Arc<Semaphore>,
    subject: ReviewSubject,
    workspace: PathBuf,
    paths: Arc<dyn WorkspacePaths>,
) -> ReviewReading {
    let Ok(permit) = Arc::clone(in_flight).try_acquire_owned() else {
        return ReviewReading::UNREAD;
    };
    let Ok(thread) = threads.try_acquire() else {
        return ReviewReading::UNREAD;
    };
    let work = move || {
        let _permits = (permit, thread);
        let class = review_class_with(subject.kind, &subject.locations, &workspace, &mut |path| {
            paths.resolve(path)
        });
        ReviewReading {
            class,
            places: real_places(&subject.named, &workspace, &*paths),
        }
    };
    let (sender, receiver) = tokio::sync::oneshot::channel();
    let spawned = std::thread::Builder::new()
        .name("nessa-review-class".into())
        .spawn(move || {
            let _ = sender.send(work());
        });
    if spawned.is_err() {
        return ReviewReading::UNREAD;
    }
    let deadline = clock.now() + PATH_RESOLUTION_BOUND;
    match within(clock, deadline, receiver).await {
        Some(Ok(reading)) => reading,
        _ => ReviewReading::UNREAD,
    }
}

fn path_inside(
    raw: &str,
    workspace: &Path,
    canonicalize: &mut dyn FnMut(&Path) -> Option<PathBuf>,
) -> bool {
    let path = Path::new(raw);
    let joined = if path.is_absolute() {
        PathBuf::from(path)
    } else {
        workspace.join(path)
    };
    let Some(canonical) = canonicalize(&joined) else {
        return false;
    };
    canonical.starts_with(workspace)
}

#[cfg(test)]
mod tests {
    use super::*;
    use nessa_agent_domain::agent_execution::tools::FilePath;
    use nessa_agent_ports::clock::RuntimeClock;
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
            locations,
            named: NamedFiles::default(),
        }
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
        let read = |arguments: serde_json::Value| {
            let real = real.clone();
            async move {
                let clock = RuntimeClock::new();
                let budget = Arc::new(Semaphore::new(1));
                let subject = ReviewSubject {
                    named: files_named(&arguments.to_string(), None),
                    ..ReviewSubject::default()
                };
                let paths = Arc::new(crate::workspace_paths::FilesystemPaths);
                let here = real.join("here");
                super::bounded_review(&clock, &budget, subject, here, paths)
                    .await
                    .places
            }
        };
        let edit = |file: &str| serde_json::json!({ "file_path": file });
        let changes = |changes: serde_json::Value| serde_json::json!({ "changes": changes });
        let moved = serde_json::json!({ "a.md": { "type": "update", "move_path": "linked/b.md" } });
        let odd = serde_json::json!({ "a.md": { "destination": "linked/b.md" } });
        let two = serde_json::json!({ "file_path": "a.md", "path": "linked/b.md" });
        let wider = serde_json::json!({ "file_path": "a.md", "grant_root": "/" });
        let repeated = serde_json::json!({
            "toolCall": { "locations": [{ "path": "a.md" }], "content": [{ "path": "b.md" }] },
            "metadata": null,
        });
        let both = vec!["project/a.md", "notes/b.md"];
        for (arguments, files, all) in [
            (edit("a.md"), vec!["project/a.md"], true),
            (edit("linked/new.md"), vec!["notes/new.md"], true),
            (edit("broken"), vec![], false),
            (edit("~/a.md"), vec![], false),
            (edit(" a.md"), vec![], false),
            (edit(""), vec![], false),
            (
                changes(serde_json::json!({ "a.md": {}, "linked/b.md": {} })),
                both.clone(),
                true,
            ),
            (changes(moved), both.clone(), true),
            (changes(odd), vec!["project/a.md"], false),
            (two, both, true),
            (wider, vec!["project/a.md"], false),
            (repeated, vec!["project/a.md", "project/b.md"], true),
            (serde_json::json!({ "command": "ls" }), vec![], false),
        ] {
            let places = RealPlaces {
                project: real.join("project"),
                files: files.iter().map(|file| real.join(file)).collect(),
                all,
            };
            assert_eq!(read(arguments.clone()).await, Some(places), "{arguments}");
        }
    }

    #[test]
    fn spec_lasting_002_reported_places_count_too() {
        let reported = [
            location(Path::new("/x/b.md")),
            location(Path::new("/x/a.md")),
        ];
        let named = files_named(r#"{"file_path":"/x/a.md"}"#, Some(&reported));
        assert_eq!(named.files, ["/x/a.md", "/x/b.md"]);
        assert!(named.all);
        assert!(!files_named("not json", Some(&reported)).all);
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
}
