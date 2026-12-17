//! A sync against the scripted MCP provider (scripts/providers/
//! mcp-scripted-provider.mjs): list, move between scopes, address reuse,
//! removal, a local-only turn and an expired cursor (PROVIDER-024).

use super::*;
use nessa_auth::domain::{OrganizationId, Owner, PrincipalId};
use nessa_issues::application::{IssueStore, SourceKind, SourceStore};
use nessa_issues::domain::{IssueId, ProjectId, Status};
use nessa_issues::infrastructure::LocalIssueStore;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

struct World {
    directory: tempfile::TempDir,
    store: LocalIssueStore,
    binding: MirrorBinding,
    scopes: Vec<String>,
}

fn owner() -> Owner {
    Owner::person(
        OrganizationId::new("org").unwrap(),
        PrincipalId::new("p").unwrap(),
    )
}

fn script() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../scripts/providers/mcp-scripted-provider.mjs")
}

fn node() -> Option<PathBuf> {
    std::env::var_os("PATH").and_then(|paths| {
        std::env::split_paths(&paths)
            .map(|dir| dir.join("node"))
            .find(|path| path.is_file())
    })
}

async fn world(items: Value, scopes: &[&str]) -> World {
    let directory = tempfile::tempdir().unwrap();
    let private = directory.path().join("private");
    nessa_local_storage::create_directory(&private).unwrap();
    let store = LocalIssueStore::open(&private.join("issues.sqlite3")).unwrap();
    let project = ProjectId::new("ch_a").unwrap();
    let registration = uuid::Uuid::from_u128(9);
    let row = store
        .put_source(
            owner(),
            project.clone(),
            SourceKind::Provider(registration),
            Some(0),
            1,
        )
        .await
        .unwrap()
        .unwrap();
    let world = World {
        directory,
        store,
        binding: MirrorBinding {
            owner: owner(),
            project,
            registration: registration.to_string(),
            version: row.version,
        },
        scopes: scopes.iter().map(|scope| (*scope).to_owned()).collect(),
    };
    world.write(json!({ "items": items, "log": [], "floor": 0, "page": 1 }));
    world
}

impl World {
    fn read(&self) -> Value {
        serde_json::from_slice(&std::fs::read(self.directory.path().join("world.json")).unwrap())
            .unwrap()
    }

    fn write(&self, world: Value) {
        std::fs::write(self.directory.path().join("world.json"), world.to_string()).unwrap();
    }

    /// Changes one item and logs a put of it, as a provider's feed would.
    fn put(&self, handle: &str, item: Value) {
        let mut world = self.read();
        world["items"][handle] = item.clone();
        let mut entry = item;
        entry["kind"] = json!("put");
        entry["handle"] = json!(handle);
        world["log"].as_array_mut().unwrap().push(entry);
        self.write(world);
    }

    fn remove(&self, handle: &str) {
        let mut world = self.read();
        let scope = world["items"][handle]["scope"].clone();
        world["items"][handle]["gone"] = json!(true);
        world["log"]
            .as_array_mut()
            .unwrap()
            .push(json!({ "kind": "remove", "handle": handle, "scope": scope }));
        self.write(world);
    }

    async fn sync(&self, node: &Path) -> MirrorAudit {
        let mut process = crate::core::infrastructure::process::start(
            node,
            &[script().into_os_string()],
            self.directory.path(),
            Vec::new(),
        )
        .unwrap();
        let input = std::mem::replace(&mut process.input, Box::new(tokio::io::sink()));
        let output = std::mem::replace(&mut process.output, Box::new(tokio::io::empty()));
        let client = Client::open(input, output).await.unwrap();
        let audit = MirrorRun {
            store: &self.store,
            binding: self.binding.clone(),
            scopes: &self.scopes,
            at: 50,
            admitted: None,
            check_only: false,
        }
        .run(&client)
        .await;
        client.close().await;
        let _ = process
            .control
            .cleanup(Duration::from_millis(250), Duration::from_secs(1))
            .await;
        audit
    }

    async fn link(&self, handle: &str) -> Option<MirrorLinkRow> {
        self.store
            .mirror_links(self.binding.clone(), vec![handle.to_owned()])
            .await
            .unwrap()
            .pop()
    }

    async fn issue(&self, id: &IssueId) -> nessa_issues::domain::Issue {
        self.store.read(owner(), id.clone()).await.unwrap().unwrap()
    }
}

fn item(scope: &str, item: &str, version: &str, title: &str) -> Value {
    json!({ "scope": scope, "item": item, "version": version, "title": title, "state": "todo" })
}

#[tokio::test]
async fn spec_provider_024_moved_and_reused() {
    let Some(node) = node() else {
        eprintln!("node is not installed; the scripted provider cannot run");
        return;
    };
    let world = world(
        json!({
            "h1": item("s1", "a#1", "v1", "First"),
            "h2": item("s1", "a#2", "v1", "Second"),
        }),
        &["s1", "s2"],
    )
    .await;

    // A first sync scans both scopes, a page of one at a time.
    let audit = world.sync(&node).await;
    assert_eq!(
        (audit.opened, audit.outcome),
        (2, MirrorOutcome::Complete),
        "{audit:?}"
    );
    let first = world.link("h1").await.unwrap().issue.unwrap();
    assert_eq!(world.issue(&first).await.title.as_str(), "First");

    // h1 moves to s2 under a new address: same issue, and s1 is scanned again.
    world.put("h1", item("s2", "b#1", "v2", "First, moved"));
    let audit = world.sync(&node).await;
    assert_eq!(audit.rescans, 1, "{audit:?}");
    let link = world.link("h1").await.unwrap();
    assert_eq!(
        (link.scope.as_str(), link.issue.as_ref()),
        ("s2", Some(&first))
    );
    assert!(link.shared);
    assert_eq!(world.issue(&first).await.title.as_str(), "First, moved");
    assert!(
        world.link("h2").await.unwrap().shared,
        "the rescan keeps what s1 still lists"
    );

    // h2 is removed and a new handle takes its address: a new issue.
    world.remove("h2");
    world.put("h3", item("s1", "a#2", "v1", "Third"));
    let audit = world.sync(&node).await;
    assert_eq!((audit.opened, audit.withdrawn), (1, 1), "{audit:?}");
    let second = world.link("h2").await.unwrap();
    let third = world.link("h3").await.unwrap();
    assert!(!second.shared && third.shared);
    assert_ne!(second.issue, third.issue);
    assert_eq!(
        world.issue(second.issue.as_ref().unwrap()).await.status,
        Status::Canceled
    );

    // h1 turns local-only: withdrawn, keeping its id.
    world.put(
        "h1",
        json!({ "scope": "s2", "item": "b#1", "version": "v3", "title": "Secret",
                "state": "todo", "classification": "localOnly" }),
    );
    world.sync(&node).await;
    let link = world.link("h1").await.unwrap();
    assert!(!link.shared);
    assert_eq!(world.issue(&first).await.title.as_str(), "First, moved");

    // h3 is deleted with no removal in the feed, and the provider expires
    // every cursor: the scan that follows closes it.
    let mut state = world.read();
    state["items"]["h3"]["gone"] = json!(true);
    state["floor"] = json!(state["log"].as_array().unwrap().len() + 1);
    world.write(state);
    let audit = world.sync(&node).await;
    assert!(audit.expired >= 1, "{audit:?}");
    assert!(!world.link("h3").await.unwrap().shared);
}

#[tokio::test]
async fn spec_provider_024_revoked_list() {
    let Some(node) = node() else {
        return;
    };
    let world = world(json!({ "h1": item("s1", "a#1", "v1", "First") }), &["s1"]).await;
    let mut state = world.read();
    state["revoked"] = json!(["s1"]);
    world.write(state);
    let audit = world.sync(&node).await;
    assert_eq!((audit.outcome, audit.opened), (MirrorOutcome::Revoked, 0));
}

#[tokio::test]
async fn spec_provider_024_local_only_skipped() {
    let Some(node) = node() else {
        return;
    };
    let world = world(
        json!({
            "h1": item("s1", "a#1", "v1", "Shared"),
            "h2": { "scope": "s1", "item": "a#2", "version": "v1", "title": "Private",
                    "state": "todo", "classification": "localOnly" },
        }),
        &["s1"],
    )
    .await;
    let audit = world.sync(&node).await;
    assert_eq!((audit.opened, audit.skipped), (1, 1), "{audit:?}");
    assert!(
        world.link("h2").await.is_none(),
        "nothing is kept of a local-only item"
    );
    assert_eq!(audit.outcome, MirrorOutcome::Complete);
}

#[tokio::test]
async fn spec_provider_024_restart_resume() {
    let Some(node) = node() else {
        return;
    };
    let items: serde_json::Map<String, Value> = (0..25)
        .map(|n| {
            (
                format!("h{n:02}"),
                item("s1", &format!("a#{n}"), "v1", &format!("Issue {n}")),
            )
        })
        .collect();
    let world = world(Value::Object(items), &["s1"]).await;
    // A page of one at a time: the first sync stops at its page budget.
    let first = world.sync(&node).await;
    assert_eq!(first.outcome, MirrorOutcome::Paging, "{first:?}");
    assert!(first.opened < 25);
    let kept = world.link("h00").await.unwrap().issue;
    let second = world.sync(&node).await;
    assert_eq!(second.outcome, MirrorOutcome::Complete, "{second:?}");
    assert_eq!(first.opened + second.opened, 25);
    assert_eq!(world.link("h00").await.unwrap().issue, kept);
}
