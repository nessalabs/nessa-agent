use super::*;
use crate::conversation_test_support::{access_policy_ref, MemoryRepository, ObservedPolicy};
use crate::domain::ConversationDeletion;
use crate::domain::Creation;
use nessa_agent_domain::agent_execution::executions::{AgentSource, ExecutionId, GrantInitiator};
use nessa_agent_ports::agent_execution::permissions::ActionContext;
use nessa_agent_ports::agent_execution::sessions::{NoteDelivery, NoteId, NoteText};
use nessa_auth_ports::{domain::OrganizationId, domain::PrincipalId};
use nessa_session_view::domain::{ConversationApprovalMode, ConversationModelId};
use nessa_types::agents::AgentId;
use std::sync::Mutex;

struct Scripted(Mutex<Vec<String>>);
impl ShareGrants for Scripted {
    fn held_grant<'a>(
        &'a self,
        _: &'a ConversationId,
        receiver_id: &'a str,
    ) -> ConversationFuture<'a, Option<HeldGrant>> {
        self.0.lock().unwrap().push(receiver_id.to_owned());
        let held = |role| {
            Ok(Some(HeldGrant {
                principal_id: nessa_auth_ports::domain::PrincipalId::new("test-reader").unwrap(),
                person: None,
                capabilities: role,
                policy_revision: 9,
            }))
        };
        let answer = match receiver_id {
            "commenter" => held(Capabilities::comment()),
            "driver" => held(Capabilities::drive()),
            "reader" => held(Capabilities::read()),
            "unreadable" => Err(ConversationError::Unavailable),
            _ => Ok(None),
        };
        Box::pin(async move { answer })
    }
    fn change(
        &self,
        _: ShareGrantChange,
    ) -> ConversationFuture<'_, crate::application::ShareGrantReceipt> {
        unreachable!("a verdict changes no grant")
    }
    fn grants<'a>(&'a self, _: &'a ConversationId) -> ConversationFuture<'a, ShareGrantList> {
        unreachable!("a verdict lists no grants")
    }
    fn policy_at<'a>(
        &'a self,
        _: &'a ConversationId,
        _: &'a str,
        _: u64,
    ) -> ConversationFuture<'a, Option<crate::domain::ToolPolicy>> {
        unreachable!("a verdict reads no policy")
    }
    fn hold_revision<'a>(
        &'a self,
        _: &'a ConversationId,
        _: &'a str,
        _: u64,
    ) -> ConversationFuture<'a, RevisionHold> {
        unreachable!("a verdict holds no revision")
    }
}

fn note(id: &str, author: Initiator) -> NoteRecord {
    NoteRecord {
        id: NoteId::new(id).unwrap(),
        text: NoteText::new("x").unwrap(),
        delivery: NoteDelivery::NextTurn,
        actor: ActionContext::new("person", "phone", id).unwrap(),
        author,
        accepted_at_ms: 0,
        after_execution: None,
        retired: None,
        mark: None,
    }
}
fn by(receiver: &str, revision: u64) -> Initiator {
    Initiator::Grant(GrantInitiator::new(receiver, revision).unwrap())
}

fn conversation(deleted: bool) -> Conversation {
    let (organization, owner) = (
        OrganizationId::new("org").unwrap(),
        PrincipalId::new("owner").unwrap(),
    );
    let live = Conversation::new(
        ConversationId::new("00000000-0000-4000-8000-000000000001").unwrap(),
        Creation::new(
            nessa_auth_ports::domain::Owner::person(organization.clone(), owner.clone()),
            owner.clone(),
            "panel".into(),
            "create".into(),
            1,
        )
        .unwrap(),
        AgentId::CLAUDE,
        ConversationModelId::new("test-model").unwrap(),
        ConversationApprovalMode::Ask,
    );
    if !deleted {
        return live;
    }
    live.deleted(
        ConversationDeletion::new(organization, owner, "panel".into(), "delete".into(), 2).unwrap(),
    )
    .unwrap()
}

fn stored(conversation: Conversation) -> MemoryRepository {
    let repository = MemoryRepository::default();
    repository
        .records
        .lock()
        .unwrap()
        .insert(conversation.id().clone(), conversation);
    repository
}

fn id() -> ConversationId {
    conversation(false).id().clone()
}

fn ids(values: &[&str]) -> Vec<NoteId> {
    values.iter().map(|id| NoteId::new(*id).unwrap()).collect()
}

#[tokio::test]
async fn a_note_is_allowed_while_its_author_holds_comment_and_revoked_once_it_does_not() {
    let grants = Scripted(Mutex::new(Vec::new()));
    let notes = vec![
        note("owner", Initiator::Owner),
        note(
            "agent",
            Initiator::Agent(
                AgentSource::new(
                    "00000000-0000-4000-8000-000000000002",
                    ExecutionId::new("source-turn").unwrap(),
                )
                .unwrap(),
            ),
        ),
        note("comment", by("commenter", 1)),
        note("drive", by("driver", 1)),
        note("read", by("reader", 1)),
        note("gone", by("revoked", 1)),
        note("unknown", by("unreadable", 1)),
        note("comment-again", by("commenter", 2)),
    ];
    let candidates = note_candidates(
        access_policy_ref(),
        &stored(conversation(false)),
        &grants,
        &id(),
        &notes,
    )
    .await;
    assert_eq!(
        candidates.authorized,
        ids(&["owner", "agent", "comment", "drive", "comment-again"])
    );
    assert_eq!(candidates.revoked, ids(&["read", "gone"]));
    assert_eq!(
        grants.0.lock().unwrap().as_slice(),
        ["commenter", "driver", "reader", "revoked", "unreadable"]
    );
}

#[tokio::test]
async fn a_deleted_conversation_delivers_no_grants_note() {
    let grants = Scripted(Mutex::new(Vec::new()));
    let notes = vec![
        note("owner", Initiator::Owner),
        note("comment", by("commenter", 1)),
        note("drive", by("driver", 1)),
        note("unknown", by("unreadable", 1)),
    ];
    let candidates = note_candidates(
        access_policy_ref(),
        &stored(conversation(true)),
        &grants,
        &id(),
        &notes,
    )
    .await;
    assert_eq!(candidates.authorized, ids(&["owner"]));
    assert_eq!(candidates.revoked, ids(&["comment", "drive"]));
}

#[tokio::test]
async fn a_grants_note_waits_while_its_conversation_cannot_be_read() {
    let notes = vec![
        note("owner", Initiator::Owner),
        note("comment", by("commenter", 1)),
        note("read", by("reader", 1)),
    ];
    let unreadable = stored(conversation(false));
    let other = Conversation::new(
        ConversationId::new("00000000-0000-4000-8000-000000000002").unwrap(),
        Creation::new(
            nessa_auth_ports::domain::Owner::person(
                OrganizationId::new("org").unwrap(),
                PrincipalId::new("owner").unwrap(),
            ),
            PrincipalId::new("owner").unwrap(),
            "panel".into(),
            "create".into(),
            1,
        )
        .unwrap(),
        AgentId::CLAUDE,
        ConversationModelId::new("test-model").unwrap(),
        ConversationApprovalMode::Ask,
    );
    *unreadable.mode_loaded_reply.lock().unwrap() = Some(other);
    for (repository, case) in [
        (unreadable, "unreadable"),
        (MemoryRepository::default(), "missing"),
    ] {
        let grants = Scripted(Mutex::new(Vec::new()));
        let candidates =
            note_candidates(access_policy_ref(), &repository, &grants, &id(), &notes).await;
        assert_eq!(candidates.authorized, ids(&["owner"]), "{case}");
        assert!(candidates.revoked.is_empty(), "{case}");
        assert!(grants.0.lock().unwrap().is_empty(), "{case}: no grant read");
    }
}

#[tokio::test]
async fn a_grants_note_waits_while_the_policy_cannot_decide() {
    let policy = ObservedPolicy::default();
    policy.undecide();
    let grants = Scripted(Mutex::new(Vec::new()));
    let notes = vec![
        note("owner", Initiator::Owner),
        note("comment", by("commenter", 1)),
        note("read", by("reader", 1)),
    ];
    let candidates = note_candidates(
        &policy,
        &stored(conversation(false)),
        &grants,
        &id(),
        &notes,
    )
    .await;
    assert_eq!(candidates.authorized, ids(&["owner"]));
    assert!(candidates.revoked.is_empty());
    assert!(policy.asked() > 0);
}

#[tokio::test]
async fn paired_facts_are_unavailable_while_the_grant_store_fails() {
    let grants = Scripted(Mutex::new(Vec::new()));
    let repository = stored(conversation(false));
    assert_eq!(
        paired_facts(&repository, &grants, "unreadable", &id())
            .await
            .map(|(_, held)| held),
        Err(PairedRefusal::Unavailable)
    );
    let (found, held) = paired_facts(&repository, &grants, "commenter", &id())
        .await
        .unwrap();
    assert_eq!(found.id(), &id());
    assert_eq!(
        held.map(|held| held.capabilities),
        Some(Capabilities::comment())
    );
    assert_eq!(
        paired_facts(&MemoryRepository::default(), &grants, "commenter", &id())
            .await
            .map(|(_, held)| held),
        Err(PairedRefusal::NotFound)
    );
}
