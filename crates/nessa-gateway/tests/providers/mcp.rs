use super::super::slot_reads::{SlotJob, SlotKey};
use super::super::slots::{SlotError, SlotName};
use super::super::writes::{ProviderWrite, WriteJob, WriteOutcome, WriteRefusal};
use super::super::McpConnections;
use super::*;
use crate::core::local_programs::ProgramStart;
use nessa_auth::domain::{OrganizationId, Owner, PrincipalId};
use nessa_issues::application::{
    IssueStore, ProviderWriteJournal, SourceKind, SourceStore, WriteAct,
};
use nessa_issues::domain::{IssueId, ProjectId, Status, WITHDRAWN_TITLE};
use nessa_issues::infrastructure::LocalIssueStore;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::sync::Arc;

pub(crate) fn connections() -> McpConnections {
    let clock = Arc::new(nessa_sdk::infrastructure::clock::RuntimeClock::new());
    let over = nessa_mcp_client::McpServers::new(Vec::new(), clock.clone()).unwrap();
    McpConnections {
        over: Arc::new(over),
        clock,
    }
}

struct World {
    directory: tempfile::TempDir,
    store: Arc<LocalIssueStore>,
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
    let store = Arc::new(LocalIssueStore::open(&private.join("issues.sqlite3")).unwrap());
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
        self.run(node, &self.scopes, false).await
    }

    async fn run(&self, node: &Path, scopes: &[String], check_only: bool) -> MirrorAudit {
        let mut process = crate::core::local_programs::tests::supervised()
            .start(ProgramStart {
                executable: node,
                arguments: &[script().into_os_string()],
                workspace: self.directory.path(),
                environment: &[],
            })
            .unwrap();
        let input = std::mem::replace(&mut process.input, Box::new(tokio::io::sink()));
        let output = std::mem::replace(&mut process.output, Box::new(tokio::io::empty()));
        let client = Client::open(input, output, connections().over.as_ref())
            .await
            .unwrap();
        let mut audit = MirrorAudit::default();
        MirrorRun {
            store: self.store.as_ref(),
            binding: self.binding.clone(),
            scopes,
            at: 50,
            admitted: None,
            confirm_revoked: None,
            check_only,
        }
        .run_into(&client, &mut audit)
        .await;
        client.close().await;
        let _ = process
            .control
            .cleanup(Duration::from_millis(250), Duration::from_secs(1))
            .await;
        audit
    }

    async fn send(
        &self,
        node: &Path,
        act: WriteAct,
        intent: &str,
        permitted: bool,
    ) -> WriteOutcome {
        self.send_within(node, act, intent, &[permitted], None, self.store.clone())
            .await
            .expect("an uncut write finishes")
    }

    async fn send_within(
        &self,
        node: &Path,
        act: WriteAct,
        intent: &str,
        permits: &[bool],
        cut: Option<Duration>,
        journal: Arc<dyn ProviderWriteJournal>,
    ) -> Option<WriteOutcome> {
        let mut process = crate::core::local_programs::tests::supervised()
            .start(ProgramStart {
                executable: node,
                arguments: &[script().into_os_string()],
                workspace: self.directory.path(),
                environment: &[],
            })
            .unwrap();
        let input = std::mem::replace(&mut process.input, Box::new(tokio::io::sink()));
        let output = std::mem::replace(&mut process.output, Box::new(tokio::io::empty()));
        let client = Client::open(input, output, connections().over.as_ref())
            .await
            .unwrap();
        let store = self.store.clone();
        let source = super::super::McpSource {
            scopes: self.scopes.clone(),
            mirrors: store,
            journal: journal.clone(),
            connections: connections(),
            run: "run-1".to_owned(),
        };
        let link = self.link("h1").await.unwrap();
        let mut job = WriteJob::new(
            ProviderWrite {
                binding: self.binding.clone(),
                scope: link.scope,
                handle: "h1".to_owned(),
                version: link.version,
                intent: intent.to_owned(),
                act,
            },
            "p".to_owned(),
            60,
        );
        let fence = |_| -> futures_util::future::BoxFuture<'_, _> { Box::pin(async { None }) };
        let asked = std::sync::atomic::AtomicUsize::new(0);
        let admitted = || -> futures_util::future::BoxFuture<'_, bool> {
            let at = asked.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            let permitted = permits[at.min(permits.len() - 1)];
            Box::pin(async move { permitted })
        };
        let exchanged = super::super::writes::exchange(
            &client,
            &mut job,
            &source,
            Some(super::super::board::Scope {
                operation: uuid::Uuid::new_v4(),
                fence: &fence,
                admitted: &admitted,
            }),
        );
        let finished = match cut {
            Some(after) => tokio::time::timeout(after, exchanged).await.is_ok(),
            None => {
                exchanged.await;
                true
            }
        };
        client.close().await;
        let _ = process
            .control
            .cleanup(Duration::from_millis(250), Duration::from_secs(1))
            .await;
        if !finished {
            drop(job);
            return None;
        }
        Some(job.finish(journal.as_ref(), "run-1", None, 70).await)
    }

    async fn slot(&self, node: &Path, mut job: SlotJob) -> SlotJob {
        let mut process = crate::core::local_programs::tests::supervised()
            .start(ProgramStart {
                executable: node,
                arguments: &[script().into_os_string()],
                workspace: self.directory.path(),
                environment: &[],
            })
            .unwrap();
        let input = std::mem::replace(&mut process.input, Box::new(tokio::io::sink()));
        let output = std::mem::replace(&mut process.output, Box::new(tokio::io::empty()));
        let client = Client::open(input, output, connections().over.as_ref())
            .await
            .unwrap();
        super::super::slot_reads::exchange(&client, &mut job).await;
        client.close().await;
        let _ = process
            .control
            .cleanup(Duration::from_millis(250), Duration::from_secs(1))
            .await;
        job
    }

    async fn receipt(&self, intent: &str) -> (String, Option<String>) {
        let row = self
            .store
            .read_write(self.binding.clone(), intent.to_owned(), "run-1".to_owned())
            .await
            .unwrap()
            .unwrap();
        (row.state, row.outcome)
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

    let audit = world.sync(&node).await;
    assert_eq!(
        (audit.opened, audit.outcome),
        (2, MirrorOutcome::Complete),
        "{audit:?}"
    );
    let first = world.link("h1").await.unwrap().issue.unwrap();
    assert_eq!(world.issue(&first).await.title.as_str(), "First");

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

    world.put(
        "h1",
        json!({ "scope": "s2", "item": "b#1", "version": "v3", "title": "Secret",
                "state": "todo", "classification": "localOnly" }),
    );
    world.sync(&node).await;
    let link = world.link("h1").await.unwrap();
    assert!(!link.shared);
    assert_eq!(world.issue(&first).await.title.as_str(), WITHDRAWN_TITLE);

    let mut state = world.read();
    state["items"]["h3"]["gone"] = json!(true);
    state["floor"] = json!(state["log"].as_array().unwrap().len() + 1);
    world.write(state);
    let audit = world.sync(&node).await;
    assert!(audit.expired >= 1, "{audit:?}");
    assert!(!world.link("h3").await.unwrap().shared);
}

#[tokio::test]
async fn a_list_releases_a_scope_no_longer_configured() {
    let Some(node) = node() else {
        return;
    };
    let world = world(
        json!({
            "h1": item("s1", "a#1", "v1", "First"),
            "h2": item("s2", "b#1", "v1", "Second"),
        }),
        &["s1", "s2"],
    )
    .await;
    assert_eq!(world.sync(&node).await.opened, 2);
    let audit = world.run(&node, &["s1".to_owned()], true).await;
    assert_eq!(
        (audit.outcome, audit.withdrawn),
        (MirrorOutcome::Complete, 1),
        "{audit:?}"
    );
    assert!(world.link("h1").await.unwrap().shared);
    assert!(
        !world.link("h2").await.unwrap().shared,
        "a list never serves a scope it did not open"
    );
}

#[tokio::test]
async fn spec_provider_024_revoked_list() {
    let Some(node) = node() else {
        return;
    };
    let world = world(json!({ "h1": item("s1", "a#1", "v1", "First") }), &["s1"]).await;
    assert_eq!(world.sync(&node).await.opened, 1);
    let id = world.link("h1").await.unwrap().issue.unwrap();
    let mut state = world.read();
    state["revoked"] = json!(["s1"]);
    world.write(state);
    let audit = world.sync(&node).await;
    assert_eq!(
        (audit.outcome, audit.opened, audit.withdrawn),
        (MirrorOutcome::Revoked, 0, 1),
        "{audit:?}"
    );
    assert!(!world.link("h1").await.unwrap().shared);
    let withdrawn = world.issue(&id).await;
    assert_eq!(
        (withdrawn.title.as_str(), withdrawn.status),
        (WITHDRAWN_TITLE, Status::Canceled),
        "a revoked scope keeps none of its saved content"
    );

    let mut state = world.read();
    state["revoked"] = json!([]);
    world.write(state);
    let audit = world.sync(&node).await;
    assert_eq!(audit.outcome, MirrorOutcome::Complete, "{audit:?}");
    let link = world.link("h1").await.unwrap();
    assert_eq!((link.shared, link.issue.as_ref()), (true, Some(&id)));
    assert_eq!(world.issue(&id).await.title.as_str(), "First");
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
    let first = world.sync(&node).await;
    assert_eq!(first.outcome, MirrorOutcome::Paging, "{first:?}");
    assert!(first.opened < 25);
    let kept = world.link("h00").await.unwrap().issue;
    let second = world.sync(&node).await;
    assert_eq!(second.outcome, MirrorOutcome::Complete, "{second:?}");
    assert_eq!(first.opened + second.opened, 25);
    assert_eq!(world.link("h00").await.unwrap().issue, kept);
}

#[tokio::test]
async fn spec_provider_026_dropped_write_settles_unknown() {
    let Some(node) = node() else {
        return;
    };
    let world = world(json!({ "h1": item("s1", "a#1", "v1", "First") }), &["s1"]).await;
    world.sync(&node).await;
    let react = |on| WriteAct::React {
        target: None,
        reaction: "+1".to_owned(),
        on,
    };
    let mut hang = world.read();
    hang["hang"] = json!("provider_react");
    world.write(hang);
    assert_eq!(
        world
            .send_within(
                &node,
                react(true),
                "r1",
                &[true],
                Some(Duration::from_secs(2)),
                world.store.clone(),
            )
            .await,
        None,
        "the caller gave up while the provider held the reaction"
    );
    let mut settled = String::new();
    for _ in 0..50 {
        settled = world.receipt("r1").await.0;
        if settled != "sent" {
            break;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    assert_eq!(settled, "unknown", "a dropped write is never left sent");
    let mut answer = world.read();
    answer["hang"] = Value::Null;
    world.write(answer);
    assert_eq!(
        world.send(&node, react(false), "r2", true).await,
        WriteOutcome::Applied { comment: None },
        "the next toggle of that target is not blocked"
    );
}

struct SettleFailsOnce {
    store: Arc<LocalIssueStore>,
    failed: std::sync::atomic::AtomicBool,
}

impl ProviderWriteJournal for SettleFailsOnce {
    fn mirror_link(
        &self,
        binding: MirrorBinding,
        issue: IssueId,
    ) -> nessa_issues::application::IssueFuture<'_, Option<MirrorLinkRow>> {
        self.store.mirror_link(binding, issue)
    }

    fn journal_write(
        &self,
        binding: MirrorBinding,
        receipt: nessa_issues::application::WriteReceipt,
    ) -> nessa_issues::application::IssueFuture<'_, nessa_issues::application::Journaled> {
        self.store.journal_write(binding, receipt)
    }

    fn settle_write(
        &self,
        binding: MirrorBinding,
        key: nessa_issues::application::WriteKey,
        settled: nessa_issues::application::WriteSettled,
        at: i64,
    ) -> nessa_issues::application::IssueFuture<'_, bool> {
        if !self.failed.swap(true, std::sync::atomic::Ordering::SeqCst) {
            return Box::pin(async { Err(nessa_issues::application::StoreError::Unavailable) });
        }
        self.store.settle_write(binding, key, settled, at)
    }

    fn read_write(
        &self,
        binding: MirrorBinding,
        intent: String,
        run: String,
    ) -> nessa_issues::application::IssueFuture<'_, Option<nessa_issues::application::WriteRow>>
    {
        self.store.read_write(binding, intent, run)
    }
}

#[tokio::test]
async fn spec_provider_026_failed_settle_keeps_the_known_outcome() {
    let Some(node) = node() else {
        return;
    };
    let world = world(json!({ "h1": item("s1", "a#1", "v1", "First") }), &["s1"]).await;
    world.sync(&node).await;
    let journal = Arc::new(SettleFailsOnce {
        store: world.store.clone(),
        failed: std::sync::atomic::AtomicBool::new(false),
    });
    let react = WriteAct::React {
        target: None,
        reaction: "+1".to_owned(),
        on: true,
    };
    assert_eq!(
        world
            .send_within(&node, react, "r1", &[true], None, journal)
            .await,
        Some(WriteOutcome::Unknown),
        "the caller is told unknown while the receipt is not yet settled"
    );
    let mut settled = String::new();
    for _ in 0..100 {
        settled = world.receipt("r1").await.0;
        if settled != "sent" {
            break;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    assert_eq!(
        settled, "applied",
        "the guard settles the provider's answer later"
    );
}

fn comment(body: &str) -> WriteAct {
    WriteAct::Comment {
        body: body.to_owned(),
    }
}

#[tokio::test]
async fn spec_provider_026_comment_sent_once() {
    let Some(node) = node() else {
        eprintln!("node is not installed; the scripted provider cannot run");
        return;
    };
    let world = world(json!({ "h1": item("s1", "a#1", "v1", "First") }), &["s1"]).await;
    world.sync(&node).await;

    assert_eq!(
        world.send(&node, comment("hello"), "i1", true).await,
        WriteOutcome::Applied {
            comment: Some("C_1".to_owned())
        }
    );
    assert_eq!(
        world.receipt("i1").await,
        ("applied".to_owned(), Some("C_1".to_owned()))
    );

    let mut lost = world.read();
    lost["lose"] = json!("provider_comment");
    world.write(lost);
    assert_eq!(
        world.send(&node, comment("again"), "i2", true).await,
        WriteOutcome::Unknown
    );
    assert_eq!(world.receipt("i2").await.0, "unknown");
    assert_eq!(world.read()["sent"]["provider_comment"], 2);
    assert_eq!(
        world.send(&node, comment("again"), "i2", true).await,
        WriteOutcome::Unknown
    );
    assert_eq!(
        world.send(&node, comment("hello"), "i1", true).await,
        WriteOutcome::Applied {
            comment: Some("C_1".to_owned())
        }
    );
    assert_eq!(world.read()["sent"]["provider_comment"], 2);

    assert_eq!(
        world.send(&node, comment("no"), "i3", false).await,
        WriteOutcome::Denied
    );
    assert_eq!(
        world.send(&node, comment(""), "i4", true).await,
        WriteOutcome::Refused(WriteRefusal::Invalid)
    );
    assert_eq!(
        world
            .send(&node, comment(&"x".repeat(64 * 1024 + 1)), "i5", true)
            .await,
        WriteOutcome::Refused(WriteRefusal::Invalid)
    );
    assert_eq!(world.read()["sent"]["provider_comment"], 2);
}

#[tokio::test]
async fn spec_provider_026_reaction_refused_when_stale() {
    let Some(node) = node() else {
        eprintln!("node is not installed; the scripted provider cannot run");
        return;
    };
    let world = world(json!({ "h1": item("s1", "a#1", "v1", "First") }), &["s1"]).await;
    world.sync(&node).await;
    let react = |on| WriteAct::React {
        target: None,
        reaction: "+1".to_owned(),
        on,
    };
    assert_eq!(
        world.send(&node, react(true), "r1", true).await,
        WriteOutcome::Applied { comment: None }
    );
    assert_eq!(world.read()["reactions"]["h1/issue/+1"], true);

    let mut changed = world.read();
    changed["items"]["h1"]["version"] = json!("v2");
    world.write(changed);
    assert_eq!(
        world.send(&node, react(false), "r2", true).await,
        WriteOutcome::Refused(WriteRefusal::Conflict)
    );
    assert!(world
        .store
        .read_write(world.binding.clone(), "r2".to_owned(), "run-1".to_owned())
        .await
        .unwrap()
        .is_none());

    let mut narrowed = world.read();
    narrowed["items"]["h1"]["version"] = json!("v1");
    narrowed["capabilities"] = json!(["read", "poll"]);
    world.write(narrowed);
    assert_eq!(
        world.send(&node, react(false), "r3", true).await,
        WriteOutcome::Refused(WriteRefusal::Unsupported)
    );
    assert_eq!(world.read()["sent"]["provider_react"], 1);
}

fn key(version: &str) -> SlotKey {
    SlotKey {
        scope: "s1".to_owned(),
        handle: "h1".to_owned(),
        version: version.to_owned(),
    }
}

fn offers_job() -> SlotJob {
    SlotJob::Offers {
        scope: "s1".to_owned(),
        answer: None,
    }
}

fn page_job(version: &str) -> SlotJob {
    SlotJob::Page(Box::new(super::super::slot_reads::PageJob {
        key: key(version),
        slot: SlotName::IssueDetails,
        answer: None,
    }))
}

fn offered(job: SlotJob) -> Result<super::super::slot_reads::Offered, SlotError> {
    match job {
        SlotJob::Offers { answer, .. } => answer.expect("the offers were answered"),
        SlotJob::Page(_) => panic!("an offers job stays an offers job"),
    }
}

fn shown(job: SlotJob) -> Result<Option<super::super::slots::SlotPage>, SlotError> {
    match job {
        SlotJob::Page(job) => job.answer.expect("the page was answered"),
        SlotJob::Offers { .. } => panic!("a page job stays a page job"),
    }
}

fn with_page(world: &World) {
    let mut pages = world.read();
    pages["pages"] = json!({
        "ui://scripted/details": { "slot": "issue.details", "html": "<p>extras</p>", "prefersBorder": true }
    });
    world.write(pages);
}

#[tokio::test]
async fn a_slot_page_reads_the_issue_at_its_version_and_the_page_the_provider_lists() {
    let Some(node) = node() else {
        eprintln!("node is not installed; the scripted provider cannot run");
        return;
    };
    let world = world(json!({ "h1": item("s1", "a#1", "v1", "First") }), &["s1"]).await;
    with_page(&world);

    let offers = offered(world.slot(&node, offers_job()).await).unwrap();
    assert_eq!(
        offers.uri(SlotName::IssueDetails),
        Some("ui://scripted/details")
    );
    assert_eq!(
        world.read()["calls"].get("provider_read"),
        None,
        "offers read no item"
    );

    let page = shown(world.slot(&node, page_job("v1")).await)
        .unwrap()
        .unwrap();
    assert_eq!(page.uri, "ui://scripted/details");
    assert_eq!(page.html, "<p>extras</p>");
    assert_eq!(page.prefers_border, Some(true));
    assert_eq!(page.content["title"], "First");
    assert_eq!(page.native, json!({ "item": "a#1" }));

    world.put("h1", item("s1", "a#1", "v2", "First"));
    assert_eq!(
        shown(world.slot(&node, page_job("v1")).await),
        Ok(None),
        "a version the provider has moved past shows the plain issue until the mirror follows"
    );
}

#[tokio::test]
async fn a_revoked_scope_ends_both_slot_reads() {
    let Some(node) = node() else {
        eprintln!("node is not installed; the scripted provider cannot run");
        return;
    };
    let world = world(json!({ "h1": item("s1", "a#1", "v1", "First") }), &["s1"]).await;
    with_page(&world);
    let mut revoked = world.read();
    revoked["revoked"] = json!(["s1"]);
    world.write(revoked);
    assert_eq!(
        offered(world.slot(&node, offers_job()).await),
        Err(SlotError::Revoked)
    );
    assert_eq!(
        shown(world.slot(&node, page_job("v1")).await),
        Err(SlotError::Revoked)
    );
}

#[tokio::test]
async fn a_slot_page_ends_for_a_local_only_or_gone_item() {
    let Some(node) = node() else {
        eprintln!("node is not installed; the scripted provider cannot run");
        return;
    };
    let mut local = item("s1", "a#1", "v1", "First");
    local["classification"] = json!("localOnly");
    let world = world(json!({ "h1": local }), &["s1"]).await;
    with_page(&world);
    assert_eq!(
        shown(world.slot(&node, page_job("v1")).await),
        Err(SlotError::Revoked)
    );
    world.remove("h1");
    assert_eq!(
        shown(world.slot(&node, page_job("v1")).await),
        Err(SlotError::Revoked)
    );
    assert_eq!(world.read()["sent"].get("resources/read"), None);
}

#[tokio::test]
async fn a_slot_the_provider_does_not_list_reads_no_item_and_no_page() {
    let Some(node) = node() else {
        eprintln!("node is not installed; the scripted provider cannot run");
        return;
    };
    let world = world(json!({ "h1": item("s1", "a#1", "v1", "First") }), &["s1"]).await;
    assert_eq!(shown(world.slot(&node, page_job("v1")).await), Ok(None));
    let world_now = world.read();
    assert_eq!(world_now["calls"].get("provider_read"), None);
    assert_eq!(world_now["calls"].get("provider_visible"), None);
    assert_eq!(world_now["sent"].get("resources/read"), None);
}

#[tokio::test]
async fn a_write_refused_after_its_receipt_is_journalled_is_not_sent() {
    let Some(node) = node() else {
        eprintln!("node is not installed; the scripted provider cannot run");
        return;
    };
    let world = world(json!({ "h1": item("s1", "a#1", "v1", "First") }), &["s1"]).await;
    world.sync(&node).await;
    let outcome = world
        .send_within(
            &node,
            comment("late"),
            "i1",
            &[true, false],
            None,
            world.store.clone(),
        )
        .await;
    assert_eq!(outcome, Some(WriteOutcome::Denied));
    assert_eq!(
        world.receipt("i1").await,
        ("failed".to_owned(), Some("withdrawn".to_owned())),
        "the receipt says why nothing was sent"
    );
    assert_eq!(world.read()["calls"].get("provider_comment"), None);
}

#[tokio::test]
async fn a_local_only_description_offers_no_page() {
    let Some(node) = node() else {
        eprintln!("node is not installed; the scripted provider cannot run");
        return;
    };
    let world = world(json!({ "h1": item("s1", "a#1", "v1", "First") }), &["s1"]).await;
    with_page(&world);
    let mut local = world.read();
    local["describeClassification"] = json!("localOnly");
    world.write(local);
    let offers = offered(world.slot(&node, offers_job()).await).unwrap();
    assert_eq!(offers.uri(SlotName::IssueDetails), None);
    assert_eq!(shown(world.slot(&node, page_job("v1")).await), Ok(None));
    assert_eq!(world.read()["sent"].get("resources/read"), None);
}
