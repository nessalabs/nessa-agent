use std::future::Future;
use std::sync::{Arc, Mutex};

use super::{
    chat_access::ChatAccess,
    socket::{admission_code, admit_grant, admit_now},
    state::ProductRouteState,
};
use crate::conversation::application::{
    binding_of, load_conversation, paired_owner_may, AccessAction, AccessAsk, AccessDecision,
    AccessDenial, AccessResource, AccessSubject, OwnerAccess, PrincipalRecordScope,
    RecordReadLease, RecordReadValue, RequestShape, ShareTarget,
};
use crate::conversation::domain::Conversation;
use crate::webhooks::application::validate_target_snapshot;
use crate::webhooks::infrastructure::WebhookRuntime;
use nessa_auth::{
    application::{
        authorization::AuthorizeAction,
        ports::{AccessAdmission, AccessHold, AccessReader, Decision},
        session::AuthenticatedSession,
    },
    domain::{Action, CredentialId, IssuanceCause, OwnerRef},
};
use nessa_contract_sessions::methods::names;
use nessa_contract_sessions::shapes::{
    ConversationRecordsHeadResult, ConversationWebhookCursorResult, ConversationWebhookResetResult,
};
use nessa_gateway_frame::Caller;
use nessa_product_values::shapes::{ConversationErrorCode, RecordScope};
use nessa_product_values::Applied;
use nessa_session_view::domain::ConversationId;
use nessa_sync::replication::domain::Scope;
use nessa_webhooks::{
    application::OutboxError,
    infrastructure::{ResetCommand, ResetReceipt, ResetSnapshot},
};
use uuid::Uuid;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WebhookRefused {
    pub code: &'static str,
    pub applied: Applied,
}

impl From<&'static str> for WebhookRefused {
    fn from(code: &'static str) -> Self {
        Self {
            code,
            applied: Applied::No,
        }
    }
}

const UNKNOWN: WebhookRefused = WebhookRefused {
    code: "temporarily_unavailable",
    applied: Applied::Unknown,
};

impl ChatAccess {
    fn webhooks(&self) -> Result<Arc<WebhookRuntime>, WebhookRefused> {
        let runtime = self.state().accounts.webhooks.clone();
        Ok(runtime.ok_or(ConversationErrorCode::ConversationsNotConfigured.as_str())?)
    }

    async fn retained<T, F>(
        &self,
        run: impl FnOnce(ProductRouteState, Arc<WebhookRuntime>) -> F,
    ) -> Result<T, WebhookRefused>
    where
        T: Send + 'static,
        F: Future<Output = Result<T, WebhookRefused>> + Send + 'static,
    {
        let runtime = self.webhooks()?;
        let work = run(self.state().clone(), runtime.clone());
        let kept = runtime.retain_grant(false, async move { Ok(work.await) });
        kept.await.unwrap_or(Err(UNKNOWN))
    }

    pub async fn webhook_place(
        &self,
        caller: &Caller,
        credential: CredentialId,
        chat: ConversationId,
        with_source_head: bool,
    ) -> Result<ConversationWebhookCursorResult, WebhookRefused> {
        let session = caller.session().clone();
        self.retained(move |state, runtime| async move {
            let asked = Asked {
                method: names::CONVERSATION_WEBHOOK_CURSOR,
                canonical: with_source_head,
                action: AccessAction::Shares,
            };
            let admitted = admit(&state, &runtime, &session, asked, credential, chat).await?;
            place(&state, &runtime, admitted, with_source_head).await
        })
        .await
    }

    pub async fn restart_webhook(
        &self,
        caller: &Caller,
        credential: CredentialId,
        chat: ConversationId,
        request: Uuid,
    ) -> Result<ConversationWebhookResetResult, WebhookRefused> {
        let session = caller.session().clone();
        self.retained(move |state, runtime| async move {
            let asked = Asked {
                method: names::CONVERSATION_WEBHOOK_RESET,
                canonical: true,
                action: AccessAction::Share,
            };
            let admitted = admit(&state, &runtime, &session, asked, credential, chat).await?;
            restart(&state, &runtime, admitted, request).await
        })
        .await
    }
}

struct Asked {
    method: &'static str,
    canonical: bool,
    action: AccessAction,
}

struct Admitted {
    session: AuthenticatedSession,
    hold: AccessHold,
    record: Conversation,
    snapshot: ResetSnapshot,
    credential: CredentialId,
    expires_at_ms: Option<u64>,
}

async fn admit(
    state: &ProductRouteState,
    runtime: &WebhookRuntime,
    session: &AuthenticatedSession,
    asked: Asked,
    credential: CredentialId,
    conversation: ConversationId,
) -> Result<Admitted, &'static str> {
    let hold = runtime
        .credentials()
        .hold(session.context().credential_id())
        .await
        .map_err(admission_code)?;
    let session = admit_now(state, session, asked.method).await?;
    if asked.canonical {
        admit_grant(state, &session, "sessions.history").await?;
    }
    for &action in if asked.canonical {
        &["sessions.manage", "sessions.history"][..]
    } else {
        &["sessions.manage"][..]
    } {
        let decision = AuthorizeAction {
            access: runtime.credentials(),
            clock: state.clock.as_ref(),
            policy: state.policy.as_ref(),
        }
        .execute(
            &session,
            &Action::new(action).map_err(|_| "invalid_request")?,
            &state.gateway,
        )
        .await
        .map_err(admission_code)?;
        if decision != Decision::Allow {
            return Err("forbidden");
        }
    }
    let (receivers, conversations, grants) = state
        .reads
        .passive_read
        .as_ref()
        .ok_or("conversations_not_configured")?;
    let policy = state
        .reads
        .conversation_access
        .as_deref()
        .ok_or("temporarily_unavailable")?;
    let binding = binding_of(receivers.as_ref(), session.context()).await;
    if let Some(binding) = binding.map_err(|_| "forbidden")? {
        let may = paired_owner_may(
            conversations.as_ref(),
            grants.as_ref(),
            policy,
            &binding,
            session.context().principal_id(),
            asked.action,
            &conversation,
        );
        if !may.await {
            return Err("forbidden");
        }
    }
    let record = load_conversation(conversations.as_ref(), &conversation)
        .await
        .map_err(|_| "temporarily_unavailable")?
        .ok_or("conversation_not_found")?;
    OwnerAccess::new(policy)
        .admit_to(
            if asked.canonical {
                AccessAction::Act
            } else {
                AccessAction::Shares
            },
            &record,
            session.context().organization_id(),
            session.context().principal_id(),
        )
        .map_err(|_| "forbidden")?;
    let snapshot = runtime
        .store()
        .reset_snapshot(credential.clone(), conversation)
        .await
        .map_err(store_error)?;
    let followed = &snapshot.registration.target;
    let owned_by_target = match record.owner().subject() {
        OwnerRef::Person(owner) => owner == &followed.owner,
        OwnerRef::Group(_) => false,
    };
    if !owned_by_target || &followed.organization != record.organization() {
        return Err("forbidden");
    }
    let target = runtime
        .credentials()
        .read(&credential)
        .await
        .map_err(|_| "temporarily_unavailable")?;
    let now = state.clock.unix_seconds();
    validate_target_snapshot(&target, followed, &state.gateway, now).map_err(|_| "forbidden")?;
    if target.origin.cause() != IssuanceCause::WebhookIssue
        || target.credential.issued_at() != snapshot.issued_at_ms / 1000
    {
        return Err("forbidden");
    }
    if matches!(asked.action, AccessAction::Share) {
        let ask = AccessAsk {
            subject: AccessSubject::Person {
                organization: session.context().organization_id(),
                principal: session.context().principal_id(),
                app_namespace: session.context().app_namespace(),
            },
            action: AccessAction::Share,
            resource: AccessResource::of(&record),
            held: None,
            request: RequestShape::default(),
            target: Some(ShareTarget {
                organization: &followed.organization,
                binding_owner: &followed.owner,
                grants: target.credential.grants(),
                gateway: &state.gateway,
            }),
        };
        match policy.evaluate(&ask) {
            AccessDecision::Allow { .. } => {}
            AccessDecision::Deny(AccessDenial::Unavailable) => {
                return Err("temporarily_unavailable")
            }
            AccessDecision::Deny(_) => return Err("forbidden"),
        }
    }
    let held = &hold.snapshot.credential;
    if !held.is_valid_at(state.clock.unix_seconds()) {
        return Err("unauthorized");
    }
    let expires_at_ms = held
        .expires_at()
        .into_iter()
        .chain(session.expires_at())
        .chain(target.credential.expires_at())
        .min()
        .map(|seconds| seconds.saturating_mul(1000));
    Ok(Admitted {
        session,
        hold,
        record,
        snapshot,
        credential,
        expires_at_ms,
    })
}

async fn place(
    state: &ProductRouteState,
    runtime: &WebhookRuntime,
    admitted: Admitted,
    with_source_head: bool,
) -> Result<ConversationWebhookCursorResult, WebhookRefused> {
    let cursor = &admitted.snapshot.cursor;
    let held = Arc::new(Mutex::new(admitted.hold));
    let newest = if with_source_head {
        let registration = admitted.snapshot.registration.id;
        let (record, session) = (&admitted.record, &admitted.session);
        let of = owner_scope(registration, &cursor.scope, record, session)?;
        let read = runtime.owner_head(of, RecordReadLease::new(held.clone()));
        Some(read.await.map_err(|_| "temporarily_unavailable")?)
    } else {
        None
    };
    let expired = |expiry| state.clock.unix_milliseconds() >= expiry;
    if newest.is_some() && admitted.expires_at_ms.is_some_and(expired) {
        return Err("unauthorized".into());
    }
    let observed_source_head = match newest.as_ref().map(|read| &read.value) {
        Some(RecordReadValue::Head(head)) => Some(ConversationRecordsHeadResult {
            scope: scope(&head.scope),
            head: head.head.to_string(),
        }),
        None => None,
        Some(_) => return Err("temporarily_unavailable".into()),
    };
    let frozen = cursor.reset.filter(|_| cursor.reset_required);
    Ok(ConversationWebhookCursorResult {
        observed_source_head,
        scope: scope(&cursor.scope),
        position: cursor.position.to_string(),
        reset_required: cursor.reset_required,
        request_id: frozen.map(|request| request.to_string()),
    })
}

async fn restart(
    state: &ProductRouteState,
    runtime: &WebhookRuntime,
    admitted: Admitted,
    request: Uuid,
) -> Result<ConversationWebhookResetResult, WebhookRefused> {
    let Admitted {
        session,
        hold,
        record,
        snapshot,
        credential,
        expires_at_ms,
    } = admitted;
    let held = Arc::new(Mutex::new(hold));
    let registration = snapshot.registration.id;
    let actor = session.context().principal_id().clone();
    let earlier = runtime
        .store()
        .reset_receipt(
            request,
            registration,
            credential.clone(),
            snapshot.issued_at_ms,
            actor.clone(),
            record.id().clone(),
        )
        .await
        .map_err(store_error)?;
    let kept = earlier.is_some();
    let (observed, reading) = match earlier {
        Some(receipt) => (receipt.scope, None),
        None if !snapshot.cursor.reset_required || snapshot.cursor.reset != Some(request) => {
            return Err("invalid_request".into());
        }
        None => {
            let of = owner_scope(registration, &snapshot.cursor.scope, &record, &session)?;
            let read = runtime.owner_head(of, RecordReadLease::new(held.clone()));
            let read = read.await.map_err(|_| "temporarily_unavailable")?;
            let RecordReadValue::Head(head) = &read.value else {
                return Err("temporarily_unavailable".into());
            };
            (head.scope.clone(), Some(read))
        }
    };
    let receipt = runtime
        .store()
        .reset_source(ResetCommand {
            request,
            registration,
            credential,
            issued_at_ms: snapshot.issued_at_ms,
            actor,
            conversation: record.id().clone(),
            expected: snapshot.cursor,
            observed,
            at_ms: state.clock.unix_milliseconds(),
            authority_expires_at_ms: expires_at_ms,
        })
        .await
        .map_err(|error| not_restarted(error, kept))?;
    drop(reading);
    drop(held);
    Ok(restarted(receipt))
}

fn not_restarted(error: OutboxError, kept: bool) -> WebhookRefused {
    let certain = matches!(error, OutboxError::Conflict | OutboxError::ResetRequired);
    WebhookRefused {
        code: store_error(error),
        applied: if certain && !kept {
            Applied::No
        } else {
            Applied::Unknown
        },
    }
}

fn store_error(error: OutboxError) -> &'static str {
    match error {
        OutboxError::Conflict | OutboxError::ResetRequired => "invalid_request",
        _ => "temporarily_unavailable",
    }
}
fn scope(value: &Scope) -> RecordScope {
    RecordScope {
        receiver: value.receiver().as_str().to_owned(),
        origin: value.origin().as_str().to_owned(),
        stream: value.stream().as_str().to_owned(),
        incarnation: value.incarnation().as_str().to_owned(),
        schema: value.schema().as_str().to_owned(),
        access_epoch: value.access_epoch().as_str().to_owned(),
    }
}
fn restarted(receipt: ResetReceipt) -> ConversationWebhookResetResult {
    ConversationWebhookResetResult {
        request_id: receipt.request.to_string(),
        receipt_id: receipt.receipt.to_string(),
        scope: scope(&receipt.scope),
        position: "0".into(),
        applied_at_ms: receipt.at_ms,
    }
}

fn owner_scope(
    registration: Uuid,
    checkpoint: &Scope,
    record: &Conversation,
    session: &AuthenticatedSession,
) -> Result<PrincipalRecordScope, &'static str> {
    let epoch = checkpoint
        .access_epoch()
        .as_str()
        .strip_prefix("epoch-")
        .and_then(|e| e.parse().ok())
        .ok_or("temporarily_unavailable")?;
    Ok(PrincipalRecordScope::new(
        registration,
        session.context().principal_id().clone(),
        record.organization().clone(),
        match record.owner().subject() {
            OwnerRef::Person(owner) => owner.clone(),
            OwnerRef::Group(_) => return Err("forbidden"),
        },
        record.id().clone(),
        epoch,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spec_sessarea_095_a_place_kept_as_restarted_is_never_said_to_be_untouched() {
        for (kept, applied) in [(false, Applied::No), (true, Applied::Unknown)] {
            let refused = not_restarted(OutboxError::Conflict, kept);
            assert_eq!(refused.code, "invalid_request");
            assert_eq!(refused.applied, applied);
        }
    }
}
