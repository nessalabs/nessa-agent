use super::*;
use crate::application::{
    ChangesAudit, ChangesAuditRecord, ConversationFuture, ConversationLimits, ConversationWiring,
    RequestedConversation, SubmissionMode, SubmittedMessage,
};
use nessa_auth_ports::domain::{OrganizationId, PrincipalId};
use nessa_changes::application::{
    BaseFacts, BlobRead, ChangesFuture, ChangesService, ComparedWith, GuideStore, Opened,
    RepositoryReader, RepositoryRoot, SourceError, StoreFuture, StoredGuide, Tracked, Untracked,
    WorktreeRead,
};
use nessa_changes::domain::{ObjectFormat, ObjectId, Push, PushCommand, PushedCommit, RepoPath};
use serde_json::{json, Value};
use std::path::{Component, Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::{oneshot, Semaphore};
use uuid::Uuid;

#[derive(Default)]
struct Repository {
    titles: Mutex<Vec<String>>,
    asked: Mutex<Vec<PushCommand>>,
    fails: Mutex<bool>,
    opened: Mutex<Vec<PathBuf>>,
    waits: Mutex<bool>,
}

fn not_asked<'a, T>() -> ChangesFuture<'a, T> {
    unreachable!("a push reads no change")
}

fn without_steps_up(folder: &Path) -> PathBuf {
    let mut place = PathBuf::new();
    for part in folder.components() {
        match part {
            Component::ParentDir => {
                place.pop();
            }
            part => place.push(part),
        }
    }
    place
}

impl RepositoryReader for Repository {
    fn resolve<'a>(&'a self, folder: &'a Path) -> ChangesFuture<'a, Option<PathBuf>> {
        Box::pin(async move { Ok(Some(without_steps_up(folder))) })
    }

    fn open<'a>(&'a self, folder: &'a Path) -> ChangesFuture<'a, Opened> {
        self.opened.lock().unwrap().push(folder.to_path_buf());
        Box::pin(async move {
            Ok(Opened::Repository(RepositoryRoot {
                root: folder.to_path_buf(),
                format: ObjectFormat::Sha1,
            }))
        })
    }

    fn push<'a>(
        &'a self,
        _: &'a RepositoryRoot,
        command: &'a PushCommand,
    ) -> ChangesFuture<'a, Option<Push>> {
        Box::pin(async move {
            self.asked.lock().unwrap().push(command.clone());
            if *self.fails.lock().unwrap() {
                return Err(SourceError::GitUnavailable);
            }
            if *self.waits.lock().unwrap() {
                std::future::pending::<()>().await;
            }
            let titles = self.titles.lock().unwrap().clone();
            Ok(Some(Push {
                remote: "origin".into(),
                branch: "work".into(),
                commits: titles
                    .into_iter()
                    .map(|title| {
                        PushedCommit::new(ObjectId::parse(&"ab".repeat(20)).unwrap(), &title)
                    })
                    .collect(),
                more: 2,
            }))
        })
    }

    fn base<'a>(
        &'a self,
        _: &'a RepositoryRoot,
        _: Option<&'a ComparedWith>,
    ) -> ChangesFuture<'a, BaseFacts> {
        not_asked()
    }

    fn tracked<'a>(
        &'a self,
        _: &'a RepositoryRoot,
        _: Option<&'a ObjectId>,
    ) -> ChangesFuture<'a, Tracked> {
        not_asked()
    }

    fn untracked<'a>(&'a self, _: &'a RepositoryRoot, _: usize) -> ChangesFuture<'a, Untracked> {
        not_asked()
    }

    fn worktree<'a>(
        &'a self,
        _: &'a RepositoryRoot,
        _: &'a RepoPath,
        _: u64,
    ) -> ChangesFuture<'a, WorktreeRead> {
        not_asked()
    }

    fn hash<'a>(
        &'a self,
        _: &'a RepositoryRoot,
        _: &'a RepoPath,
    ) -> ChangesFuture<'a, Option<ObjectId>> {
        not_asked()
    }

    fn blob<'a>(
        &'a self,
        _: &'a RepositoryRoot,
        _: &'a ObjectId,
        _: u64,
    ) -> ChangesFuture<'a, BlobRead> {
        not_asked()
    }
}

struct NoGuides;

impl GuideStore for NoGuides {
    fn guide<'a>(&'a self, _: &'a Path) -> StoreFuture<'a, Option<StoredGuide>> {
        Box::pin(async { Ok(None) })
    }

    fn put<'a>(&'a self, _: &'a Path, _: StoredGuide) -> StoreFuture<'a, ()> {
        Box::pin(async { Ok(()) })
    }

    fn forget_written_by<'a>(&'a self, _: &'a str) -> StoreFuture<'a, ()> {
        Box::pin(async { Ok(()) })
    }
}

#[derive(Default)]
struct Audit {
    fails: Mutex<bool>,
    stuck: Mutex<Option<Arc<Semaphore>>>,
    recorded: AtomicUsize,
}

impl ChangesAudit for Audit {
    fn record(&self, _: ChangesAuditRecord) -> ConversationFuture<'_, ()> {
        let fails = *self.fails.lock().unwrap();
        let stuck = self.stuck.lock().unwrap().clone();
        Box::pin(async move {
            if let Some(stuck) = stuck {
                stuck.acquire().await.unwrap().forget();
            }
            self.recorded.fetch_add(1, Ordering::SeqCst);
            match fails {
                true => Err(ConversationError::Audit),
                false => Ok(()),
            }
        })
    }
}

fn caller() -> ConversationCaller {
    ConversationCaller {
        organization_id: OrganizationId::new("org").unwrap(),
        principal_id: PrincipalId::new("person").unwrap(),
        surface_id: "phone".into(),
        action_id: Uuid::new_v4().to_string(),
        person: None,
    }
}

struct Waiting {
    service: ConversationService,
    chat: ConversationId,
    review: String,
    repository: Arc<Repository>,
    audit: Arc<Audit>,
    finish: Mutex<Option<oneshot::Sender<()>>>,
}

impl Waiting {
    async fn on(tool: &str, arguments: Value) -> Self {
        let (repository, audit) = (Arc::<Repository>::default(), Arc::<Audit>::default());
        *repository.titles.lock().unwrap() = vec!["Add the door".into()];
        let changes = ChangesService::new(
            repository.clone(),
            Arc::new(NoGuides),
            Arc::new(crate::changes_wire::SchemaGuideShape::new()),
        );
        let (mut service, provider, _, _) = fixture_with_wiring(
            ConversationLimits::default(),
            ConversationWiring {
                changes: Some(Arc::new(changes)),
                changes_audit: Some(audit.clone()),
                ..Default::default()
            },
        );
        let inner = Arc::get_mut(&mut service.inner).expect("nothing runs yet");
        inner.workspace = Some("/work".into());
        *provider.review_tool.lock().unwrap() = Some(tool.into());
        *provider.review_arguments.lock().unwrap() = Some(arguments.to_string());
        provider.request_permission.store(1, Ordering::SeqCst);
        let (finish, gate) = oneshot::channel();
        *provider.permission_gate.lock().unwrap() = Some(gate);
        let chat = ConversationId::new(&Uuid::new_v4().to_string()).unwrap();
        service
            .create(chat.clone(), caller(), RequestedConversation::default())
            .await
            .unwrap();
        let message = SubmittedMessage {
            text: "push it".into(),
            ..Default::default()
        };
        service
            .submit(
                chat.clone(),
                caller(),
                "push".into(),
                message,
                SubmissionMode::Queue,
            )
            .await
            .unwrap();
        let listed = async {
            loop {
                let view = service.read(chat.clone(), caller()).await.unwrap();
                if let Some(entry) = view.permissions.into_iter().next() {
                    break entry.review;
                }
                tokio::task::yield_now().await;
            }
        };
        let review = tokio::time::timeout(Duration::from_secs(5), listed)
            .await
            .unwrap();
        Self {
            service,
            chat,
            review,
            repository,
            audit,
            finish: Mutex::new(Some(finish)),
        }
    }

    async fn part(&self, offset: u64, most: usize) -> Result<(Vec<u8>, u64), ConversationError> {
        let (chat, review) = (self.chat.clone(), self.review.clone());
        self.service
            .permission_review(chat, caller(), review, offset, most)
            .await
    }

    async fn whole(&self) -> Value {
        serde_json::from_slice(&self.part(0, 32_768).await.unwrap().0).unwrap()
    }
}

#[tokio::test]
async fn spec_pushreview_005_the_review_says_what_a_push_would_send() {
    for (tool, command, forced) in [
        ("Bash", json!("git push origin work"), false),
        ("Bash", json!("git push --force origin work"), true),
        (
            "shell",
            json!(["bash", "-lc", "git push origin +work"]),
            true,
        ),
        ("shell", json!(["git", "push", "origin", "work"]), false),
        (
            "execute",
            json!(["bash", "-lc", "git push origin work"]),
            false,
        ),
    ] {
        let waiting = Waiting::on(tool, json!({ "command": command })).await;
        let shown = waiting.whole().await;
        assert_eq!(
            shown["push"],
            json!({
                "remote": "origin",
                "branch": "work",
                "commits": [{"id": "ab".repeat(20), "title": "Add the door"}],
                "more": 2,
                "forced": forced,
            }),
            "{command}"
        );
        assert_eq!(waiting.repository.asked.lock().unwrap().len(), 1);
    }
}

#[tokio::test]
async fn spec_pushreview_005_any_other_review_has_no_push() {
    for (tool, arguments) in [
        ("Bash", json!({"command": "git push && rm -rf /"})),
        ("Bash", json!({"command": ["bash", "-lc", "git push; ls"]})),
        ("Bash", json!({"command": "git status"})),
        ("write_file", json!({"command": "git push"})),
        ("mcp__elsewhere__run", json!({"command": "git push"})),
    ] {
        let waiting = Waiting::on(tool, arguments.clone()).await;
        assert_eq!(waiting.whole().await.get("push"), None, "{arguments}");
        assert!(waiting.repository.asked.lock().unwrap().is_empty());
    }
}

#[tokio::test]
async fn spec_pushreview_006_a_review_in_parts_tells_no_push() {
    let waiting = Waiting::on("Bash", json!({"command": "git push"})).await;
    let (mut read, total) = waiting.part(0, 40).await.unwrap();
    while (read.len() as u64) < total {
        let (part, same) = waiting.part(read.len() as u64, 40).await.unwrap();
        assert_eq!(same, total);
        read.extend(part);
    }
    let shown: Value = serde_json::from_slice(&read).unwrap();
    assert_eq!(shown.get("push"), None);
    assert!(waiting.repository.asked.lock().unwrap().is_empty());
    let without = waiting.part(0, total as usize).await.unwrap();
    assert_eq!(without, (read, total), "it would no longer fit");
    assert!(waiting.whole().await.get("push").is_some());
}

#[tokio::test]
async fn spec_pushreview_007_the_review_is_read_when_the_push_is_not() {
    let waiting = Waiting::on("Bash", json!({"command": "git push"})).await;
    *waiting.repository.fails.lock().unwrap() = true;
    let shown = waiting.whole().await;
    assert_eq!(shown.get("push"), None);
    assert_eq!(shown["toolName"], "Bash");
    *waiting.repository.fails.lock().unwrap() = false;
    *waiting.audit.fails.lock().unwrap() = true;
    assert_eq!(waiting.whole().await.get("push"), None);
}

#[tokio::test(start_paused = true)]
async fn spec_pushreview_007_a_slow_repository_is_read_once_at_a_time() {
    let waiting = Waiting::on("Bash", json!({"command": "git push"})).await;
    *waiting.repository.waits.lock().unwrap() = true;
    for _ in 0..2 {
        assert_eq!(waiting.whole().await.get("push"), None);
    }
    assert_eq!(waiting.repository.asked.lock().unwrap().len(), 1);
}

#[tokio::test(start_paused = true)]
async fn spec_pushreview_007_a_stuck_record_does_not_hold_the_review() {
    let waiting = Waiting::on("Bash", json!({"command": "git push"})).await;
    let stuck = Arc::new(Semaphore::new(0));
    *waiting.audit.stuck.lock().unwrap() = Some(stuck.clone());
    let began = tokio::time::Instant::now();
    assert_eq!(waiting.whole().await.get("push"), None);
    assert!(began.elapsed() < Duration::from_secs(4));
    assert_eq!(waiting.audit.recorded.load(Ordering::SeqCst), 0);
    stuck.add_permits(1);
    tokio::time::sleep(Duration::from_secs(1)).await;
    assert_eq!(waiting.audit.recorded.load(Ordering::SeqCst), 1);
    *waiting.audit.stuck.lock().unwrap() = None;
    assert!(waiting.whole().await.get("push").is_some());
}

#[tokio::test(start_paused = true)]
async fn spec_pushreview_007_a_review_that_ended_meanwhile_is_not_shown() {
    let waiting = Waiting::on("Bash", json!({"command": "git push"})).await;
    *waiting.repository.waits.lock().unwrap() = true;
    let ends = async {
        tokio::time::sleep(Duration::from_secs(1)).await;
        assert_eq!(waiting.repository.asked.lock().unwrap().len(), 1);
        let finish = waiting.finish.lock().unwrap().take();
        finish.unwrap().send(()).unwrap();
    };
    let (read, _) = tokio::join!(waiting.part(0, 32_768), ends);
    assert!(
        matches!(read, Err(ConversationError::Review(_))),
        "{read:?}"
    );
}

#[tokio::test]
async fn spec_pushreview_005_the_commands_own_folder_is_read() {
    for (named, read) in [
        (json!("/work"), Some("/work")),
        (json!("/work/inner"), Some("/work/inner")),
        (json!("inner"), Some("/work/inner")),
        (Value::Null, Some("/work")),
        (json!("inner/.."), Some("/work")),
        (json!("/other"), None),
        (json!("../other"), None),
        (json!(7), None),
    ] {
        let asked = json!({"command": "git push", "cwd": named});
        let waiting = Waiting::on("Bash", asked).await;
        assert_eq!(waiting.whole().await.get("push").is_some(), read.is_some());
        let opened = waiting.repository.opened.lock().unwrap();
        let read: Vec<PathBuf> = read.map(PathBuf::from).into_iter().collect();
        assert_eq!(*opened, read, "{named}");
    }
}
