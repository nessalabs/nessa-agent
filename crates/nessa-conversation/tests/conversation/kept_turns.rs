use super::*;
use crate::application::{
    ChangesAudit, ChangesAuditRecord, ChangesFailure, ChatPartsWiring, ConversationChanges,
    ConversationFuture, ConversationLimits, ConversationWiring, RequestedConversation,
    SubmissionMode, SubmittedMessage,
};
use crate::conversation_test_support::{fixture_with_wiring, ProviderFactory};
use nessa_agent_domain::agent_execution::tools::{
    FileLocation, FilePath, ToolCallId, ToolCallUpdate, ToolStatus,
};
use nessa_agent_ports::agent_execution::executions::ExecutionUpdate;
use nessa_auth_ports::domain::{OrganizationId, PrincipalId};
use nessa_changes::application::{ChangesRead, ChangesService, ReadyChange, TurnChanges};
use nessa_changes::domain::KeptTurn;
use nessa_changes::plain_guides::{NoGuides, PlainGuides};
use nessa_changes_git::GitRepositoryReader;
use std::path::Path;
use std::process::Command;
use std::time::Duration;
use tempfile::TempDir;
use tokio::sync::oneshot;
use uuid::Uuid;

struct Audit;

impl ChangesAudit for Audit {
    fn record(&self, _: ChangesAuditRecord) -> ConversationFuture<'_, ()> {
        Box::pin(async { Ok(()) })
    }
}

fn caller(principal: &str) -> ConversationCaller {
    ConversationCaller {
        organization_id: OrganizationId::new("org").unwrap(),
        principal_id: PrincipalId::new(principal).unwrap(),
        surface_id: "desktop".into(),
        action_id: Uuid::new_v4().to_string(),
        person: None,
    }
}

fn git(dir: &Path, args: &[&str]) -> String {
    let ran = Command::new("git").current_dir(dir).args(args).output();
    let ran = ran.unwrap();
    assert!(ran.status.success(), "git {args:?}");
    String::from_utf8(ran.stdout).unwrap()
}

struct Shared {
    dir: TempDir,
    service: ConversationService,
    provider: Arc<ProviderFactory>,
}

struct Working {
    chat: ConversationId,
    turn: String,
    by: ConversationCaller,
    finish: oneshot::Sender<()>,
}

fn shared_folder() -> Shared {
    let dir = TempDir::new().unwrap();
    git(dir.path(), &["init", "-q"]);
    std::fs::write(dir.path().join("a.txt"), "one\n").unwrap();
    let reader = Arc::new(GitRepositoryReader::new("git"));
    let (guides, shape) = (Arc::new(NoGuides), Arc::new(PlainGuides));
    let changes = ChangesService::new(reader.clone(), guides, shape);
    let wiring = ConversationWiring {
        chat_parts: Some(ChatPartsWiring::disabled()),
        changes: Some(Arc::new(changes)),
        changes_audit: Some(Arc::new(Audit)),
        turns: Some(TurnChanges::new(reader.clone(), reader)),
        ..Default::default()
    };
    let (mut service, provider, _, _) = fixture_with_wiring(ConversationLimits::default(), wiring);
    let inner = Arc::get_mut(&mut service.inner).expect("nothing runs yet");
    inner.workspace = Some(dir.path().to_string_lossy().into_owned());
    Shared {
        dir,
        service,
        provider,
    }
}

impl Shared {
    async fn starts(&self, principal: &str) -> Working {
        let chat = ConversationId::new(&Uuid::new_v4().to_string()).unwrap();
        let (by, wanted) = (caller(principal), RequestedConversation::default());
        let made = self.service.create(chat.clone(), by.clone(), wanted);
        made.await.unwrap();
        let (finish, gate) = oneshot::channel();
        *self.provider.execution_gate.lock().unwrap() = Some(gate);
        let turn = Uuid::new_v4().to_string();
        let message = SubmittedMessage {
            text: "change it".into(),
            ..Default::default()
        };
        let sent = self.service.submit(
            chat.clone(),
            by.clone(),
            turn.clone(),
            message,
            SubmissionMode::Queue,
        );
        sent.await.unwrap();
        let begins = self.provider.execution_started.notified();
        let begins = tokio::time::timeout(Duration::from_secs(10), begins);
        begins.await.unwrap();
        Working {
            chat,
            turn,
            by,
            finish,
        }
    }

    fn writes(&self, path: &str) {
        std::fs::write(self.dir.path().join(path), "changed\n").unwrap();
    }

    fn reports(&self, path: &str) {
        let at = FileLocation::new(FilePath::new(path).unwrap(), None);
        let update = ToolCallUpdate::new(
            ToolCallId::new("edit").unwrap(),
            None,
            Some(ToolKind::Edit),
            Some(ToolStatus::Completed),
            Some(vec![at]),
            None,
        );
        let mut updates = self.provider.execution_updates.lock().unwrap();
        updates.push(ExecutionUpdate::Tool(update));
    }

    async fn ends(&self, working: Working) -> Ended {
        working.finish.send(()).unwrap();
        let ended = async {
            loop {
                let (by, chat) = (&working.by, &working.chat);
                let turns = self.service.list_kept_turns(by, chat).await.unwrap();
                if let Some(turn) = turns.turns.into_iter().next() {
                    break turn;
                }
                tokio::time::sleep(Duration::from_millis(5)).await;
            }
        };
        let kept = tokio::time::timeout(Duration::from_secs(10), ended).await;
        Ended {
            kept: kept.unwrap(),
            chat: working.chat,
            by: working.by,
            turn: ExecutionId::new(working.turn).unwrap(),
        }
    }

    async fn read(&self, ended: &Ended) -> Arc<ReadyChange> {
        let read = self
            .service
            .read_turn_changes(&ended.by, &ended.chat, &ended.turn);
        match read.await.unwrap() {
            ConversationChanges::Read(ChangesRead::Ready(ready)) => ready,
            other => panic!("{other:?}"),
        }
    }

    async fn others(&self, ended: &Ended) -> Vec<(String, Option<String>)> {
        let facts = self.read(ended).await.turn.clone().unwrap();
        let others = facts.others.into_iter();
        others
            .map(|other| (other.path.to_string(), other.chat))
            .collect()
    }
}

struct Ended {
    chat: ConversationId,
    by: ConversationCaller,
    turn: ExecutionId,
    kept: KeptTurn,
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_turnkeep_005_turns_are_listed() {
    let shared = shared_folder();
    let working = shared.starts("person").await;
    shared.writes("a.txt");
    shared.writes("b.txt");
    shared.reports("a.txt");
    let ended = shared.ends(working).await;
    assert_eq!(ended.kept.execution, ended.turn.as_str());
    let counts = ended.kept.kept.as_ref().unwrap().counts;
    assert_eq!(
        (counts.files, counts.additions, counts.deletions),
        (1, 1, 1)
    );
    assert_eq!(shared.others(&ended).await, [("b.txt".to_owned(), None)]);
    let listing = &shared.read(&ended).await.listing;
    assert_eq!(listing.files()[0].path.as_str(), "a.txt");
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_turnkeep_005_only_the_owner_reads() {
    let shared = shared_folder();
    let working = shared.starts("person").await;
    let ended = shared.ends(working).await;
    let (stranger, service) = (caller("stranger"), &shared.service);
    let listed = service.list_kept_turns(&stranger, &ended.chat).await;
    assert_eq!(listed, Err(ChangesFailure::NotFound));
    let read = service.read_turn_changes(&stranger, &ended.chat, &ended.turn);
    assert_eq!(read.await, Err(ChangesFailure::NotFound));
}

async fn beside(other: &str) -> (Option<String>, String) {
    let shared = shared_folder();
    let mine = shared.starts("person").await;
    let theirs = shared.starts(other).await;
    shared.writes("a.txt");
    shared.reports("a.txt");
    let theirs = shared.ends(theirs).await;
    let mine = shared.ends(mine).await;
    let others = shared.others(&mine).await;
    assert_eq!(others[0].0, "a.txt");
    (others[0].1.clone(), theirs.chat.to_string())
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_turnkeep_004_the_other_chat_is_named() {
    let (named, theirs) = beside("person").await;
    assert_eq!(named, Some(theirs));
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_turnkeep_004_a_name_only_its_owner_sees() {
    let (named, _) = beside("somebody-else").await;
    assert_eq!(named, None);
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_turnkeep_006_deleting_removes_them() {
    let shared = shared_folder();
    let working = shared.starts("person").await;
    let ended = shared.ends(working).await;
    let refs = || git(shared.dir.path(), &["for-each-ref", "refs/nessa"]);
    assert!(refs().contains(&ended.chat.to_string()));
    let (chat, by) = (ended.chat.clone(), ended.by.clone());
    assert!(shared.service.delete(chat, by).await.unwrap());
    assert_eq!(refs(), "");
}
