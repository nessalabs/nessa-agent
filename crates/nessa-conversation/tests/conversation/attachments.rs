//! Messages that refer to images, through the real SDK Agent: what is refused
//! before acceptance, what a view echoes, and what closing lets go of.
use super::{
    AttachmentReleaseCause, ConversationCaller, ConversationDependencies, ConversationError,
    ConversationLimits, ConversationRepository, ConversationService, ProviderSessionErasers,
    SubmissionMode, SubmittedImage, SubmittedMessage,
};
use crate::attachments::ConversationHolds;
use crate::domain::Creation;
use crate::{
    conversation_test_support::{
        image_fixture, image_fixture_with_model, only, AcceptingCreationAudit,
        AcceptingDeletionAudit, MemoryAttachments, MemoryRepository, MemorySummaries, Provider,
        ProviderFactory, RecordingFileLinkAudit, RecordingTurnOriginAudit, TestClock, Unlisted,
        DELETION_BUDGETS,
    },
    domain::Conversation,
};
use nessa_attachments::test_support::{
    begin_request, caller as attachment_caller, Fixture, CONVERSATION,
};
use nessa_attachments::{
    application::{
        AttachmentDependencies, AttachmentLimits, AttachmentService, BeginError, BeginOutcome,
    },
    infrastructure::ModelImageNormalizer,
};
use nessa_auth::domain::{OrganizationId, PrincipalId};
use nessa_protocol::conversation::domain::{ConversationApprovalMode, ConversationModelId};
use nessa_protocol::conversation::view::{ConversationAttachment, ConversationMessageStatus};
use nessa_protocol::{agents::AgentId, conversation::domain::ConversationId};
use nessa_sdk::domain::model_metadata::value_objects::ImageInputLimits;
use nessa_sdk::{
    application::agent_execution::{
        agents::AgentError,
        sessions::{
            CommittedCompleteness, CommittedFreshness, CommittedSession, CommittedStatus,
            SessionStorage, SessionStorageLease, StorageFuture,
        },
    },
    domain::{
        agent_execution::{prompts::ImageReference, sessions::SessionId},
        common::value_objects::{ImageMediaType, Sha256Digest},
    },
    infrastructure::session_storage::InMemoryStorage,
};
use std::sync::{atomic::Ordering, Arc};
use tokio::sync::oneshot;

fn new_id() -> ConversationId {
    ConversationId::new(&uuid::Uuid::new_v4().to_string()).unwrap()
}
fn caller(surface: &str, action: &str) -> ConversationCaller {
    ConversationCaller {
        organization_id: OrganizationId::new("org").unwrap(),
        principal_id: PrincipalId::new("person").unwrap(),
        surface_id: surface.into(),
        action_id: action.into(),
        person: None,
    }
}
fn image(byte: u8) -> ImageReference {
    ImageReference::new(
        Sha256Digest::from_bytes([byte; 32]),
        ImageMediaType::Png,
        1024,
    )
    .unwrap()
}
fn submitted(image: &ImageReference) -> SubmittedImage {
    SubmittedImage {
        digest: image.digest().to_string(),
        media_type: image.media_type().as_str().into(),
        size: image.size(),
    }
}
fn echoed(image: &ImageReference) -> ConversationAttachment {
    nessa_projection::ViewOf::view_of(image)
}
/// A conversation whose agent takes images and which holds `held`.
async fn conversation_holding(
    held: &[ImageReference],
) -> (
    ConversationService,
    Arc<ProviderFactory>,
    Arc<MemoryAttachments>,
    ConversationId,
) {
    let attachments = Arc::new(MemoryAttachments::default());
    let (service, provider, _, _) = image_fixture(true, Some(attachments.clone()));
    let id = new_id();
    service
        .create(
            id.clone(),
            caller("panel", "create"),
            crate::application::RequestedConversation::default(),
        )
        .await
        .unwrap();
    for image in held {
        attachments.held.lock().unwrap().push((
            OrganizationId::new("org").unwrap(),
            id.clone(),
            *image,
        ));
    }
    (service, provider, attachments, id)
}
async fn send(
    service: &ConversationService,
    id: &ConversationId,
    execution: &str,
    text: &str,
    images: &[ImageReference],
) -> Result<(), ConversationError> {
    service
        .submit(
            id.clone(),
            caller("panel", execution),
            execution.into(),
            SubmittedMessage {
                returns_ask: false,
                follow_up_of: None,
                expected_ask_id: None,
                expected_selection: None,
                sent_from: None,
                voice_grant_id: None,
                uploads: Vec::new(),
                text: text.into(),
                images: images.iter().map(submitted).collect(),
                files: Vec::new(),
                artifact: None,
            },
            SubmissionMode::Queue,
        )
        .await
        .map(|_| ())
}
async fn completed(service: &ConversationService, id: &ConversationId, count: usize) {
    tokio::time::timeout(std::time::Duration::from_secs(3), async {
        loop {
            let view = service
                .read(id.clone(), caller("panel", "read"))
                .await
                .unwrap();
            if view
                .messages
                .iter()
                .filter(|message| message.status == ConversationMessageStatus::Completed)
                .count()
                == count
            {
                break;
            }
            tokio::task::yield_now().await;
        }
    })
    .await
    .unwrap();
}

#[tokio::test]
async fn an_image_is_refused_when_the_agent_or_the_gateway_takes_none() {
    let attachments = Arc::new(MemoryAttachments::default());
    // An agent that did not agree to images, and a gateway that keeps no uploads.
    for (image_input, port) in [(false, Some(attachments.clone() as Arc<_>)), (true, None)] {
        let (service, provider, _, _) = image_fixture(image_input, port);
        let id = new_id();
        service
            .create(
                id.clone(),
                caller("panel", "create"),
                crate::application::RequestedConversation::default(),
            )
            .await
            .unwrap();
        attachments.held.lock().unwrap().push((
            OrganizationId::new("org").unwrap(),
            id.clone(),
            image(1),
        ));
        assert!(matches!(
            send(&service, &id, "first", "look", &[image(1)]).await,
            Err(ConversationError::ImagesUnsupported)
        ));
        let view = service
            .read(id.clone(), caller("panel", "read"))
            .await
            .unwrap();
        assert!(!view.capabilities.image_input);
        assert!(view.messages.is_empty() && view.pending.is_empty());
        assert!(provider.executions.lock().unwrap().is_empty());
        // Text alone is still a message, under the identifier the refusal did not use up.
        send(&service, &id, "first", "look", &[]).await.unwrap();
        service.shutdown().await.unwrap();
    }
    // Refused for what the agent is, before anyone was asked what is held.
    assert_eq!(attachments.asked.load(Ordering::SeqCst), 0);
}

#[tokio::test]
async fn an_image_this_conversation_does_not_hold_is_refused_before_anything_is_admitted() {
    let (service, provider, attachments, id) = conversation_holding(&[image(1)]).await;
    for images in [vec![image(2)], vec![image(1), image(2)]] {
        assert!(matches!(
            send(&service, &id, "first", "look", &images).await,
            Err(ConversationError::AttachmentNotFound)
        ));
    }
    // Held by another conversation of the same owner is not held by this one.
    let other = new_id();
    service
        .create(
            other.clone(),
            caller("panel", "create-other"),
            crate::application::RequestedConversation::default(),
        )
        .await
        .unwrap();
    assert!(matches!(
        send(&service, &other, "first", "look", &[image(1)]).await,
        Err(ConversationError::AttachmentNotFound)
    ));
    assert!(attachments.asked.load(Ordering::SeqCst) >= 3);

    let view = service
        .read(id.clone(), caller("panel", "read"))
        .await
        .unwrap();
    assert!(view.capabilities.image_input);
    assert!(view.messages.is_empty() && view.pending.is_empty());
    assert!(provider.executions.lock().unwrap().is_empty());
    // Nothing was admitted, so the identifier is free and conflicts with nothing.
    send(&service, &id, "first", "look", &[image(1)])
        .await
        .unwrap();
    completed(&service, &id, 1).await;
    service.shutdown().await.unwrap();
}

#[tokio::test]
async fn a_view_echoes_a_turns_images_while_it_waits_once_it_ran_and_after_a_restart() {
    let attachments = Arc::new(MemoryAttachments::default());
    let (service, provider, repository, storage) = image_fixture(true, Some(attachments.clone()));
    let id = new_id();
    service
        .create(
            id.clone(),
            caller("panel", "create"),
            crate::application::RequestedConversation::default(),
        )
        .await
        .unwrap();
    for held in [image(1), image(2), image(3)] {
        attachments.held.lock().unwrap().push((
            OrganizationId::new("org").unwrap(),
            id.clone(),
            held,
        ));
    }
    let (release, gate) = oneshot::channel();
    *provider.execution_gate.lock().unwrap() = Some(gate);
    send(&service, &id, "first", "two images", &[image(1), image(2)])
        .await
        .unwrap();
    provider.execution_started.notified().await;
    // An image alone is a message: blank text is no text.
    send(&service, &id, "second", " \n", &[image(3)])
        .await
        .unwrap();

    let view = service
        .read(id.clone(), caller("panel", "read"))
        .await
        .unwrap();
    let waiting = view
        .pending
        .iter()
        .find(|pending| pending.execution_id == "second")
        .unwrap();
    assert_eq!(waiting.attachments, [echoed(&image(3))]);
    assert_eq!(waiting.text, "");

    release.send(()).unwrap();
    completed(&service, &id, 2).await;
    let view = service
        .read(id.clone(), caller("panel", "read"))
        .await
        .unwrap();
    assert_eq!(
        view.messages[0].attachments,
        [echoed(&image(1)), echoed(&image(2))]
    );
    assert_eq!(view.messages[1].attachments, [echoed(&image(3))]);
    assert_eq!(view.messages[1].user_text, "");
    // The agent was handed the references, in the order they were attached.
    assert_eq!(
        *provider.images.lock().unwrap(),
        [image(1), image(2), image(3)]
    );

    service.shutdown().await.unwrap();
    drop(service);
    tokio::task::yield_now().await;
    let restored = ConversationService::new(
        ConversationDependencies {
            input_files: None,
            access_policy: crate::conversation_test_support::access_policy(),
            agents: only(Arc::new(Provider::new(provider.clone()))),
            storage,
            metadata: repository,
            mode_audit: Arc::new(crate::conversation_test_support::AcceptingModeAudit),

            creation_audit: Arc::new(AcceptingCreationAudit),
            file_link_audit: Arc::new(RecordingFileLinkAudit::default()),
            turn_origin_audit: Arc::new(RecordingTurnOriginAudit::default()),
            attachments: Some(attachments),
            summaries: Arc::new(MemorySummaries::default()),
            listing: Arc::new(Unlisted),
            deletion_audit: Arc::new(AcceptingDeletionAudit),
            provider_sessions: ProviderSessionErasers::default(),
            deletion_budgets: DELETION_BUDGETS,
            message_commit_clock: Arc::new(
                nessa_sdk::infrastructure::session_storage::RuntimeMessageCommitClock::new(),
            ),
            clock: Arc::new(TestClock),
            environment: crate::infrastructure::in_process_environment().into(),
        },
        ConversationLimits::default(),
        None,
    )
    .unwrap();
    let view = restored.read(id, caller("phone", "read")).await.unwrap();
    assert_eq!(
        view.messages[0].attachments,
        [echoed(&image(1)), echoed(&image(2))]
    );
    assert_eq!(view.messages[1].attachments, [echoed(&image(3))]);
    assert_eq!(provider.executions.lock().unwrap().len(), 2);
    restored.shutdown().await.unwrap();
}

#[tokio::test]
async fn a_retry_with_the_same_images_recovers_and_with_other_images_conflicts() {
    let (service, provider, _, id) = conversation_holding(&[image(1), image(2)]).await;
    send(&service, &id, "first", "look", &[image(1)])
        .await
        .unwrap();
    completed(&service, &id, 1).await;

    send(&service, &id, "first", "look", &[image(1)])
        .await
        .unwrap();
    for different in [vec![image(2)], vec![image(1), image(2)], vec![]] {
        assert!(matches!(
            send(&service, &id, "first", "look", &different).await,
            Err(ConversationError::Agent(AgentError::SubmissionConflict))
        ));
    }
    assert_eq!(*provider.executions.lock().unwrap(), ["first"]);
    service.shutdown().await.unwrap();
}

#[tokio::test]
async fn closing_lets_go_of_the_conversations_uploads_in_the_closers_name() {
    let (service, _, attachments, id) = conversation_holding(&[image(1)]).await;
    service
        .close(id.clone(), caller("phone", "close-1"))
        .await
        .unwrap();

    let releases = attachments.releases.lock().unwrap();
    let [release] = releases.as_slice() else {
        panic!("one release expected, got {}", releases.len())
    };
    assert_eq!(release.organization_id.as_str(), "org");
    assert_eq!(release.conversation_id, id);
    assert_eq!(release.cause, AttachmentReleaseCause::ConversationClosed);
    assert_eq!(release.initiator_principal_id.as_str(), "person");
    assert_eq!(release.initiator_surface_id, "phone");
    assert_eq!(release.correlation_id, "close-1");
    assert!(attachments.held.lock().unwrap().is_empty());
}

#[tokio::test]
async fn a_release_that_fails_is_reported_without_hiding_an_agent_that_did_not_close() {
    // The conversation closed; only letting go of its uploads did not complete.
    let (service, _, attachments, id) = conversation_holding(&[image(1)]).await;
    attachments.release_fails.store(true, Ordering::SeqCst);
    let closed = service.close(id.clone(), caller("panel", "close-1")).await;
    let Err(ConversationError::AttachmentRelease(cause)) = closed else {
        panic!("the release failure must be reported, got {closed:?}")
    };
    assert!(matches!(*cause, ConversationError::Audit));
    assert_eq!(attachments.releases.lock().unwrap().len(), 1);

    // Only the agent failed: that failure, alone, and the uploads were still
    // let go rather than waiting on an agent that will not close.
    let (service, provider, attachments, id) = conversation_holding(&[image(1)]).await;
    *provider.close_failure.lock().unwrap() = Some(AgentError::Deadline);
    assert!(matches!(
        service.close(id.clone(), caller("panel", "close-1")).await,
        Err(ConversationError::Agent(_))
    ));
    assert_eq!(attachments.releases.lock().unwrap().len(), 1);
    assert!(attachments.held.lock().unwrap().is_empty());

    // Both failed, and both are kept: neither is returned in place of the other.
    let (service, provider, attachments, id) = conversation_holding(&[image(1)]).await;
    attachments.release_fails.store(true, Ordering::SeqCst);
    *provider.close_failure.lock().unwrap() = Some(AgentError::Deadline);
    let closed = service.close(id.clone(), caller("panel", "close-1")).await;
    let Err(ConversationError::CloseIncomplete { agent, release }) = closed else {
        panic!("both failures must be reported, got {closed:?}")
    };
    assert!(matches!(*agent, ConversationError::Agent(_)));
    assert!(matches!(*release, ConversationError::Audit));
    assert_eq!(attachments.releases.lock().unwrap().len(), 1);
}

#[tokio::test]
async fn a_close_that_never_reached_the_agent_keeps_the_uploads_its_queue_may_still_need() {
    // Room for one live conversation, and it is taken by one at work, which
    // is never let go to make room. The second conversation exists and is
    // owned, but no agent can be opened for it, so nothing is known about
    // what it has queued.
    let attachments = Arc::new(MemoryAttachments::default());
    let provider = Arc::new(ProviderFactory::default());
    let repository = Arc::new(MemoryRepository::default());
    let service = ConversationService::new(
        ConversationDependencies {
            input_files: None,
            access_policy: crate::conversation_test_support::access_policy(),
            agents: only(Arc::new(Provider::new(provider.clone()))),
            storage: Arc::new(InMemoryStorage::new()),
            metadata: repository.clone(),
            mode_audit: Arc::new(crate::conversation_test_support::AcceptingModeAudit),

            creation_audit: Arc::new(AcceptingCreationAudit),
            file_link_audit: Arc::new(RecordingFileLinkAudit::default()),
            turn_origin_audit: Arc::new(RecordingTurnOriginAudit::default()),
            attachments: Some(attachments.clone()),
            summaries: Arc::new(MemorySummaries::default()),
            listing: Arc::new(Unlisted),
            deletion_audit: Arc::new(AcceptingDeletionAudit),
            provider_sessions: ProviderSessionErasers::default(),
            deletion_budgets: DELETION_BUDGETS,
            message_commit_clock: Arc::new(
                nessa_sdk::infrastructure::session_storage::RuntimeMessageCommitClock::new(),
            ),
            clock: Arc::new(TestClock),
            environment: crate::infrastructure::in_process_environment().into(),
        },
        ConversationLimits {
            max_conversations: 1,
            ..ConversationLimits::default()
        },
        None,
    )
    .unwrap();
    let busy = new_id();
    service
        .create(
            busy.clone(),
            caller("panel", "create"),
            crate::application::RequestedConversation::default(),
        )
        .await
        .unwrap();
    let (_release, held) = tokio::sync::oneshot::channel::<()>();
    *provider.execution_gate.lock().unwrap() = Some(held);
    let running = provider.execution_started.notified();
    send(&service, &busy, "busy", "Hold on", &[]).await.unwrap();
    running.await;
    let unreachable = new_id();
    repository
        .create(Conversation::new(
            unreachable.clone(),
            Creation::new(
                nessa_auth::domain::Owner::person(
                    OrganizationId::new("org").unwrap(),
                    PrincipalId::new("person").unwrap(),
                ),
                PrincipalId::new("person").unwrap(),
                "panel".into(),
                "create-2".into(),
                1,
            )
            .unwrap(),
            AgentId::CLAUDE,
            ConversationModelId::new("test-model").unwrap(),
            ConversationApprovalMode::Ask,
        ))
        .await
        .unwrap();
    attachments.held.lock().unwrap().push((
        OrganizationId::new("org").unwrap(),
        unreachable.clone(),
        image(1),
    ));

    // The agent was not closed, and that is what is reported...
    assert!(matches!(
        service
            .close(unreachable.clone(), caller("phone", "close-1"))
            .await,
        Err(ConversationError::Capacity)
    ));
    // ...and its files stay where they are. A saved turn that names images is
    // dispatched when the agent next opens and reads its bytes then, and
    // nothing here has read what this conversation has saved.
    assert!(attachments.releases.lock().unwrap().is_empty());
    assert_eq!(attachments.held.lock().unwrap().len(), 1);
    assert_eq!(provider.open_calls.load(Ordering::SeqCst), 1);

    // The ownership check still comes first: somebody else's close, and a
    // close of nothing, let go of nothing and report nothing else.
    let mut stranger = caller("phone", "close-2");
    stranger.principal_id = PrincipalId::new("stranger").unwrap();
    for (id, who) in [
        (unreachable.clone(), stranger),
        (new_id(), caller("phone", "close-3")),
    ] {
        assert!(matches!(
            service.close(id, who).await,
            Err(ConversationError::NotFound)
        ));
    }
    assert!(attachments.releases.lock().unwrap().is_empty());
    assert_eq!(attachments.held.lock().unwrap().len(), 1);
}

#[tokio::test]
async fn an_agent_that_did_not_close_still_lets_go_of_what_nothing_saved_can_need() {
    // The agent is live, its turn is settled, and only its close failed. The
    // saved invocation cannot be dispatched again, so its images are let go.
    let (service, provider, attachments, id) = conversation_holding(&[image(1)]).await;
    send(&service, &id, "image-turn", "look", &[image(1)])
        .await
        .unwrap();
    completed(&service, &id, 1).await;
    *provider.close_failure.lock().unwrap() = Some(AgentError::Deadline);
    assert!(matches!(
        service.close(id.clone(), caller("panel", "close-1")).await,
        Err(ConversationError::Agent(_))
    ));
    assert_eq!(attachments.releases.lock().unwrap().len(), 1);
    assert!(attachments.held.lock().unwrap().is_empty());
    *provider.close_failure.lock().unwrap() = None;
    service.shutdown().await.unwrap();
}

#[tokio::test]
async fn a_retry_of_a_delivered_image_turn_does_not_depend_on_its_upload_still_being_held() {
    let (service, provider, attachments, id) = conversation_holding(&[image(1)]).await;
    send(&service, &id, "text-turn", "look", &[]).await.unwrap();
    send(&service, &id, "image-turn", "look", &[image(1)])
        .await
        .unwrap();
    completed(&service, &id, 2).await;
    // The hold goes while the conversation lives.
    attachments.held.lock().unwrap().clear();

    // The image turn recovers exactly as the text turn does...
    send(&service, &id, "text-turn", "look", &[]).await.unwrap();
    send(&service, &id, "image-turn", "look", &[image(1)])
        .await
        .unwrap();
    // ...and other images under its identifier are a conflict, not "not found".
    for different in [vec![image(2)], vec![image(1), image(2)], vec![]] {
        assert!(matches!(
            send(&service, &id, "image-turn", "look", &different).await,
            Err(ConversationError::Agent(AgentError::SubmissionConflict))
        ));
    }
    // A new turn still has to hold what it names.
    assert!(matches!(
        send(&service, &id, "new-turn", "look", &[image(1)]).await,
        Err(ConversationError::AttachmentNotFound)
    ));
    assert_eq!(provider.executions.lock().unwrap().len(), 2);
    service.shutdown().await.unwrap();
}

#[tokio::test]
async fn an_agent_that_advertises_images_in_front_of_a_model_offered_none_takes_no_images() {
    // Each fact is valid alone; together they describe an image nobody can see.
    let attachments = Arc::new(MemoryAttachments::default());
    let (service, provider, _, _) =
        image_fixture_with_model(true, false, Some(attachments.clone()));
    let id = new_id();
    service
        .create(
            id.clone(),
            caller("panel", "create"),
            crate::application::RequestedConversation::default(),
        )
        .await
        .unwrap();
    attachments.held.lock().unwrap().push((
        OrganizationId::new("org").unwrap(),
        id.clone(),
        image(1),
    ));
    let view = service
        .read(id.clone(), caller("panel", "read"))
        .await
        .unwrap();
    assert!(!view.capabilities.image_input);
    // Refused for what it is, before acceptance, not as a malformed request.
    assert!(matches!(
        send(&service, &id, "first", "look", &[image(1)]).await,
        Err(ConversationError::ImagesUnsupported)
    ));
    assert_eq!(attachments.asked.load(Ordering::SeqCst), 0);
    assert!(provider.executions.lock().unwrap().is_empty());
    service.shutdown().await.unwrap();
}

#[tokio::test]
async fn spec_catalog_010_images_follow_the_conversations_own_model() {
    for offered in [false, true] {
        let attachments = Arc::new(MemoryAttachments::default());
        let (service, _, repository, _) = image_fixture(true, Some(attachments.clone()));
        let id = new_id();
        service
            .create(
                id.clone(),
                caller("panel", "create"),
                crate::application::RequestedConversation::default(),
            )
            .await
            .unwrap();
        let record = repository.load(&id).await.unwrap().unwrap();
        let own = (record.agent().unwrap(), record.model().as_str().to_owned());
        *attachments.images_only_for.lock().unwrap() = Some(if offered {
            own.clone()
        } else {
            (own.0, "another-model".to_owned())
        });
        attachments.held.lock().unwrap().push((
            OrganizationId::new("org").unwrap(),
            id.clone(),
            image(1),
        ));
        let view = service
            .read(id.clone(), caller("panel", "read"))
            .await
            .unwrap();
        assert_eq!(view.capabilities.image_input, offered);
        let sent = send(&service, &id, "first", "look", &[image(1)]).await;
        if offered {
            assert!(sent.is_ok(), "{sent:?}");
        } else {
            assert!(matches!(sent, Err(ConversationError::ImagesUnsupported)));
        }
        assert!(attachments
            .images_asked
            .lock()
            .unwrap()
            .iter()
            .all(|asked| *asked == own));
        service.shutdown().await.unwrap();
    }
}

#[tokio::test]
async fn spec_catalog_010_a_held_image_the_current_model_refuses_is_refused_before_acceptance() {
    let attachments = Arc::new(MemoryAttachments::default());
    let (service, provider, _, _) = image_fixture(true, Some(attachments.clone()));
    let id = new_id();
    service
        .create(
            id.clone(),
            caller("panel", "create"),
            crate::application::RequestedConversation::default(),
        )
        .await
        .unwrap();
    let gif =
        ImageReference::new(Sha256Digest::from_bytes([7; 32]), ImageMediaType::Gif, 1024).unwrap();
    attachments
        .held
        .lock()
        .unwrap()
        .push((OrganizationId::new("org").unwrap(), id.clone(), gif));
    assert!(matches!(
        send(&service, &id, "first", "look", &[gif]).await,
        Err(ConversationError::Agent(AgentError::ImageInputRefused(
            nessa_sdk::application::agent_execution::providers::ImageInputRefusal::MediaType(_)
        )))
    ));
    assert!(provider.executions.lock().unwrap().is_empty());
    service.shutdown().await.unwrap();
}

#[tokio::test]
async fn an_agent_whose_answer_is_not_known_is_not_told_no_and_the_view_keeps_its_last_answer() {
    let attachments = Arc::new(MemoryAttachments::default());
    let (service, provider, _, _) = image_fixture(true, Some(attachments.clone()));
    let id = new_id();
    service
        .create(
            id.clone(),
            caller("panel", "create"),
            crate::application::RequestedConversation::default(),
        )
        .await
        .unwrap();
    attachments.held.lock().unwrap().push((
        OrganizationId::new("org").unwrap(),
        id.clone(),
        image(1),
    ));
    let read = || service.read(id.clone(), caller("panel", "read"));
    assert!(read().await.unwrap().capabilities.image_input);

    // A restoration clears what the agent negotiated until it has answered
    // again. Both facts a panel can see must keep agreeing through it: the view
    // does not turn to "no", and a send is admitted rather than refused as
    // `image_input_unsupported`, which the panel offers no retry for.
    provider.answer_unknown.store(true, Ordering::SeqCst);
    provider.image_input.store(false, Ordering::SeqCst);
    assert!(read().await.unwrap().capabilities.image_input);
    send(&service, &id, "during", "look", &[image(1)])
        .await
        .unwrap();
    // What this conversation uploaded is still checked: unknown is not a pass.
    assert!(matches!(
        send(&service, &id, "unheld", "look", &[image(2)]).await,
        Err(ConversationError::AttachmentNotFound)
    ));

    // Once the restored agent has answered no, that is what both say.
    provider.answer_unknown.store(false, Ordering::SeqCst);
    assert!(!read().await.unwrap().capabilities.image_input);
    assert!(matches!(
        send(&service, &id, "after", "look", &[image(1)]).await,
        Err(ConversationError::ImagesUnsupported)
    ));
    service.shutdown().await.unwrap();
}

/// The real attachment service and normalizer publish the same image offer used
/// by upload admission, even when a present store still handles other files.
#[tokio::test]
async fn conversation_image_offer_matches_the_composed_upload_normalizer() {
    let limits =
        ImageInputLimits::new(vec![ImageMediaType::Png], 5_000_000, 8000, 2000, 2048).unwrap();
    for available in [false, true] {
        let fixture = Fixture::new(AttachmentLimits::default());
        let uploads = AttachmentService::new(
            AttachmentDependencies {
                store: fixture.store.clone(),
                audit: fixture.audit.clone(),
                ownership: fixture.ownership.clone(),
                secrets: fixture.secrets.clone(),
                normalizer: Arc::new(ModelImageNormalizer::new(
                    Arc::new(FixedImageLimits(available.then(|| limits.clone()))),
                    None,
                )),
                clock: fixture.clock.clone(),
            },
            AttachmentLimits::default(),
        );
        let (service, provider, _, _) = image_fixture(
            true,
            Some(Arc::new(ConversationHolds::new(
                uploads.clone(),
                fixture.reads(),
            ))),
        );
        let id = ConversationId::new(CONVERSATION).unwrap();
        service
            .create(id.clone(), caller("panel", "create"), Default::default())
            .await
            .unwrap();
        send(&service, &id, "text", "still usable", &[])
            .await
            .unwrap();
        completed(&service, &id, 1).await;
        let view = service
            .read(id.clone(), caller("panel", "read"))
            .await
            .unwrap();
        assert_eq!(view.capabilities.image_input, available);
        let ticket = uploads
            .begin(
                attachment_caller("org", "owner"),
                begin_request(CONVERSATION, b"image bytes", "image/png"),
            )
            .await;
        if available {
            assert!(matches!(ticket, Ok(BeginOutcome::UploadRequired { .. })));
        } else {
            assert!(matches!(ticket, Err(BeginError::ImagesUnsupported)));
            assert!(matches!(
                send(&service, &id, "image", "look", &[image(1)]).await,
                Err(ConversationError::ImagesUnsupported)
            ));
        }
        assert_eq!(provider.executions.lock().unwrap().len(), 1);
        service.shutdown().await.unwrap();
    }
}

struct FixedImageLimits(Option<ImageInputLimits>);

impl nessa_attachments::infrastructure::ModelImageLimits for FixedImageLimits {
    fn image_limits(&self, _: &nessa_attachments::domain::ImageModel) -> Option<ImageInputLimits> {
        self.0.clone()
    }
}

struct StaleReads {
    inner: Arc<InMemoryStorage>,
    stale: std::sync::atomic::AtomicBool,
    /// Reads to answer, each as how far past the real history it downloaded
    /// and how far past it the head stood. A history this test does not have
    /// is stood in for by moving its positions; the files are the real read's.
    scripted: std::sync::Mutex<std::collections::VecDeque<(u64, u64)>>,
}
impl StaleReads {
    fn new(inner: Arc<InMemoryStorage>) -> Self {
        Self {
            inner,
            stale: std::sync::atomic::AtomicBool::new(false),
            scripted: std::sync::Mutex::new(std::collections::VecDeque::new()),
        }
    }
}
impl SessionStorage for StaleReads {
    fn open(&self, id: SessionId) -> StorageFuture<'_, Box<dyn SessionStorageLease>> {
        self.inner.open(id)
    }
    fn open_existing(
        &self,
        id: SessionId,
    ) -> StorageFuture<'_, Option<Box<dyn SessionStorageLease>>> {
        self.inner.open_existing(id)
    }
    fn read_committed(&self, id: SessionId) -> StorageFuture<'_, Option<CommittedSession>> {
        Box::pin(async move {
            if self.stale.load(Ordering::SeqCst) {
                Ok(Some(CommittedSession::new(
                    id,
                    "stale".into(),
                    0,
                    0,
                    5,
                    None,
                    CommittedStatus::new(
                        CommittedCompleteness::NotLoaded,
                        CommittedFreshness::Stale,
                    ),
                )?))
            } else {
                let real = self.inner.read_committed(id).await?;
                let next = self.scripted.lock().unwrap().pop_front();
                match (real, next) {
                    (Some(real), Some((downloaded, head))) => {
                        let at = real.position();
                        Ok(Some(CommittedSession::new(
                            real.id().clone(),
                            "scripted".into(),
                            at + downloaded,
                            at + downloaded,
                            at + head,
                            real.snapshot().cloned(),
                            CommittedStatus::new(
                                CommittedCompleteness::Complete,
                                if downloaded == head {
                                    CommittedFreshness::Current
                                } else {
                                    CommittedFreshness::Stale
                                },
                            ),
                        )?))
                    }
                    (real, _) => Ok(real),
                }
            }
        })
    }
}

#[tokio::test]
async fn a_close_that_cannot_read_its_whole_history_lets_go_of_nothing() {
    let attachments = Arc::new(MemoryAttachments::default());
    let provider = Arc::new(ProviderFactory::default());
    provider.image_input.store(true, Ordering::SeqCst);
    provider.model_images.store(true, Ordering::SeqCst);
    let storage = Arc::new(StaleReads::new(Arc::new(InMemoryStorage::new())));
    let service = ConversationService::new(
        ConversationDependencies {
            input_files: None,
            access_policy: crate::conversation_test_support::access_policy(),
            agents: only(Arc::new(Provider::new(provider.clone()))),
            storage: storage.clone(),
            metadata: Arc::new(MemoryRepository::default()),
            mode_audit: Arc::new(crate::conversation_test_support::AcceptingModeAudit),
            creation_audit: Arc::new(AcceptingCreationAudit),
            file_link_audit: Arc::new(RecordingFileLinkAudit::default()),
            turn_origin_audit: Arc::new(RecordingTurnOriginAudit::default()),
            attachments: Some(attachments.clone()),
            summaries: Arc::new(MemorySummaries::default()),
            listing: Arc::new(Unlisted),
            deletion_audit: Arc::new(AcceptingDeletionAudit),
            provider_sessions: ProviderSessionErasers::default(),
            deletion_budgets: DELETION_BUDGETS,
            message_commit_clock: Arc::new(
                nessa_sdk::infrastructure::session_storage::RuntimeMessageCommitClock::new(),
            ),
            clock: Arc::new(TestClock),
            environment: crate::infrastructure::in_process_environment().into(),
        },
        ConversationLimits::default(),
        None,
    )
    .unwrap();
    let id = new_id();
    service
        .create(
            id.clone(),
            caller("panel", "create"),
            crate::application::RequestedConversation::default(),
        )
        .await
        .unwrap();
    attachments.held.lock().unwrap().push((
        OrganizationId::new("org").unwrap(),
        id.clone(),
        image(1),
    ));
    send(&service, &id, "first", "look", &[image(1)])
        .await
        .unwrap();
    completed(&service, &id, 1).await;

    storage.stale.store(true, Ordering::SeqCst);
    let closed = service.close(id.clone(), caller("phone", "close-1")).await;
    assert!(
        closed.is_err(),
        "a close that read part of its history must say so"
    );
    assert!(attachments.releases.lock().unwrap().is_empty());
    assert_eq!(attachments.held.lock().unwrap().len(), 1);
    service.shutdown().await.unwrap();
}

/// A close's read may stop short of records written after it took the
/// publish gate: none of them can be a file. What it must reach is the head
/// the first read saw, so it reads on until it does, and lets go then.
#[tokio::test]
async fn a_close_reads_on_to_the_head_it_first_saw_and_then_lets_go() {
    let attachments = Arc::new(MemoryAttachments::default());
    let provider = Arc::new(ProviderFactory::default());
    provider.image_input.store(true, Ordering::SeqCst);
    provider.model_images.store(true, Ordering::SeqCst);
    let storage = Arc::new(StaleReads::new(Arc::new(InMemoryStorage::new())));
    let service = ConversationService::new(
        ConversationDependencies {
            input_files: None,
            access_policy: crate::conversation_test_support::access_policy(),
            agents: only(Arc::new(Provider::new(provider.clone()))),
            storage: storage.clone(),
            metadata: Arc::new(MemoryRepository::default()),
            mode_audit: Arc::new(crate::conversation_test_support::AcceptingModeAudit),
            creation_audit: Arc::new(AcceptingCreationAudit),
            file_link_audit: Arc::new(RecordingFileLinkAudit::default()),
            turn_origin_audit: Arc::new(RecordingTurnOriginAudit::default()),
            attachments: Some(attachments.clone()),
            summaries: Arc::new(MemorySummaries::default()),
            listing: Arc::new(Unlisted),
            deletion_audit: Arc::new(AcceptingDeletionAudit),
            provider_sessions: ProviderSessionErasers::default(),
            deletion_budgets: DELETION_BUDGETS,
            message_commit_clock: Arc::new(
                nessa_sdk::infrastructure::session_storage::RuntimeMessageCommitClock::new(),
            ),
            clock: Arc::new(TestClock),
            environment: crate::infrastructure::in_process_environment().into(),
        },
        ConversationLimits::default(),
        None,
    )
    .unwrap();
    let id = new_id();
    service
        .create(
            id.clone(),
            caller("panel", "create"),
            crate::application::RequestedConversation::default(),
        )
        .await
        .unwrap();
    attachments.held.lock().unwrap().push((
        OrganizationId::new("org").unwrap(),
        id.clone(),
        image(1),
    ));
    send(&service, &id, "first", "look", &[image(1)])
        .await
        .unwrap();
    completed(&service, &id, 1).await;

    storage.scripted.lock().unwrap().extend([(0, 5), (5, 8)]);
    service
        .close(id.clone(), caller("phone", "close-1"))
        .await
        .expect("a read that reaches the first head it saw lists every file");
    assert!(storage.scripted.lock().unwrap().is_empty(), "it read twice");
    assert_eq!(attachments.releases.lock().unwrap().len(), 1);
    service.shutdown().await.unwrap();
}

/// A read that stops short of that head and gets no further is not a list
/// of every file: the close lets go of nothing and says so.
#[tokio::test]
async fn a_close_whose_reads_stop_short_of_the_head_lets_go_of_nothing() {
    let attachments = Arc::new(MemoryAttachments::default());
    let provider = Arc::new(ProviderFactory::default());
    provider.image_input.store(true, Ordering::SeqCst);
    provider.model_images.store(true, Ordering::SeqCst);
    let storage = Arc::new(StaleReads::new(Arc::new(InMemoryStorage::new())));
    let service = ConversationService::new(
        ConversationDependencies {
            input_files: None,
            access_policy: crate::conversation_test_support::access_policy(),
            agents: only(Arc::new(Provider::new(provider.clone()))),
            storage: storage.clone(),
            metadata: Arc::new(MemoryRepository::default()),
            mode_audit: Arc::new(crate::conversation_test_support::AcceptingModeAudit),
            creation_audit: Arc::new(AcceptingCreationAudit),
            file_link_audit: Arc::new(RecordingFileLinkAudit::default()),
            turn_origin_audit: Arc::new(RecordingTurnOriginAudit::default()),
            attachments: Some(attachments.clone()),
            summaries: Arc::new(MemorySummaries::default()),
            listing: Arc::new(Unlisted),
            deletion_audit: Arc::new(AcceptingDeletionAudit),
            provider_sessions: ProviderSessionErasers::default(),
            deletion_budgets: DELETION_BUDGETS,
            message_commit_clock: Arc::new(
                nessa_sdk::infrastructure::session_storage::RuntimeMessageCommitClock::new(),
            ),
            clock: Arc::new(TestClock),
            environment: crate::infrastructure::in_process_environment().into(),
        },
        ConversationLimits::default(),
        None,
    )
    .unwrap();
    let id = new_id();
    service
        .create(
            id.clone(),
            caller("panel", "create"),
            crate::application::RequestedConversation::default(),
        )
        .await
        .unwrap();
    attachments.held.lock().unwrap().push((
        OrganizationId::new("org").unwrap(),
        id.clone(),
        image(1),
    ));
    send(&service, &id, "first", "look", &[image(1)])
        .await
        .unwrap();
    completed(&service, &id, 1).await;

    storage
        .scripted
        .lock()
        .unwrap()
        .extend([(0, 5), (0, 6), (0, 7), (0, 8)]);
    let closed = service.close(id.clone(), caller("phone", "close-1")).await;
    assert!(
        closed.is_err(),
        "a close that read part of its history must say so"
    );
    assert_eq!(
        storage.scripted.lock().unwrap().len(),
        2,
        "it stops reading once a read gets no further"
    );
    assert!(attachments.releases.lock().unwrap().is_empty());
    assert_eq!(attachments.held.lock().unwrap().len(), 1);
    service.shutdown().await.unwrap();
}

#[tokio::test]
async fn transcript_attachment_requires_both_a_turn_and_a_current_hold() {
    let attachments = Arc::new(MemoryAttachments::default());
    let (service, _provider, _, _) = image_fixture(true, Some(attachments.clone()));
    let id = new_id();
    let reader = caller("panel", "read");
    service
        .create(
            id.clone(),
            caller("panel", "create"),
            crate::application::RequestedConversation::default(),
        )
        .await
        .unwrap();
    for held in [image(1), image(2)] {
        attachments.held.lock().unwrap().push((
            OrganizationId::new("org").unwrap(),
            id.clone(),
            held,
        ));
        attachments
            .files
            .lock()
            .unwrap()
            .push((id.clone(), held.digest().to_hex(), vec![7; 1024]));
    }
    send(&service, &id, "first", "picture", &[image(1)])
        .await
        .unwrap();
    let page = service
        .read_transcript(&id, &reader, None, None, false, None)
        .await
        .unwrap();
    let digest = &page.turns[0].attachments.as_ref().unwrap()[0].attachment_id;
    assert_eq!(digest, &image(1).digest().to_string());
    let whole = service
        .attachment_range(&id, &reader, digest, 0, 2048)
        .await
        .unwrap();
    assert_eq!(whole.mime_type, "image/png");
    assert_eq!(whole.data.len(), 1368);
    assert_eq!(whole.next_offset, None);
    assert!(matches!(
        service
            .read_attachment(&id, &reader, &image(2).digest().to_string(), 0)
            .await,
        Err(ConversationError::AttachmentNotFound)
    ));
    assert!(matches!(
        service.read_attachment(&id, &reader, digest, 1024).await,
        Err(ConversationError::InvalidInput)
    ));
    let last = service
        .read_attachment(&id, &reader, digest, 1023)
        .await
        .unwrap();
    assert_eq!(last.data, "Bw==");
    assert_eq!(last.next_offset, None);
    attachments.files.lock().unwrap().clear();
    assert!(matches!(
        service.read_attachment(&id, &reader, digest, 0).await,
        Err(ConversationError::AttachmentNotFound)
    ));
}
