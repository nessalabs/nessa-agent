//! The two places this context meets the conversation context, each through
//! the other side's own port: conversations ask what they hold and let go
//! on close; and an upload asks who owns a conversation without opening an
//! agent.
use crate::{
    application::{
        AccessAction, AttachmentRelease, AttachmentReleaseCause, ConversationAccessPolicyEvaluator,
        ConversationAttachments, ConversationError, ConversationFuture, ConversationRepository,
        FileChunks, HeldRange, HeldRangeError, OwnerAccess, PublishAsk, PublishFuture, PublishKept,
        PublishRefusal, WrittenFile,
    },
    domain::ConversationRefusal,
};
use nessa_attachments::{
    application::{
        AttachmentCaller, AttachmentService, BeginError, BeginOutcome, BeginUpload,
        ConversationOwnership, HeldReadError, HeldReads, Ownership, OwnershipUnavailable,
        PortFuture, PublishKept as Kept, PublishedFile as KeptFile, ReleaseCause, ReleaseError,
        ReleaseRequest, UploadBody, UploadError, UploadInterrupted, UploadRejection,
    },
    domain::{Attachment, Caller, MediaType},
};
use nessa_auth::domain::{OrganizationId, PrincipalId};
use nessa_protocol::conversation::domain::ConversationId;
use nessa_sdk::application::agent_execution::sessions::PublishedFile;
use nessa_sdk::domain::agent_execution::prompts::ImageReference;
use std::{future::Future, pin::Pin, sync::Arc};

/// What a conversation holds, answered by the attachment service, and its
/// held files read back by range as a surface reads them.
pub struct ConversationHolds {
    service: AttachmentService,
    reads: HeldReads,
}
impl ConversationHolds {
    pub fn new(service: AttachmentService, reads: HeldReads) -> Self {
        Self { service, reads }
    }
}
impl ConversationAttachments for ConversationHolds {
    fn holds_file<'a>(
        &'a self,
        organization: &'a OrganizationId,
        conversation: &'a ConversationId,
        file: &'a nessa_sdk::domain::agent_execution::prompts::UploadedFileReference,
    ) -> ConversationFuture<'a, bool> {
        Box::pin(async move {
            let media = MediaType::parse(file.media_type().as_str())
                .map_err(|_| ConversationError::InvalidInput)?;
            let attachment = Attachment::new(file.digest(), media, file.size())
                .map_err(|_| ConversationError::InvalidInput)?;
            self.service
                .holds(organization, conversation, &attachment)
                .await
                .map_err(|_| ConversationError::Unavailable)
        })
    }

    fn publish_holds<'a>(
        &'a self,
        organization: &'a OrganizationId,
        conversation: &'a ConversationId,
        file: &'a PublishedFile,
    ) -> ConversationFuture<'a, bool> {
        Box::pin(async move {
            let media = MediaType::parse(file.media_type().as_str())
                .map_err(|_| ConversationError::InvalidInput)?;
            let attachment = Attachment::new(*file.digest(), media, file.size())
                .map_err(|_| ConversationError::InvalidInput)?;
            self.service
                .hold_stands(organization, conversation, &attachment)
                .await
                .map_err(|_| ConversationError::Unavailable)
        })
    }

    fn publish(&self, ask: PublishAsk) -> PublishFuture<'_, PublishKept, PublishRefusal> {
        Box::pin(async move {
            let file = MediaType::parse(ask.file.media_type().as_str())
                .ok()
                .and_then(|media| Attachment::new(*ask.file.digest(), media, ask.file.size()).ok())
                .ok_or(PublishRefusal::Unavailable)?;
            let caller = Caller::new(ask.principal_id, &ask.surface_id, &ask.action_id)
                .map_err(|_| PublishRefusal::Unavailable)?;
            let published = KeptFile::new(
                ask.organization_id,
                ask.conversation_id,
                file,
                caller,
                ask.lease.as_str(),
            )
            .ok_or(PublishRefusal::Unavailable)?;
            let recorded = ask.recorded;
            match self
                .service
                .keep_published(
                    published,
                    Box::new(PublishBody(ask.chunks)),
                    Box::new(move || recorded()),
                )
                .await
            {
                Ok(Kept::Held(_)) => Ok(PublishKept::Held),
                Ok(Kept::AlreadyHeld(_)) => Ok(PublishKept::AlreadyHeld),
                Err(UploadError::Busy) => Err(PublishRefusal::Busy),
                Err(UploadError::NotKept) => Err(PublishRefusal::NotRecorded),
                Err(UploadError::Rejected { reason, .. }) => Err(match reason {
                    UploadRejection::SizeMismatch | UploadRejection::DigestMismatch => {
                        PublishRefusal::Changed
                    }
                    UploadRejection::UploadInterrupted => PublishRefusal::Unreadable,
                    UploadRejection::UploadTimeout => PublishRefusal::TimedOut,
                    _ => PublishRefusal::Unavailable,
                }),
                Err(_) => Err(PublishRefusal::Unavailable),
            }
        })
    }

    fn keep_written(&self, written: WrittenFile) -> ConversationFuture<'_, ()> {
        Box::pin(async move {
            let size = written.file.size();
            let begun = self
                .service
                .begin(
                    AttachmentCaller {
                        organization_id: written.organization_id,
                        principal_id: written.principal_id,
                        surface_id: written.surface_id,
                    },
                    BeginUpload {
                        conversation_id: written.conversation_id.to_string(),
                        request_id: written.request_id,
                        digest: written.file.digest().to_string(),
                        media_type: written.file.media_type().as_str().to_owned(),
                        size,
                    },
                )
                .await;
            let ticket = match begun {
                Ok(BeginOutcome::Stored(_)) => return Ok(()),
                Ok(BeginOutcome::UploadRequired { ticket, .. }) => ticket,
                Err(BeginError::ConversationNotFound | BeginError::ConversationDeleted) => {
                    return Err(ConversationError::NotFound)
                }
                Err(BeginError::InvalidRequest) => return Err(ConversationError::InvalidInput),
                Err(_) => return Err(ConversationError::Unavailable),
            };
            self.service
                .receive(
                    &ticket.expose(),
                    Some(size),
                    Box::new(WrittenBody(Some(written.bytes))),
                )
                .await
                .map(|_| ())
                .map_err(|_| ConversationError::Unavailable)
        })
    }

    fn offers_images(&self, agent: nessa_types::agents::AgentId, model: &str) -> bool {
        self.service
            .offers_images(&nessa_attachments::domain::ImageModel::new(agent, model))
    }
    fn holds<'a>(
        &'a self,
        organization_id: &'a OrganizationId,
        conversation_id: &'a ConversationId,
        image: &'a ImageReference,
    ) -> ConversationFuture<'a, bool> {
        Box::pin(async move {
            // A message names what the conversation keeps, which for an image
            // is the normalized file and not the one that was uploaded.
            self.service
                .holds(
                    organization_id,
                    conversation_id,
                    &Attachment::of_image(image),
                )
                .await
                .map_err(|_| ConversationError::Unavailable)
        })
    }
    fn release(&self, release: AttachmentRelease) -> ConversationFuture<'_, ()> {
        Box::pin(async move {
            self.service
                .release(release_request(release))
                .await
                // Both facts cross the boundary: what is still in place and
                // what happened without evidence are different failures, and a
                // close that met both reports both.
                .map_err(release_error)
        })
    }
    fn release_all_but<'a>(
        &'a self,
        release: AttachmentRelease,
        kept: &'a [PublishedFile],
    ) -> ConversationFuture<'a, ()> {
        Box::pin(async move {
            let kept = kept
                .iter()
                .map(stored_file)
                .collect::<Result<Vec<_>, _>>()?;
            self.service
                .release_all_but(release_request(release), &kept)
                .await
                .map_err(release_error)
        })
    }
    fn release_file<'a>(
        &'a self,
        release: AttachmentRelease,
        file: &'a PublishedFile,
    ) -> ConversationFuture<'a, bool> {
        Box::pin(async move {
            let attachment = stored_file(file)?;
            self.service
                .release_file(release_request(release), &attachment)
                .await
                .map_err(release_error)
        })
    }
    fn read_held(
        &self,
        range: HeldRange,
    ) -> Pin<Box<dyn Future<Output = Result<Vec<u8>, HeldRangeError>> + Send + '_>> {
        Box::pin(async move {
            // The file a fetch names is the one its record names: one
            // attachment, the three facts together.
            let file = MediaType::parse(range.file.media_type().as_str())
                .ok()
                .and_then(|media_type| {
                    Attachment::new(*range.file.digest(), media_type, range.file.size()).ok()
                })
                .ok_or(HeldRangeError::NotHeld)?;
            // Someone no record could name owns nothing here.
            let principal =
                PrincipalId::new(range.principal_id).map_err(|_| HeldRangeError::NotHeld)?;
            let max_bytes = range.max_bytes.min(HeldReads::MAX_RANGE_BYTES);
            self.reads
                .read(
                    &range.organization_id,
                    &principal,
                    &range.conversation_id,
                    &file,
                    range.offset,
                    max_bytes,
                )
                .await
                .map(|bytes| bytes.as_bytes().to_vec())
                .map_err(|error| match error {
                    // Not the person's conversation, or not there: it holds
                    // nothing for them.
                    HeldReadError::NotHeld
                    | HeldReadError::ConversationNotFound
                    | HeldReadError::ConversationDeleted => HeldRangeError::NotHeld,
                    HeldReadError::Busy => HeldRangeError::Busy,
                    HeldReadError::InvalidRequest
                    | HeldReadError::Unavailable
                    | HeldReadError::OwnershipUnavailable => HeldRangeError::Unavailable,
                })
        })
    }
}

fn stored_file(file: &PublishedFile) -> Result<Attachment, ConversationError> {
    let media = MediaType::parse(file.media_type().as_str())
        .map_err(|_| ConversationError::InvalidInput)?;
    Attachment::new(*file.digest(), media, file.size()).map_err(|_| ConversationError::InvalidInput)
}

fn release_request(release: AttachmentRelease) -> ReleaseRequest {
    ReleaseRequest {
        organization_id: release.organization_id,
        conversation_id: release.conversation_id,
        cause: match release.cause {
            AttachmentReleaseCause::ConversationClosed => ReleaseCause::ConversationClosed,
            AttachmentReleaseCause::ConversationDeleted => ReleaseCause::ConversationDeleted,
            AttachmentReleaseCause::FileUnpublished => ReleaseCause::FileUnpublished,
            AttachmentReleaseCause::RevisionRefused => ReleaseCause::RevisionRefused,
        },
        principal_id: release.initiator_principal_id,
        surface_id: release.initiator_surface_id,
        correlation_id: release.correlation_id,
    }
}

fn release_error(error: ReleaseError) -> ConversationError {
    match error {
        ReleaseError::Unattributable => ConversationError::InvalidInput,
        ReleaseError::Incomplete {
            storage_failures,
            audit_failures,
        } => ConversationError::AttachmentCleanup {
            storage_failures,
            audit_failures,
        },
    }
}

struct WrittenBody(Option<Vec<u8>>);

impl UploadBody for WrittenBody {
    fn next(&mut self) -> PortFuture<'_, Option<Vec<u8>>, UploadInterrupted> {
        let chunk = self.0.take();
        Box::pin(async move { Ok(chunk) })
    }
}

struct PublishBody(Box<dyn FileChunks>);

impl UploadBody for PublishBody {
    fn next(&mut self) -> PortFuture<'_, Option<Vec<u8>>, UploadInterrupted> {
        Box::pin(async move { self.0.next().await.map_err(|_| UploadInterrupted) })
    }
}

/// Conversation ownership read from the conversation context's own
/// repository and decided by its access policy, for one action: uploading
/// into a conversation acts on it (`conversation.act`), and reading back a
/// file it holds is `artifact.read`.
pub struct RepositoryOwnership {
    conversations: Arc<dyn ConversationRepository>,
    policy: Arc<dyn ConversationAccessPolicyEvaluator>,
    action: AccessAction,
}
impl RepositoryOwnership {
    pub fn new(
        conversations: Arc<dyn ConversationRepository>,
        policy: Arc<dyn ConversationAccessPolicyEvaluator>,
        action: AccessAction,
    ) -> Self {
        Self {
            conversations,
            policy,
            action,
        }
    }
}
impl ConversationOwnership for RepositoryOwnership {
    fn owns<'a>(
        &'a self,
        organization_id: &'a OrganizationId,
        principal_id: &'a PrincipalId,
        conversation_id: &'a ConversationId,
    ) -> PortFuture<'a, Ownership, OwnershipUnavailable> {
        Box::pin(async move {
            // The conversation's access policy decides: knowing an
            // identifier grants nothing, and a deleted conversation is
            // refused — as deleted only to whom the policy lets locate it.
            let found = self
                .conversations
                .load(conversation_id)
                .await
                .map_err(|_| OwnershipUnavailable)?;
            let Some(conversation) = found else {
                return Ok(Ownership::NotFound);
            };
            match OwnerAccess::new(self.policy.as_ref()).admit_to(
                self.action,
                &conversation,
                organization_id,
                principal_id,
            ) {
                Ok(()) => Ok(Ownership::Owned(conversation.agent().map(|agent| {
                    nessa_attachments::domain::ImageModel::new(agent, conversation.model().as_str())
                }))),
                Err(ConversationRefusal::NotFound) => Ok(Ownership::NotFound),
                Err(ConversationRefusal::Deleted) => Ok(Ownership::Deleted),
                Err(ConversationRefusal::Unavailable) => Err(OwnershipUnavailable),
            }
        })
    }
}
