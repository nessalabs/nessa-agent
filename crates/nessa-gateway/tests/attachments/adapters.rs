use super::*;
use crate::conversation::domain::Creation;
use crate::{
    conversation::{
        application::{
            AccessAction, AccessAsk, AccessDecision, AccessDenial, AttachmentRelease,
            AttachmentReleaseCause, ConversationAccessPolicyEvaluator, ConversationAttachments,
            ConversationError, ConversationRepository,
        },
        domain::{Conversation, ConversationDeletion},
    },
    conversation_test_support::MemoryRepository,
};
use nessa_agent_domain::{
    agent_execution::prompts::ImageReference, common::value_objects::ImageMediaType,
};
use nessa_agent_ports::agent_execution::providers::{UserImageError, UserImageSource};
use nessa_attachments::application::{
    AttachmentLimits, AttachmentStore, ConversationOwnership, Ownership, OwnershipUnavailable,
};
use nessa_attachments::infrastructure::StoredUserImages;
use nessa_attachments::test_support::{
    conversation, digest_of, organization, principal, Fixture, StubNormalizer, CONVERSATION,
    OTHER_CONVERSATION,
};
use nessa_session_view::domain::{ConversationApprovalMode, ConversationModelId};
use nessa_types::agents::AgentId;
use std::sync::{atomic::Ordering, Arc};

fn image(bytes: &[u8], media_type: ImageMediaType) -> ImageReference {
    ImageReference::new(digest_of(bytes), media_type, bytes.len() as u64).unwrap()
}
fn release(conversation_id: &str) -> AttachmentRelease {
    AttachmentRelease {
        organization_id: organization("org"),
        conversation_id: conversation(conversation_id),
        cause: AttachmentReleaseCause::ConversationClosed,
        initiator_principal_id: principal("owner"),
        initiator_surface_id: "panel".into(),
        correlation_id: "close-1".into(),
    }
}

#[tokio::test]
async fn a_conversation_holds_the_normalized_image_and_only_in_the_shape_it_was_kept() {
    let fixture = Fixture::with_normalizer(
        AttachmentLimits::default(),
        StubNormalizer::producing(b"kept", "image/jpeg"),
    );
    fixture.upload(CONVERSATION, b"sent", "image/png").await;
    let holds = ConversationHolds::new(fixture.service.clone(), fixture.reads());
    let asks = |conversation_id: &'static str, image: ImageReference| {
        let holds = &holds;
        async move {
            holds
                .holds(&organization("org"), &conversation(conversation_id), &image)
                .await
                .unwrap()
        }
    };
    assert!(asks(CONVERSATION, image(b"kept", ImageMediaType::Jpeg)).await);
    assert!(!asks(CONVERSATION, image(b"kept", ImageMediaType::Png)).await);
    assert!(!asks(CONVERSATION, image(b"sent", ImageMediaType::Png)).await);
    assert!(!asks(OTHER_CONVERSATION, image(b"kept", ImageMediaType::Jpeg)).await);

    fixture.store.unavailable.store(true, Ordering::SeqCst);
    assert!(matches!(
        holds
            .holds(
                &organization("org"),
                &conversation(CONVERSATION),
                &image(b"kept", ImageMediaType::Jpeg)
            )
            .await,
        Err(ConversationError::Unavailable)
    ));
}

#[tokio::test]
async fn a_close_releases_through_the_service_and_reports_what_did_not_complete() {
    let fixture = Fixture::new(AttachmentLimits::default());
    fixture.upload(CONVERSATION, b"first", "text/plain").await;
    let holds = ConversationHolds::new(fixture.service.clone(), fixture.reads());
    assert!(holds.release(release(CONVERSATION)).await.is_ok());
    assert!(fixture.store.held().is_empty());

    fixture.upload(CONVERSATION, b"second", "text/plain").await;
    fixture.audit.refusing.store(true, Ordering::SeqCst);
    assert!(matches!(
        holds.release(release(CONVERSATION)).await,
        Err(ConversationError::AttachmentCleanup {
            storage_failures: 0,
            audit_failures: 2
        })
    ));
    assert!(fixture.store.held().is_empty());

    for refusing in [false, true] {
        fixture.audit.refusing.store(false, Ordering::SeqCst);
        let stuck = format!("stuck {refusing}").into_bytes();
        fixture.upload(CONVERSATION, &stuck, "text/plain").await;
        fixture.upload(CONVERSATION, b"free", "text/plain").await;
        fixture.store.stick(digest_of(&stuck));
        fixture.audit.refusing.store(refusing, Ordering::SeqCst);
        let (expected_storage_failures, expected_audit_failures) =
            if refusing { (2, 2) } else { (1, 0) };
        assert!(matches!(
            holds.release(release(CONVERSATION)).await,
            Err(ConversationError::AttachmentCleanup {
                storage_failures,
                audit_failures
            }) if storage_failures == expected_storage_failures
                && audit_failures == expected_audit_failures
        ));
        assert!(fixture
            .store
            .held()
            .iter()
            .all(|hold| hold.stored().size() != 4));
        assert!(fixture
            .store
            .held()
            .iter()
            .any(|hold| hold.stored().digest() == digest_of(&stuck)));
    }
}

#[tokio::test]
async fn ownership_is_the_conversation_contexts_own_rule_read_without_opening_anything() {
    for action in [AccessAction::Act, AccessAction::ArtifactRead] {
        ownership_by_its_access_policy(action).await;
    }
}

async fn ownership_by_its_access_policy(action: AccessAction) {
    let repository = Arc::new(MemoryRepository::default());
    repository
        .create(Conversation::new(
            conversation(CONVERSATION),
            Creation::new(
                nessa_auth::domain::Owner::person(organization("org"), principal("owner")),
                principal("owner"),
                "panel".into(),
                "create".into(),
                1,
            )
            .unwrap(),
            AgentId::CLAUDE,
            ConversationModelId::new("test-model").unwrap(),
            ConversationApprovalMode::Ask,
        ))
        .await
        .unwrap();
    let ownership = RepositoryOwnership::new(
        repository.clone(),
        crate::conversation_test_support::access_policy(),
        action,
    );
    let owns = |organization_id: &'static str, principal_id: &'static str, id: &'static str| {
        let ownership = &ownership;
        async move {
            ownership
                .owns(
                    &organization(organization_id),
                    &principal(principal_id),
                    &conversation(id),
                )
                .await
        }
    };
    assert_eq!(
        owns("org", "owner", CONVERSATION).await,
        Ok(Ownership::Owned(Some(
            nessa_attachments::domain::ImageModel::new(AgentId::CLAUDE, "test-model")
        )))
    );
    assert_eq!(
        owns("org", "other", CONVERSATION).await,
        Ok(Ownership::NotFound)
    );
    assert_eq!(
        owns("other", "owner", CONVERSATION).await,
        Ok(Ownership::NotFound)
    );
    assert_eq!(
        owns("org", "owner", OTHER_CONVERSATION).await,
        Ok(Ownership::NotFound)
    );
    repository
        .record_deletion(
            &conversation(CONVERSATION),
            ConversationDeletion::new(
                organization("org"),
                principal("owner"),
                "panel".into(),
                "delete".into(),
                2,
            )
            .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(
        owns("org", "owner", CONVERSATION).await,
        Ok(Ownership::Deleted)
    );
    assert_eq!(
        owns("org", "other", CONVERSATION).await,
        Ok(Ownership::NotFound)
    );
}

#[tokio::test]
async fn ownership_the_policy_cannot_decide_is_unavailable() {
    struct Undecided;
    impl ConversationAccessPolicyEvaluator for Undecided {
        fn evaluate(&self, _: &AccessAsk<'_>) -> AccessDecision {
            AccessDecision::Deny(AccessDenial::Unavailable)
        }
    }
    let repository = Arc::new(MemoryRepository::default());
    repository
        .create(Conversation::new(
            conversation(CONVERSATION),
            Creation::new(
                nessa_auth::domain::Owner::person(organization("org"), principal("owner")),
                principal("owner"),
                "panel".into(),
                "create".into(),
                1,
            )
            .unwrap(),
            AgentId::CLAUDE,
            ConversationModelId::new("test-model").unwrap(),
            ConversationApprovalMode::Ask,
        ))
        .await
        .unwrap();
    let ownership = RepositoryOwnership::new(repository, Arc::new(Undecided), AccessAction::Act);
    assert_eq!(
        ownership
            .owns(
                &organization("org"),
                &principal("owner"),
                &conversation(CONVERSATION)
            )
            .await,
        Err(OwnershipUnavailable)
    );
}

#[tokio::test]
async fn image_bytes_are_missing_unavailable_or_the_bytes_and_never_more_than_asked() {
    let fixture = Fixture::with_normalizer(
        AttachmentLimits::default(),
        StubNormalizer::producing(b"kept image", "image/png"),
    );
    fixture.upload(CONVERSATION, b"sent", "image/png").await;
    let store: Arc<dyn AttachmentStore> = fixture.store.clone();
    let images = StoredUserImages::new(store);

    assert_eq!(
        images
            .read(image(b"kept image", ImageMediaType::Png))
            .await
            .unwrap(),
        b"kept image"
    );
    assert_eq!(
        images.read(image(b"sent", ImageMediaType::Png)).await,
        Err(UserImageError::Missing)
    );
    let short = ImageReference::new(digest_of(b"kept image"), ImageMediaType::Png, 4).unwrap();
    assert_eq!(images.read(short).await.unwrap(), b"kept ");

    fixture.store.unavailable.store(true, Ordering::SeqCst);
    assert_eq!(
        images.read(image(b"kept image", ImageMediaType::Png)).await,
        Err(UserImageError::Unavailable)
    );
}

#[tokio::test]
async fn a_release_in_nobodys_name_is_refused_as_invalid_and_lets_go_of_nothing() {
    let fixture = Fixture::new(AttachmentLimits::default());
    fixture.upload(CONVERSATION, b"first", "text/plain").await;
    let holds = ConversationHolds::new(fixture.service.clone(), fixture.reads());
    let mut nobody = release(CONVERSATION);
    nobody.initiator_surface_id = " ".into();
    assert!(matches!(
        holds.release(nobody).await,
        Err(ConversationError::InvalidInput)
    ));
    assert_eq!(fixture.store.held().len(), 1);
}

#[tokio::test]
async fn a_held_file_reads_back_for_a_fetch_only_as_its_owner_and_while_held() {
    use crate::conversation::application::{HeldRange, HeldRangeError};
    use nessa_agent_domain::common::value_objects::MediaType as Declared;
    use nessa_agent_ports::agent_execution::sessions::PublishedFile;
    use nessa_attachments::application::HeldReads;
    let fixture = Fixture::new(AttachmentLimits::default());
    let bytes: Vec<u8> = (0..HeldReads::MAX_RANGE_BYTES * 2 + 5)
        .map(|i| (i % 7) as u8)
        .collect();
    fixture
        .held
        .hold("org", CONVERSATION, &bytes, "application/octet-stream");
    let holds = ConversationHolds::new(fixture.service.clone(), fixture.reads());
    let range = |principal: &str, media_type: &str, offset: u64, max_bytes: usize| HeldRange {
        organization_id: organization("org"),
        principal_id: principal.into(),
        conversation_id: conversation(CONVERSATION),
        file: PublishedFile::new(
            digest_of(&bytes),
            Declared::parse(media_type).unwrap(),
            bytes.len() as u64,
        )
        .unwrap(),
        offset,
        max_bytes,
    };
    let first = holds
        .read_held(range("owner", "application/octet-stream", 0, usize::MAX))
        .await
        .unwrap();
    assert_eq!(first, bytes[..HeldReads::MAX_RANGE_BYTES]);
    let last = holds
        .read_held(range(
            "owner",
            "application/octet-stream",
            (HeldReads::MAX_RANGE_BYTES * 2) as u64,
            10,
        ))
        .await
        .unwrap();
    assert_eq!(last, bytes[HeldReads::MAX_RANGE_BYTES * 2..]);
    for refused in [
        range("stranger", "application/octet-stream", 0, 10),
        range("owner", "image/png", 0, 10),
    ] {
        assert_eq!(holds.read_held(refused).await, Err(HeldRangeError::NotHeld));
    }
    fixture.held.release_all();
    assert_eq!(
        holds
            .read_held(range("owner", "application/octet-stream", 0, 10))
            .await,
        Err(HeldRangeError::NotHeld)
    );
}
