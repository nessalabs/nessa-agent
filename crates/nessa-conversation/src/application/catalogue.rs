use super::{
    AccessAction, AccessAsk, AccessDecision, AccessDenial, AccessResource, AccessSubject,
    ConversationAccessPolicyEvaluator, ConversationFuture, Reader, RequestShape,
};
use crate::domain::{Capabilities, Conversation};
use nessa_auth_ports::{
    domain::AppNamespace, domain::Owner, domain::OwnerRef, domain::PrincipalId,
};
use nessa_conversation_core::ConversationId;
use nessa_session_view::domain::ConversationSummary;
use nessa_sync::replication::catalogue::ManifestRequest;
use std::collections::HashMap;
use std::sync::Arc;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CatalogueHead {
    pub incarnation: String,
    pub revision: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CatalogueKey {
    pub creation: u64,
    pub id: ConversationId,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CatalogueDescriptor {
    pub key: CatalogueKey,
    pub revision: u64,
    pub deleted: bool,
    pub app_namespace: AppNamespace,
    pub held: Option<Capabilities>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CataloguePage {
    pub entries: Vec<CatalogueDescriptor>,
    pub has_more: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CataloguePageRequest {
    pub owner: Owner,
    pub reader: Reader,
    pub manifest: ManifestRequest,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CatalogueValue {
    pub descriptor: CatalogueDescriptor,
    pub conversation: Conversation,
    pub summary: Option<ConversationSummary>,
}

pub trait ConversationCatalogue: Send + Sync {
    fn head(&self, owner: &Owner, reader: &Reader) -> ConversationFuture<'_, CatalogueHead>;
    fn page(&self, request: CataloguePageRequest) -> ConversationFuture<'_, CataloguePage>;
    fn resolve(
        &self,
        owner: &Owner,
        reader: &Reader,
        incarnation: &str,
        id: &ConversationId,
    ) -> ConversationFuture<'_, Option<CatalogueValue>>;
}

#[derive(Clone)]
pub struct CatalogueEntryAccess {
    policy: Arc<dyn ConversationAccessPolicyEvaluator>,
    signed_in_as: PrincipalId,
}

impl CatalogueEntryAccess {
    pub fn new(
        policy: Arc<dyn ConversationAccessPolicyEvaluator>,
        signed_in_as: PrincipalId,
    ) -> Self {
        Self {
            policy,
            signed_in_as,
        }
    }

    pub fn reading<'a>(
        &'a self,
        owner: &'a Owner,
        receiver: &'a str,
        reader: &'a Reader,
    ) -> CatalogueEntryAdmission<'a> {
        CatalogueEntryAdmission {
            access: self,
            owner,
            receiver,
            reader,
            decided: HashMap::new(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CatalogueEntryAnswer {
    Shown,
    Dropped,
    Undecided,
}

pub struct CatalogueEntryAdmission<'a> {
    access: &'a CatalogueEntryAccess,
    owner: &'a Owner,
    receiver: &'a str,
    reader: &'a Reader,
    decided: HashMap<(AppNamespace, bool, Option<Capabilities>), CatalogueEntryAnswer>,
}

impl CatalogueEntryAdmission<'_> {
    pub fn admits(&mut self, entry: &CatalogueDescriptor) -> CatalogueEntryAnswer {
        let key = (entry.app_namespace.clone(), entry.deleted, entry.held);
        let answer = match self.decided.get(&key) {
            Some(answer) => *answer,
            None => {
                let answer = self.decide(entry);
                self.decided.insert(key, answer);
                answer
            }
        };
        if answer == CatalogueEntryAnswer::Dropped {
            tracing::warn!(
                conversation = %entry.key.id,
                receiver = self.receiver,
                held = ?entry.held,
                deleted = entry.deleted,
                "the access policy refused a catalogue entry its grant index returned; it is left out"
            );
        }
        answer
    }

    fn decide(&self, entry: &CatalogueDescriptor) -> CatalogueEntryAnswer {
        let organization = self.owner.organization();
        let subject = if matches!(self.reader, Reader::OwnerPhone(_)) {
            AccessSubject::Person {
                organization,
                principal: &self.access.signed_in_as,
                app_namespace: &AppNamespace::DEFAULT,
            }
        } else {
            let binding_owner = match self.owner.subject() {
                OwnerRef::Person(owner) => owner,
                OwnerRef::Group(_) => return CatalogueEntryAnswer::Dropped,
            };
            AccessSubject::PairedReader {
                organization,
                signed_in_as: &self.access.signed_in_as,
                binding_owner,
                receiver: self.receiver,
            }
        };
        let ask = AccessAsk {
            subject,
            action: if matches!(self.reader, Reader::OwnerPhone(_)) {
                AccessAction::Locate
            } else {
                AccessAction::CatalogueEntry
            },
            resource: AccessResource::Conversation {
                id: None,
                owner: self.owner,
                app_namespace: &entry.app_namespace,
                deleted: entry.deleted,
                created_by: None,
                project_lead: None,
                asked_of: None,
                agent: None,
                made_for: None,
                full_access: false,
                decision_helper: false,
            },
            held: entry.held,
            request: RequestShape::default(),
            target: None,
        };
        match self.access.policy.evaluate(&ask) {
            AccessDecision::Allow { .. } => CatalogueEntryAnswer::Shown,
            AccessDecision::Deny(AccessDenial::Unavailable) => CatalogueEntryAnswer::Undecided,
            AccessDecision::Deny(denial) => {
                tracing::debug!(?denial, "a catalogue entry was refused");
                CatalogueEntryAnswer::Dropped
            }
        }
    }
}
