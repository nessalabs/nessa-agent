use super::{
    AccessAction, AccessAsk, AccessDecision, AccessResource, AccessSubject,
    ConversationAccessPolicyEvaluator, ConversationMetadataReader, RequestShape,
    ReviewNoticeAuditCause, ReviewNoticeAuditFailure, ReviewNoticeAuditRecord, ReviewNoticeAuditor,
    ReviewNoticeClaim,
};
use nessa_agent_domain::agent_execution::{executions::ExecutionId, permissions::PermissionId};
use nessa_auth_ports::{
    application::ports::AccessReader, application::ports::Clock,
    application::session::AuthenticatedSession, application::session::ReadCurrentSession,
};
use nessa_conversation_core::ConversationId;
use std::sync::Arc;

#[must_use]
pub struct AuditedReviewSelection {
    record: Arc<ReviewNoticeAuditRecord>,
    metadata: ReviewNoticeClaim,
}

impl AuditedReviewSelection {
    pub fn decision(&self) -> &AccessDecision {
        self.record.decision()
    }
    pub fn authority_revision(&self) -> u64 {
        self.record.authority_revision()
    }
    pub fn metadata_claim(&self) -> &ReviewNoticeClaim {
        &self.metadata
    }
}

pub struct SelectReviewNotice<'a> {
    metadata: &'a ConversationMetadataReader,
    access: &'a dyn AccessReader,
    clock: &'a dyn Clock,
    policy: &'a dyn ConversationAccessPolicyEvaluator,
    auditor: &'a ReviewNoticeAuditor,
}

impl<'a> SelectReviewNotice<'a> {
    pub fn new(
        metadata: &'a ConversationMetadataReader,
        access: &'a dyn AccessReader,
        clock: &'a dyn Clock,
        policy: &'a dyn ConversationAccessPolicyEvaluator,
        auditor: &'a ReviewNoticeAuditor,
    ) -> Self {
        Self {
            metadata,
            access,
            clock,
            policy,
            auditor,
        }
    }

    pub async fn execute(
        &self,
        session: &AuthenticatedSession,
        conversation_id: &ConversationId,
        execution_id: ExecutionId,
        permission_id: PermissionId,
        cause: ReviewNoticeAuditCause,
    ) -> Result<Option<AuditedReviewSelection>, ReviewNoticeAuditFailure> {
        let admitted = self.auditor.admit().await?;
        let Some(snapshot) = self
            .metadata
            .load_admission(conversation_id)
            .await
            .map_err(|_| ReviewNoticeAuditFailure::Unavailable)?
        else {
            return Ok(None);
        };
        let conversation = snapshot.conversation();
        let metadata = snapshot
            .review_claim()
            .ok_or(ReviewNoticeAuditFailure::Unavailable)?;
        let current = (ReadCurrentSession {
            access: self.access,
            clock: self.clock,
        })
        .execute(session)
        .await
        .map_err(|_| ReviewNoticeAuditFailure::Unavailable)?;
        let recipient = session.context();
        let decision = self.policy.evaluate(&AccessAsk {
            subject: AccessSubject::ReviewRecipient {
                organization: recipient.organization_id(),
                principal: recipient.principal_id(),
                membership: current.membership.role(),
                app_namespace: recipient.app_namespace(),
            },
            action: AccessAction::ReviewNotice,
            resource: AccessResource::of(conversation),
            held: None,
            request: RequestShape::default(),
            target: None,
        });
        let record = Arc::new(ReviewNoticeAuditRecord::new(
            conversation,
            execution_id,
            permission_id,
            recipient,
            &current,
            cause,
            decision,
        ));
        let acknowledgement = admitted.record(record.clone());
        acknowledgement.await?;
        Ok(Some(AuditedReviewSelection { record, metadata }))
    }
}
