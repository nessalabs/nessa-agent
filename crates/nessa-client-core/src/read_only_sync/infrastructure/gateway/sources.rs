//! Private core facades share the admitted session and retain one typed outcome.
use super::session::{CommandExchange, RpcKind, Session};
use crate::read_only_sync::application::{
    follow::{Subscribed, Wait},
    GatewayAttempt, GatewayError, GatewayOutcome, SubscriptionRefusal,
};
use nessa_auth::domain::{OrganizationId, Owner, PrincipalId};
use nessa_protocol::conversation::{
    domain::ConversationId,
    read_scope::{
        check_catalogue_scope_identity, check_granted_catalogue_scope, validate_catalogue_selector,
        validate_record_selector, CatalogueReadScope, ReceiverReadScope,
    },
};
use nessa_protocol::product::generated::{
    product_method, CatalogueManifestRequest, ConversationCatalogueHeadParams,
    ConversationCatalogueHeadResult, ConversationCatalogueManifestParams,
    ConversationCatalogueManifestResult, ConversationCatalogueResolveParams,
    ConversationCatalogueResolveResult, ConversationRecordsHeadParams,
    ConversationRecordsHeadResult, ConversationRecordsPageParams, ConversationRecordsPageResult,
    ConversationSubscribeParams,
};
use nessa_protocol::product::{catalogue_read, passive_read::ReadWireError, record_read};
use nessa_protocol::product_contract::generated::{
    CatalogueReadErrorCode, ConversationErrorCode, RecordReadErrorCode,
};
use nessa_sdk::infrastructure::session_storage::physical_record_schema;
use nessa_sync::replication::{
    application::{Access, RecordSource, ScopeAuthorizer, SourceError},
    catalogue::{
        validate_catalogue_pass, validate_manifest, validate_manifest_request, validate_resolved,
        CataloguePass, CatalogueSource, CatalogueSourceError, ManifestEntry, ManifestPage,
        ManifestRequest, ResolvedEntry, MAX_CATALOGUE_ENTRIES,
    },
    domain::{Id, Page, PageRequest, Scope},
};
use serde::{de::DeserializeOwned, Serialize};
use std::{
    cell::RefCell,
    panic::{catch_unwind, AssertUnwindSafe},
    rc::Rc,
};

#[derive(Clone)]
enum Target {
    Record(ConversationId),
    Catalogue(CatalogueReader),
}

/// Who reads a catalogue, which decides how its scope is checked.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum CatalogueReader {
    /// A device: its session's principal is the owner whose catalogue it
    /// reads, so the scope must name exactly that owner's stream.
    Owner,
    /// A peer gateway: the answering gateway bound its receiver to one of
    /// its own owners, whom the reader cannot name. The scope must be some
    /// owner's catalogue for this receiver and epoch; the retained cache
    /// keeps the stream it first read.
    Granted,
}
#[derive(Clone)]
struct GatewaySource {
    session: Rc<RefCell<Session>>,
    receiver: Id,
    epoch: u64,
    target: Target,
    descriptors: Option<(CataloguePass, Vec<ManifestEntry>)>,
}
/// Factory publishes paired facades, never a second connection/admission owner.
pub(crate) struct GatewayConnection(pub(super) Rc<RefCell<Session>>);
impl GatewayConnection {
    pub(crate) fn new(session: Session) -> Self {
        Self(Rc::new(RefCell::new(session)))
    }
    #[cfg(feature = "joined-record-pilot")]
    pub(crate) fn is_connected(&self) -> bool {
        self.0
            .try_borrow()
            .is_ok_and(|session| session.is_connected())
    }

    pub(crate) fn into_session(self) -> Result<Session, GatewayError> {
        Rc::try_unwrap(self.0)
            .map(RefCell::into_inner)
            .map_err(|_| GatewayError::Busy)
    }
    /// One product command on the admitted session. A typed refusal leaves the
    /// connection up; a lost exchange closes it.
    pub(crate) fn command<T: Serialize>(
        &self,
        method: &str,
        params: &T,
    ) -> Result<serde_json::Value, CommandExchange> {
        let mut session = self
            .0
            .try_borrow_mut()
            .map_err(|_| CommandExchange::Lost(GatewayError::Busy))?;
        if let Err(error) = session.begin() {
            return Err(CommandExchange::Lost(error));
        }
        let result = session.product_command(method, params);
        if session.finish().is_err() {
            return Err(CommandExchange::Lost(GatewayError::Transport));
        }
        result
    }
    pub(crate) fn begin(&self) -> Result<u64, GatewayError> {
        self.0
            .try_borrow_mut()
            .map_err(|_| GatewayError::Busy)?
            .begin()
    }
    pub(crate) fn finish(&self) -> Result<GatewayOutcome, GatewayError> {
        self.0
            .try_borrow_mut()
            .map_err(|_| GatewayError::Busy)?
            .finish()
    }
    /// The calling thread owns callback completion and socket failure cleanup.
    pub(crate) fn run<R>(
        &self,
        execute: impl FnOnce() -> R,
    ) -> Result<GatewayAttempt<R>, GatewayError> {
        self.begin()?;
        let result = match catch_unwind(AssertUnwindSafe(execute)) {
            Ok(value) => Some(value),
            Err(_) => {
                self.0.borrow_mut().fail(GatewayError::DriverPanicked);
                None
            }
        };
        Ok(GatewayAttempt {
            result,
            outcome: self.finish()?,
        })
    }
    /// Subscribe to `conversation` and take its first frame, as one
    /// operation. The subscription is not bound to a receiver: the gateway
    /// admits it on this session's credential and the conversation's share.
    pub(crate) fn subscribe(
        &self,
        conversation: &ConversationId,
    ) -> Result<Subscribed, GatewayError> {
        let params = ConversationSubscribeParams {
            conversation_id: conversation.to_string(),
            after: None,
        };
        let attempt = self.run(|| {
            let mut session = self.0.try_borrow_mut().map_err(|_| GatewayError::Busy)?;
            let subscription = session.subscribe(&params)?;
            let first = session.wait_view()?;
            Ok((subscription, first))
        })?;
        let operation = attempt.outcome.operation;
        settled(attempt).map(|(subscription, first)| Subscribed {
            subscription,
            operation,
            first,
        })
    }
    /// Open the grant subscription and keep frames that arrived with the reply.
    pub(crate) fn subscribe_grants(
        &self,
        after: Option<&nessa_protocol::product::generated::GrantStreamCursor>,
        request_live_page: bool,
    ) -> Result<bool, GatewayError> {
        let open = |request_live_page: bool| {
            let params = nessa_protocol::product::generated::GrantsSubscribeParams {
                after: after.map(
                    |cursor| nessa_protocol::product::generated::GrantStreamCursor {
                        incarnation: cursor.incarnation.clone(),
                        position: cursor.position.clone(),
                    },
                ),
                request_live_page: request_live_page.then_some(true),
            };
            settled(self.run(|| {
                self.0
                    .try_borrow_mut()
                    .map_err(|_| GatewayError::Busy)?
                    .subscribe_grants(&params)
            })?)
        };
        match open(request_live_page) {
            Err(GatewayError::Subscription(SubscriptionRefusal::Conversation(
                ConversationErrorCode::InvalidRequest,
            ))) if request_live_page => open(false),
            result => result,
        }
    }
    /// The next grant frame or the subscription's end, as its own operation.
    pub(crate) fn grant_page(
        &self,
        snapshot_id: &str,
        after: Option<&nessa_protocol::product::generated::GrantStreamCursor>,
    ) -> Result<(), GatewayError> {
        let id = self
            .0
            .try_borrow()
            .map_err(|_| GatewayError::Busy)?
            .grant_subscription()
            .ok_or(GatewayError::Busy)?;
        let params = nessa_protocol::product::generated::GrantsPageParams {
            subscription_id: id,
            snapshot_id: snapshot_id.to_owned(),
            after: after.map(
                |cursor| nessa_protocol::product::generated::GrantStreamCursor {
                    incarnation: cursor.incarnation.clone(),
                    position: cursor.position.clone(),
                },
            ),
        };
        settled(self.run(|| {
            self.0
                .try_borrow_mut()
                .map_err(|_| GatewayError::Busy)?
                .grant_page(&params)
        })?)
    }
    /// One grant frame, or `None` when the feed is idle. The socket stays up.
    pub(crate) fn poll_grant(
        &self,
        wait_ms: u64,
    ) -> Result<Option<super::session::GrantDelivery>, GatewayError> {
        settled(self.run(|| {
            self.0
                .try_borrow_mut()
                .map_err(|_| GatewayError::Busy)?
                .poll_grant(wait_ms)
        })?)
    }
    /// One chat view, or `None` when that feed is idle. The socket stays up.
    pub(crate) fn poll_view(&self, wait_ms: u64) -> Result<Option<Wait>, GatewayError> {
        settled(self.run(|| {
            self.0
                .try_borrow_mut()
                .map_err(|_| GatewayError::Busy)?
                .poll_view(wait_ms)
        })?)
    }
    /// Wait for the subscription's next view or end as its own operation.
    pub(crate) fn wait_view(&self) -> Result<Wait, GatewayError> {
        settled(self.run(|| {
            self.0
                .try_borrow_mut()
                .map_err(|_| GatewayError::Busy)?
                .wait_view()
        })?)
    }
    pub(crate) fn records(
        &self,
        receiver: Id,
        epoch: u64,
        conversation: ConversationId,
    ) -> RecordGatewaySource {
        RecordGatewaySource(GatewaySource {
            session: self.0.clone(),
            receiver,
            epoch,
            target: Target::Record(conversation),
            descriptors: None,
        })
    }
    pub(crate) fn catalogue(
        &self,
        receiver: Id,
        epoch: u64,
        reader: CatalogueReader,
    ) -> CatalogueGatewaySource {
        CatalogueGatewaySource(GatewaySource {
            session: self.0.clone(),
            receiver,
            epoch,
            target: Target::Catalogue(reader),
            descriptors: None,
        })
    }
}
/// One operation's value, or the first failure the operation retained.
pub(super) fn settled<R>(
    attempt: GatewayAttempt<Result<R, GatewayError>>,
) -> Result<R, GatewayError> {
    match (attempt.result, attempt.outcome.failure) {
        (_, Some(failure)) => Err(failure),
        (Some(result), None) => result,
        (None, None) => Err(GatewayError::DriverPanicked),
    }
}
impl GatewaySource {
    fn authorizer(&self) -> GatewayAuthorizer {
        GatewayAuthorizer(GatewaySource {
            session: self.session.clone(),
            receiver: self.receiver.clone(),
            epoch: self.epoch,
            target: self.target.clone(),
            descriptors: None,
        })
    }
    pub(crate) fn discover(&mut self) -> Result<(Scope, u64), GatewayError> {
        let result = self.discover_inner();
        result.map_err(|error| self.fail(error))
    }
    fn fail(&self, error: GatewayError) -> GatewayError {
        if let Ok(mut session) = self.session.try_borrow_mut() {
            session.fail(error);
        }
        error
    }
    fn rpc<T: Serialize, R: DeserializeOwned>(
        &self,
        method: &str,
        params: &T,
        kind: RpcKind,
    ) -> Result<R, GatewayError> {
        let value = self
            .session
            .try_borrow_mut()
            .map_err(|_| GatewayError::Busy)?
            .rpc(method, params, kind)?;
        serde_json::from_value(value).map_err(|_| self.fail(GatewayError::Protocol))
    }
    fn discover_inner(&self) -> Result<(Scope, u64), GatewayError> {
        let (scope, head) = match &self.target {
            Target::Record(conversation) => {
                let wire: ConversationRecordsHeadResult = self.rpc(
                    product_method::CONVERSATION_RECORDS_HEAD,
                    &ConversationRecordsHeadParams {
                        conversation_id: conversation.to_string(),
                        receiver_id: self.receiver.as_str().to_owned(),
                        access_epoch: self.epoch.to_string(),
                    },
                    RpcKind::Record,
                )?;
                record_read::decode_head(wire).map_err(wire_error)?
            }
            Target::Catalogue(_) => {
                let wire: ConversationCatalogueHeadResult = self.rpc(
                    product_method::CONVERSATION_CATALOGUE_HEAD,
                    &ConversationCatalogueHeadParams {
                        receiver_id: self.receiver.as_str().to_owned(),
                        access_epoch: self.epoch.to_string(),
                    },
                    RpcKind::Catalogue,
                )?;
                catalogue_read::decode_head(wire).map_err(wire_error)?
            }
        };
        self.check_scope(&scope)?;
        Ok((scope, head))
    }
    fn check_scope(&self, scope: &Scope) -> Result<(), GatewayError> {
        let session = self.session.try_borrow().map_err(|_| GatewayError::Busy)?;
        let ready = session.ready();
        let organization_id =
            OrganizationId::new(&ready.organization_id).map_err(|_| GatewayError::Protocol)?;
        let owner_id = PrincipalId::new(&ready.principal_id).map_err(|_| GatewayError::Protocol)?;
        let owner = Owner::person(organization_id, owner_id);
        if scope.origin().as_str() != ready.gateway_id {
            return Err(GatewayError::Correlation);
        }
        match &self.target {
            Target::Record(conversation) => {
                let admitted = ReceiverReadScope {
                    receiver_id: self.receiver.as_str().to_owned(),
                    owner,
                    conversation_id: conversation.clone(),
                    access_epoch: self.epoch,
                };
                validate_record_selector(&admitted, scope)
                    .map_err(|_| GatewayError::Correlation)?;
                if scope.schema() != &physical_record_schema() {
                    return Err(GatewayError::Correlation);
                }
            }
            Target::Catalogue(CatalogueReader::Granted) => {
                check_granted_catalogue_scope(self.receiver.as_str(), self.epoch, scope)
                    .map_err(|_| GatewayError::Correlation)?;
            }
            Target::Catalogue(CatalogueReader::Owner) => {
                let admitted = CatalogueReadScope {
                    receiver_id: self.receiver.as_str().to_owned(),
                    owner: owner.clone(),
                    access_epoch: self.epoch,
                };
                validate_catalogue_selector(&admitted, scope)
                    .map_err(|_| GatewayError::Correlation)?;
                check_catalogue_scope_identity(&owner, scope)
                    .map_err(|_| GatewayError::Correlation)?;
            }
        }
        Ok(())
    }
}
impl ScopeAuthorizer for GatewaySource {
    fn authorize(&mut self, _requested: &Scope) -> Access {
        match self.discover() {
            Ok((actual, _)) => Access::Allowed(actual),
            Err(
                GatewayError::Record(
                    RecordReadErrorCode::Unauthorized | RecordReadErrorCode::Forbidden,
                )
                | GatewayError::Catalogue(
                    CatalogueReadErrorCode::Unauthorized | CatalogueReadErrorCode::Forbidden,
                ),
            ) => Access::Denied,
            Err(_) => Access::Unverifiable,
        }
    }
}
impl RecordSource for GatewaySource {
    fn head(&mut self, scope: &Scope) -> Result<u64, SourceError> {
        let (actual, head) = self.discover().map_err(record_error)?;
        if &actual != scope {
            self.fail(GatewayError::ScopeChanged);
            return Err(SourceError::IdentityChanged);
        }
        Ok(head)
    }
    fn page(&mut self, request: &PageRequest) -> Result<Page, SourceError> {
        let result = (|| {
            self.check_scope(&request.scope)?;
            let wire = record_read::wire_request(request);
            record_read::decode_page_request(&wire).map_err(|_| GatewayError::InvalidRequest)?;
            let wire: ConversationRecordsPageResult = self.rpc(
                product_method::CONVERSATION_RECORDS_PAGE,
                &ConversationRecordsPageParams {
                    request: wire,
                    conversation_id: match &self.target {
                        Target::Record(conversation) => conversation.to_string(),
                        Target::Catalogue(_) => return Err(GatewayError::Correlation),
                    },
                    access_epoch: self.epoch.to_string(),
                },
                RpcKind::Record,
            )?;
            record_read::decode_page_result(wire, request).map_err(wire_error)
        })();
        result.map_err(|error| record_error(self.fail(error)))
    }
}
impl CatalogueSource for GatewaySource {
    fn head(&mut self, scope: &Scope) -> Result<u64, CatalogueSourceError> {
        let (actual, head) = self.discover().map_err(catalogue_error)?;
        if &actual != scope {
            self.fail(GatewayError::ScopeChanged);
            return Err(CatalogueSourceError::IdentityChanged);
        }
        Ok(head)
    }
    fn manifest(
        &mut self,
        request: &ManifestRequest,
    ) -> Result<ManifestPage, CatalogueSourceError> {
        let result = (|| {
            validate_manifest_request(request, MAX_CATALOGUE_ENTRIES)
                .map_err(|_| GatewayError::InvalidRequest)?;
            self.check_scope(&request.pass.scope)?;
            let wire: ConversationCatalogueManifestResult = self.rpc(
                product_method::CONVERSATION_CATALOGUE_MANIFEST,
                &ConversationCatalogueManifestParams {
                    access_epoch: self.epoch.to_string(),
                    request: CatalogueManifestRequest {
                        pass: catalogue_read::wire_pass(&request.pass),
                        max_entries: request.max_entries as u64,
                    },
                },
                RpcKind::Catalogue,
            )?;
            let page = catalogue_read::decode_manifest_result(wire).map_err(wire_error)?;
            validate_manifest(request, &page, MAX_CATALOGUE_ENTRIES)
                .map_err(|_| GatewayError::Protocol)?;
            self.descriptors = Some((request.pass.clone(), page.entries.clone()));
            Ok(page)
        })();
        result.map_err(|error| catalogue_error(self.fail(error)))
    }
    fn resolve(
        &mut self,
        pass: &CataloguePass,
        id: &Id,
        maximum: usize,
    ) -> Result<ResolvedEntry, CatalogueSourceError> {
        let result = (|| {
            validate_catalogue_pass(pass).map_err(|_| GatewayError::InvalidRequest)?;
            self.check_scope(&pass.scope)?;
            let (saved_pass, entries) =
                self.descriptors.as_ref().ok_or(GatewayError::Correlation)?;
            if saved_pass != pass {
                return Err(GatewayError::Correlation);
            }
            let descriptor = entries
                .iter()
                .find(|entry| &entry.key.id == id)
                .ok_or(GatewayError::Correlation)?;
            let wire: ConversationCatalogueResolveResult = self.rpc(
                product_method::CONVERSATION_CATALOGUE_RESOLVE,
                &ConversationCatalogueResolveParams {
                    access_epoch: self.epoch.to_string(),
                    pass: catalogue_read::wire_pass(pass),
                    descriptor: catalogue_read::wire_descriptor(descriptor),
                    max_payload_bytes: maximum as u64,
                },
                RpcKind::Catalogue,
            )?;
            let (actual_pass, actual_descriptor, entry) =
                catalogue_read::decode_resolved_result(wire, maximum).map_err(wire_error)?;
            if actual_pass != *pass || actual_descriptor != *descriptor {
                return Err(GatewayError::Correlation);
            }
            validate_resolved(descriptor, &entry, maximum).map_err(|_| GatewayError::Protocol)?;
            Ok(entry)
        })();
        result.map_err(|error| catalogue_error(self.fail(error)))
    }
}
fn wire_error(error: ReadWireError) -> GatewayError {
    match error {
        ReadWireError::ResponseTooLarge => GatewayError::ResponseTooLarge,
        _ => GatewayError::Protocol,
    }
}
fn record_error(error: GatewayError) -> SourceError {
    match error {
        GatewayError::ScopeChanged | GatewayError::Record(RecordReadErrorCode::IdentityChanged) => {
            SourceError::IdentityChanged
        }
        GatewayError::Record(RecordReadErrorCode::HistoryPruned) => SourceError::Pruned,
        GatewayError::Record(RecordReadErrorCode::RecordTooLarge) => SourceError::OversizedRecord,
        GatewayError::InvalidRequest
        | GatewayError::Record(RecordReadErrorCode::InvalidRequest) => SourceError::InvalidRequest,
        _ => SourceError::Unavailable,
    }
}
fn catalogue_error(error: GatewayError) -> CatalogueSourceError {
    match error {
        GatewayError::ScopeChanged
        | GatewayError::Catalogue(CatalogueReadErrorCode::IdentityChanged) => {
            CatalogueSourceError::IdentityChanged
        }
        GatewayError::Catalogue(CatalogueReadErrorCode::OversizedEntry) => {
            CatalogueSourceError::OversizedEntry
        }
        GatewayError::InvalidRequest
        | GatewayError::Catalogue(CatalogueReadErrorCode::InvalidRequest) => {
            CatalogueSourceError::InvalidRequest
        }
        _ => CatalogueSourceError::Unavailable,
    }
}

// Separate facades constrain which source port a target can become.
pub(crate) struct RecordGatewaySource(GatewaySource);
pub(crate) struct CatalogueGatewaySource(GatewaySource);
pub(crate) struct GatewayAuthorizer(GatewaySource);
impl RecordGatewaySource {
    pub(crate) fn discover(&mut self) -> Result<(Scope, u64), GatewayError> {
        self.0.discover()
    }
    pub(crate) fn authorizer(&self) -> GatewayAuthorizer {
        self.0.authorizer()
    }
}
impl CatalogueGatewaySource {
    pub(crate) fn discover(&mut self) -> Result<(Scope, u64), GatewayError> {
        self.0.discover()
    }
    pub(crate) fn authorizer(&self) -> GatewayAuthorizer {
        self.0.authorizer()
    }
}
impl ScopeAuthorizer for GatewayAuthorizer {
    fn authorize(&mut self, scope: &Scope) -> Access {
        self.0.authorize(scope)
    }
}
impl RecordSource for RecordGatewaySource {
    fn head(&mut self, scope: &Scope) -> Result<u64, SourceError> {
        RecordSource::head(&mut self.0, scope)
    }
    fn page(&mut self, request: &PageRequest) -> Result<Page, SourceError> {
        self.0.page(request)
    }
}
impl CatalogueSource for CatalogueGatewaySource {
    fn head(&mut self, scope: &Scope) -> Result<u64, CatalogueSourceError> {
        CatalogueSource::head(&mut self.0, scope)
    }
    fn manifest(
        &mut self,
        request: &ManifestRequest,
    ) -> Result<ManifestPage, CatalogueSourceError> {
        self.0.manifest(request)
    }
    fn resolve(
        &mut self,
        pass: &CataloguePass,
        id: &Id,
        maximum: usize,
    ) -> Result<ResolvedEntry, CatalogueSourceError> {
        self.0.resolve(pass, id, maximum)
    }
}
