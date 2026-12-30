use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use nessa_contract_machines::methods::{
    MachineFoldersCreate, MachineFoldersList, MachineFoldersListPlaces, MachineFoldersSearch,
};
use nessa_gateway_frame::testing::{ask, owner, person, Happened};
use nessa_gateway_frame::Caller;
use nessa_gateway_machines::machine_folders::application::{MachineFiles, Visit, FIND_AMONG};
use nessa_gateway_machines::machine_folders::domain::{Entry, FolderRefusal};
use nessa_gateway_machines::machine_folders::infrastructure::LocalMachineFiles;
use nessa_gateway_machines::MachineFoldersArea;
use serde_json::{json, Value};

const ROOT: &str = if cfg!(windows) { "C:" } else { "" };

fn at(path: &str) -> String {
    format!("{ROOT}{path}")
}

fn me() -> Caller {
    owner(person("p1", "o1"))
}

fn real() -> MachineFoldersArea {
    MachineFoldersArea::new(Arc::new(LocalMachineFiles))
}

fn names(answer: &Value) -> Vec<&str> {
    let items = answer["items"].as_array().unwrap();
    items
        .iter()
        .map(|item| item["name"].as_str().unwrap())
        .collect()
}

struct Pretend {
    home: Option<PathBuf>,
    folders: BTreeMap<PathBuf, Result<Vec<Entry>, FolderRefusal>>,
    made: Result<(), FolderRefusal>,
    now: Mutex<Instant>,
    each_look: Duration,
    looks: Arc<AtomicUsize>,
}

impl Pretend {
    fn new<const N: usize>(folders: [(&str, Result<Vec<Entry>, FolderRefusal>); N]) -> Self {
        Self {
            home: Some(at("/home/ada").into()),
            folders: folders
                .into_iter()
                .map(|(path, entries)| (at(path).into(), entries))
                .collect(),
            made: Ok(()),
            now: Mutex::new(nessa_timer::clock::os::now()),
            each_look: Duration::ZERO,
            looks: Arc::default(),
        }
    }

    fn area(self) -> MachineFoldersArea {
        MachineFoldersArea::new(Arc::new(self))
    }
}

impl MachineFiles for Pretend {
    fn home(&self) -> Option<PathBuf> {
        self.home.clone()
    }

    fn is_folder(&self, path: &Path) -> bool {
        self.folders.contains_key(path)
    }

    fn each(&self, folder: &Path, visit: Visit<'_>) -> Result<(), FolderRefusal> {
        let listed = self.folders.get(folder);
        for entry in listed.cloned().unwrap_or(Err(FolderRefusal::Missing))? {
            self.looks.fetch_add(1, Ordering::Relaxed);
            if visit(entry).is_break() {
                break;
            }
        }
        Ok(())
    }

    fn make(&self, _: &Path) -> Result<(), FolderRefusal> {
        self.made
    }

    fn now(&self) -> Instant {
        let mut now = self.now.lock().unwrap();
        *now += self.each_look;
        *now
    }
}

fn entry(name: &str, folder: bool) -> Entry {
    Entry {
        name: name.into(),
        folder,
        link: false,
        repository: false,
        changed_at_ms: Some(5),
    }
}

fn link(name: &str) -> Entry {
    Entry {
        link: true,
        ..entry(name, true)
    }
}

#[tokio::test]
async fn spec_machfolder_001_usual_places_are_the_home_folder_and_those_that_are_there() {
    let area = Pretend::new([
        ("/home/ada/Documents", Ok(vec![])),
        ("/home/ada/Downloads", Ok(vec![])),
    ])
    .area();
    let home: PathBuf = Path::new(&at("/home/ada")).components().collect();
    let below = |name: &str| home.join(name);
    let places = ask::<MachineFoldersListPlaces>(&area, &me(), json!({})).await;
    assert_eq!(
        places.unwrap(),
        json!({"items": [
            {"kind": "home", "name": "ada", "path": home},
            {"kind": "documents", "name": "Documents", "path": below("Documents")},
            {"kind": "downloads", "name": "Downloads", "path": below("Downloads")},
        ]})
    );
    let mut nowhere = Pretend::new([]);
    nowhere.home = None;
    let refused = ask::<MachineFoldersListPlaces>(&nowhere.area(), &me(), json!({})).await;
    assert_eq!(
        refused.unwrap_err(),
        (Happened::Nothing, "unavailable", None)
    );
}

#[tokio::test]
async fn spec_machfolder_002_lists_by_name_with_hidden_left_out() {
    let folder = tempfile::tempdir().unwrap();
    let root = folder.path();
    for name in ["beta/.git", "Alpha", ".secret"] {
        std::fs::create_dir_all(root.join(name)).unwrap();
    }
    std::fs::write(root.join("gamma.md"), "x").unwrap();
    let listed = ask::<MachineFoldersList>(&real(), &me(), json!({ "path": root }))
        .await
        .unwrap();
    assert_eq!(names(&listed), ["Alpha", "beta", "gamma.md"]);
    let items = listed["items"].as_array().unwrap();
    assert_eq!(items[0]["kind"], "folder");
    assert_eq!(items[0]["repository"], false);
    assert_eq!(items[1]["repository"], true);
    assert_eq!(items[1]["path"], json!(root.join("beta")));
    assert_eq!(items[2]["kind"], "file");
    assert!(items[2]["changedAtMs"].as_u64().unwrap() > 0);
    assert_eq!(listed["path"], json!(root));
}

#[tokio::test]
async fn spec_machfolder_002_a_name_comes_before_the_ones_it_begins() {
    let named = [
        "A B",
        "New folder 2",
        "a",
        "New folder",
        "A",
        "New folder.md",
    ];
    let entries = named.map(|name| entry(name, true)).to_vec();
    let area = Pretend::new([("/named", Ok(entries))]).area();
    let listed = ask::<MachineFoldersList>(&area, &me(), json!({"path": at("/named")}))
        .await
        .unwrap();
    assert_eq!(
        names(&listed),
        [
            "A",
            "a",
            "A B",
            "New folder",
            "New folder 2",
            "New folder.md"
        ]
    );
}

#[tokio::test]
async fn spec_machfolder_002_a_long_listing_goes_on_from_the_last_name() {
    let many = (0..1100).map(|each| entry(&format!("Folder {each:04}"), true));
    let area = Pretend::new([("/many", Ok(many.collect()))]).area();
    let (mut seen, mut after) = (Vec::new(), None::<String>);
    loop {
        let mut params = json!({"path": at("/many")});
        if let Some(after) = &after {
            params["after"] = json!(after);
        }
        let page = ask::<MachineFoldersList>(&area, &me(), params)
            .await
            .unwrap();
        seen.extend(names(&page).iter().map(|name| name.to_string()));
        match page.get("next") {
            Some(next) => after = Some(next.as_str().unwrap().to_owned()),
            None => break,
        }
    }
    let all: Vec<_> = (0..1100).map(|each| format!("Folder {each:04}")).collect();
    assert_eq!(seen, all);
}

#[tokio::test]
async fn spec_machfolder_003_a_path_that_cannot_be_listed_is_refused_with_its_reason() {
    let folder = tempfile::tempdir().unwrap();
    let file = folder.path().join("file");
    std::fs::write(&file, "x").unwrap();
    let missing = folder.path().join("missing");
    for (path, code) in [
        (json!("relative"), "invalid_request"),
        (json!(at("/a/../b")), "invalid_request"),
        (json!(missing), "path_not_found"),
        (json!(file), "not_a_folder"),
    ] {
        let refused = ask::<MachineFoldersList>(&real(), &me(), json!({ "path": path })).await;
        assert_eq!(refused.unwrap_err(), (Happened::Nothing, code, None));
    }
    let shut = Pretend::new([("/shut", Err(FolderRefusal::Denied))]).area();
    let refused = ask::<MachineFoldersList>(&shut, &me(), json!({"path": at("/shut")})).await;
    assert_eq!(
        refused.unwrap_err(),
        (Happened::Nothing, "folder_denied", None)
    );
}

#[tokio::test]
async fn spec_machfolder_004_makes_one_folder_and_refuses_a_taken_or_unusable_name() {
    let folder = tempfile::tempdir().unwrap();
    let root = folder.path();
    let make = |name: &'static str| async move {
        ask::<MachineFoldersCreate>(
            &real(),
            &me(),
            json!({"requestId": name, "path": root, "name": name}),
        )
        .await
    };
    let made = make("New folder").await.unwrap();
    assert_eq!(made["path"], json!(root.join("New folder")));
    assert!(root.join("New folder").is_dir());
    let long = "\u{5e74}".repeat(60);
    std::fs::create_dir(root.join(&long)).unwrap();
    let listed = ask::<MachineFoldersList>(&real(), &me(), json!({ "path": root })).await;
    assert_eq!(names(&listed.unwrap()), ["New folder", long.as_str()]);
    for (name, code) in [
        ("New folder", "folder_exists"),
        ("../out", "folder_name_refused"),
        (".hidden", "folder_name_refused"),
    ] {
        assert_eq!(
            make(name).await.unwrap_err(),
            (Happened::Nothing, code, None)
        );
    }
    let mut lost = Pretend::new([]);
    lost.made = Err(FolderRefusal::Unavailable);
    let params = json!({"requestId": "r", "path": at("/a"), "name": "b"});
    let unknown = ask::<MachineFoldersCreate>(&lost.area(), &me(), params).await;
    assert_eq!(
        unknown.unwrap_err(),
        (Happened::Unknown, "unavailable", None)
    );
}

#[tokio::test]
async fn spec_machfolder_005_finds_a_name_below_nearest_first_and_passes_over_what_is_closed() {
    let area = Pretend::new([
        (
            "/top",
            Ok(vec![
                entry("work", true),
                entry("Notes", true),
                entry("node_modules", true),
                entry(".notes", true),
                link("elsewhere"),
            ]),
        ),
        ("/top/Notes", Ok(vec![entry("old notes.md", false)])),
        ("/top/work", Ok(vec![entry("notes", true)])),
        ("/top/work/notes", Ok(vec![])),
        ("/top/node_modules", Ok(vec![entry("notes", true)])),
        ("/top/elsewhere", Ok(vec![entry("notes", true)])),
    ])
    .area();
    let params = json!({"path": at("/top"), "words": " NOTES "});
    let found = ask::<MachineFoldersSearch>(&area, &me(), params)
        .await
        .unwrap();
    assert_eq!(names(&found), ["Notes", "old notes.md", "notes"]);
    assert_eq!(found["truncated"], false);
    let blank = json!({"path": at("/top"), "words": "  "});
    let refused = ask::<MachineFoldersSearch>(&area, &me(), blank).await;
    assert_eq!(
        refused.unwrap_err(),
        (Happened::Nothing, "invalid_request", None)
    );
}

#[tokio::test]
async fn spec_machfolder_005_stops_in_time_or_at_enough_and_says_there_may_be_more() {
    let many: Vec<_> = (0..100)
        .map(|each| entry(&format!("a{each:03}"), false))
        .collect();
    let mut slow = Pretend::new([("/top", Ok(many.clone()))]);
    slow.each_look = Duration::from_millis(400);
    let params = || json!({"path": at("/top"), "words": "a"});
    let found = ask::<MachineFoldersSearch>(&slow.area(), &me(), params())
        .await
        .unwrap();
    assert_eq!(
        (names(&found).len(), &found["truncated"]),
        (4, &json!(true))
    );
    let folders: Vec<_> = (0..100)
        .map(|each| entry(&format!("b{each:03}"), true))
        .collect();
    let mut empty = Pretend::new([("/top", Ok(folders))]);
    for each in 0..100 {
        let path = at(&format!("/top/b{each:03}"));
        empty.folders.insert(path.into(), Ok(vec![]));
    }
    empty.each_look = Duration::from_millis(15);
    let found = ask::<MachineFoldersSearch>(&empty.area(), &me(), params())
        .await
        .unwrap();
    assert_eq!(
        (names(&found).len(), &found["truncated"]),
        (0, &json!(true))
    );
    let full = Pretend::new([("/top", Ok(many))]).area();
    let found = ask::<MachineFoldersSearch>(&full, &me(), params())
        .await
        .unwrap();
    assert_eq!(
        (names(&found).len(), &found["truncated"]),
        (60, &json!(true))
    );
    let closed = Pretend::new([
        ("/top", Ok(vec![entry("b", true)])),
        ("/top/b", Err(FolderRefusal::Denied)),
    ]);
    let found = ask::<MachineFoldersSearch>(&closed.area(), &me(), params())
        .await
        .unwrap();
    assert_eq!(
        (names(&found).len(), &found["truncated"]),
        (0, &json!(true))
    );
}

#[tokio::test]
async fn spec_machfolder_005_a_folder_with_more_names_than_that_is_not_read_to_its_end() {
    let many = (0..FIND_AMONG + 5_000).map(|each| entry(&format!("a{each}"), false));
    let crowded = Pretend::new([("/top", Ok(many.collect()))]);
    let looks = crowded.looks.clone();
    let params = json!({"path": at("/top"), "words": "nothing"});
    let found = ask::<MachineFoldersSearch>(&crowded.area(), &me(), params).await;
    assert_eq!(found.unwrap()["truncated"], true);
    assert_eq!(looks.load(Ordering::Relaxed), FIND_AMONG + 1);
}

#[tokio::test]
async fn spec_machfolder_004_a_repeat_makes_nothing_more() {
    let folder = tempfile::tempdir().unwrap();
    let root = folder.path();
    let area = real();
    let make = |caller: Caller, id: &'static str, name: &'static str| {
        let area = &area;
        let params = json!({"requestId": id, "path": root, "name": name});
        async move { ask::<MachineFoldersCreate>(area, &caller, params).await }
    };
    let first = make(me(), "one", "Speed").await.unwrap();
    assert_eq!(make(me(), "one", "Speed").await.unwrap(), first);
    assert_eq!(
        make(me(), "one", "Other").await.unwrap_err(),
        (Happened::Nothing, "request_reused", None)
    );
    assert!(!root.join("Other").exists());
    let someone = owner(person("p2", "o1"));
    for (caller, id) in [(me(), "two"), (someone, "one")] {
        assert_eq!(
            make(caller, id, "Speed").await.unwrap_err(),
            (Happened::Nothing, "folder_exists", None)
        );
    }
}
