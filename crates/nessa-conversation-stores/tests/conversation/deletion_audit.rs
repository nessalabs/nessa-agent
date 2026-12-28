use super::*;
use crate::domain::ProviderSessionErasure;
use nessa_agent_domain::agent_execution::sessions::ExecutionSessionId;
use nessa_auth_ports::{domain::OrganizationId, domain::PrincipalId};
use nessa_conversation_core::ConversationId;
use std::sync::atomic::{AtomicU64, Ordering};

struct ManualClock(AtomicU64);
impl Clock for ManualClock {
    fn unix_milliseconds(&self) -> u64 {
        self.0.load(Ordering::SeqCst)
    }
}
fn audit_at(
    directory: PathBuf,
    now_ms: u64,
) -> (DurableConversationDeletionAudit, Arc<ManualClock>) {
    let clock = Arc::new(ManualClock(AtomicU64::new(now_ms)));
    (
        DurableConversationDeletionAudit::new(directory, clock.clone()).unwrap(),
        clock,
    )
}

fn deletion() -> ConversationDeletionAuditRecord {
    ConversationDeletionAuditRecord {
        conversation_id: ConversationId::new("00000000-0000-4000-8000-000000000001").unwrap(),
        owner: nessa_auth_ports::domain::Owner::person(
            OrganizationId::new("org").unwrap(),
            PrincipalId::new("owner").unwrap(),
        ),
        before: ConversationOwnershipState::Owned,
        after: ConversationOwnershipState::Deleted,
        cause: ConversationDeletionCause::CallerRequested,
        initiator_principal_id: PrincipalId::new("owner").unwrap(),
        initiator_surface_id: "phone".into(),
        correlation_id: "delete-1".into(),
        provider_session_id: Some(ExecutionSessionId::new("provider-session").unwrap()),
        provider_erasure: ProviderSessionErasure::Archived,
        requested_at_ms: 100,
    }
}

#[tokio::test]
async fn a_deletion_is_recorded_once_with_who_deleted_it_and_the_provider_session() {
    let root = tempfile::tempdir().unwrap();
    let directory = root.path().join("deletion");
    let (audit, _) = audit_at(directory.clone(), 110);
    audit.record(deletion()).await.unwrap();

    let path = directory.join("conversation-deleted-00000000-0000-4000-8000-000000000001.json");
    let stored: serde_json::Value = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
    assert_eq!(
        stored,
        json!({
            "recordId": "conversation-deleted-00000000-0000-4000-8000-000000000001",
            "kind": "conversation_deleted",
            "target": {
                "conversationId": "00000000-0000-4000-8000-000000000001",
                "organizationId": "org",
                "owner": {"kind": "person", "id": "owner"},
            },
            "transition": {"before": "owned", "after": "deleted"},
            "cause": "caller_requested",
            "initiator": {"principalId": "owner", "surfaceId": "phone"},
            "correlationId": "delete-1",
            "providerSessionId": "provider-session",
            "providerErasure": "archived",
            "requestedAtMs": 100,
            "observedAtMs": 110,
        })
    );
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        assert_eq!(
            std::fs::metadata(&path).unwrap().permissions().mode() & 0o777,
            0o600
        );
    }
    let mut quiet = deletion();
    quiet.conversation_id = ConversationId::new("00000000-0000-4000-8000-000000000002").unwrap();
    quiet.provider_session_id = None;
    quiet.provider_erasure = ProviderSessionErasure::NoProviderSession;
    audit.record(quiet).await.unwrap();
    let stored: serde_json::Value = serde_json::from_slice(
        &std::fs::read(
            directory.join("conversation-deleted-00000000-0000-4000-8000-000000000002.json"),
        )
        .unwrap(),
    )
    .unwrap();
    assert_eq!(stored["providerSessionId"], serde_json::Value::Null);
    assert_eq!(stored["providerErasure"], "no_provider_session");
    for (erasure, written) in [
        (ProviderSessionErasure::Deleted, "deleted"),
        (ProviderSessionErasure::Acknowledged, "acknowledged"),
        (ProviderSessionErasure::NotListed, "not_listed"),
        (ProviderSessionErasure::NotSupported, "not_supported"),
        (ProviderSessionErasure::NoHandler, "no_handler"),
    ] {
        let mut record = deletion();
        record.conversation_id = ConversationId::new(&uuid::Uuid::new_v4().to_string()).unwrap();
        record.provider_erasure = erasure;
        let path = directory.join(format!(
            "conversation-deleted-{}.json",
            record.conversation_id
        ));
        audit.record(record).await.unwrap();
        let stored: serde_json::Value =
            serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
        assert_eq!(stored["providerErasure"], written);
    }
}

#[tokio::test]
async fn a_repeated_deletion_is_acknowledged_and_a_contradicting_one_fails_closed() {
    let root = tempfile::tempdir().unwrap();
    let directory = root.path().join("deletion");
    let (audit, clock) = audit_at(directory.clone(), 110);
    audit.record(deletion()).await.unwrap();
    let path = directory.join("conversation-deleted-00000000-0000-4000-8000-000000000001.json");
    let original = std::fs::read(&path).unwrap();

    clock.0.store(120, Ordering::SeqCst);
    audit.record(deletion()).await.unwrap();
    assert_eq!(std::fs::read(&path).unwrap(), original);
    assert_eq!(std::fs::read_dir(&directory).unwrap().count(), 1);

    let contradictions: [fn(&mut ConversationDeletionAuditRecord); 6] = [
        |record| record.correlation_id = "delete-2".into(),
        |record| record.initiator_surface_id = "panel".into(),
        |record| record.provider_session_id = None,
        |record| record.provider_erasure = ProviderSessionErasure::Deleted,
        |record| record.requested_at_ms = 101,
        |record| {
            record.owner = nessa_auth_ports::domain::Owner::person(
                record.owner.organization().clone(),
                PrincipalId::new("someone").unwrap(),
            )
        },
    ];
    for contradict in contradictions {
        let mut record = deletion();
        contradict(&mut record);
        assert!(matches!(
            audit.record(record).await,
            Err(ConversationError::Audit)
        ));
        assert_eq!(std::fs::read(&path).unwrap(), original);
    }
}

#[tokio::test]
async fn a_deletion_record_that_cannot_be_read_or_written_is_a_visible_failure() {
    let root = tempfile::tempdir().unwrap();
    let directory = root.path().join("deletion");
    let (audit, _) = audit_at(directory.clone(), 1);
    let path = directory.join("conversation-deleted-00000000-0000-4000-8000-000000000001.json");
    std::fs::write(&path, b"{").unwrap();
    assert!(matches!(
        audit.record(deletion()).await,
        Err(ConversationError::Audit)
    ));
    assert_eq!(std::fs::read(&path).unwrap(), b"{");
    std::fs::remove_dir_all(&directory).unwrap();
    let mut other = deletion();
    other.conversation_id = ConversationId::new("00000000-0000-4000-8000-000000000003").unwrap();
    assert!(matches!(
        audit.record(other).await,
        Err(ConversationError::Audit)
    ));
}

#[tokio::test]
async fn spec_devrun_010_a_deletion_is_told_once_and_not_when_its_record_contradicts() {
    let root = tempfile::tempdir().unwrap();
    let (audit, _) = audit_at(root.path().join("deletion"), 110);
    let mut other = deletion();
    other.correlation_id = "delete-2".into();

    let told = nessa_telemetry::testing::told_lines_in(async {
        audit.record(deletion()).await.unwrap();
        audit.record(deletion()).await.unwrap();
        audit.record(other).await.unwrap_err();
    })
    .await;

    assert_eq!(
        told,
        ["conversation.deleted conversation=00000000-0000-4000-8000-000000000001 agentSession=archived request=delete-1"]
    );
}
