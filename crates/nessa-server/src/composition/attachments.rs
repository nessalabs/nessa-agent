use crate::{
    attachments::{ConversationHolds, RepositoryOwnership},
    conversation::application::{
        AccessAction, ConversationAccessPolicyEvaluator, ConversationAttachments,
        ConversationRepository,
    },
    core::RunError,
};
use nessa_attachments::{
    application::{
        AttachmentDependencies, AttachmentLimits, AttachmentService, HeldReads, ImageNormalizer,
    },
    infrastructure::{
        DurableAttachmentAudit, LocalAttachmentStore, OsTicketSecrets, StoredUserImages,
    },
};
use nessa_auth::application::ports::Clock;
use nessa_sdk::providers::UserImageSource;
use std::{path::Path, sync::Arc};

pub(super) struct Attachments {
    pub service: AttachmentService,
    pub reads: HeldReads,
    pub conversations: Arc<dyn ConversationAttachments>,
    pub images: Arc<dyn UserImageSource>,
}

pub(super) fn attachments(
    root: &Path,
    conversations: Arc<dyn ConversationRepository>,
    access: Arc<dyn ConversationAccessPolicyEvaluator>,
    normalizer: Arc<dyn ImageNormalizer>,
    clock: Arc<dyn Clock>,
) -> Result<Attachments, RunError> {
    let store = Arc::new(
        LocalAttachmentStore::open(root.to_path_buf())
            .map_err(|error| RunError::Agent(format!("attachment storage: {error}")))?,
    );
    let audit = Arc::new(
        DurableAttachmentAudit::new(root.join("audit"), clock.clone())
            .map_err(|_| RunError::Agent("attachment audit storage is not private".into()))?,
    );
    let ownership = Arc::new(RepositoryOwnership::new(
        conversations.clone(),
        access.clone(),
        AccessAction::AttachmentKeep,
    ));
    let service = AttachmentService::new(
        AttachmentDependencies {
            store: store.clone(),
            audit,
            ownership,
            secrets: Arc::new(OsTicketSecrets),
            normalizer,
            clock,
        },
        AttachmentLimits::default(),
    );
    let reads = HeldReads::new(
        store.clone(),
        Arc::new(RepositoryOwnership::new(
            conversations,
            access,
            AccessAction::ArtifactRead,
        )),
    );
    Ok(Attachments {
        conversations: Arc::new(ConversationHolds::new(service.clone(), reads.clone())),
        reads,
        images: Arc::new(StoredUserImages::new(store)),
        service,
    })
}
