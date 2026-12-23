//! Share grants on the socket (issues 704, 707): the paired party a session
//! is, the one question every socket read asks before it reads a
//! conversation or a list, and the one admission of every socket request
//! ([`admit_request`]).
//!
//! What a paired party may do is the conversation access policy's
//! (`ConversationAccessPolicyEvaluator`, ADR 803 step 3): this module names
//! the action a method is ([`paired_action`]), reads the facts the policy is
//! asked with, and maps its answer to a wire code. `conversation.read`,
//! `artifact.read` and every view subscription batch
//! (`subscription::authorize_batch`) ask [`admit_conversation`]; a paired
//! device is admitted to that batch on [`admit_paired_read`];
//! `conversation.list`, `conversation.observe` and every list batch ask
//! [`admit_list`]. A gateway that pairs no device has no receiver binding, so
//! every session is the owner's and reads exactly as before (row G11).
//!
//! ```text
//! paired session ──▶ binding_of (identity, binding lifecycle)
//!   ──▶ paired_facts: the conversation, the grant its receiver holds
//!   ──▶ PairedAccess::admit(action, conversation, role, request shape)
//!         ──▶ Ok | NotFound | Deleted | Forbidden | Unavailable ──▶ wire code
//! ```
use std::sync::Arc;

use super::{conversation::conversation_id, socket::admit_grant, state::ProductRouteState};
use crate::conversation::application::PublishedReview;
use crate::conversation::application::{
    binding_of, load_conversation, paired_facts, AccessAction, AuditedReviewSelection,
    CommandStanding, ConversationAccessPolicyEvaluator, ConversationError, GrantUse,
    GrantedConversationRead, PairedAccess, PairedParty, PairedRefusal, Reader, ReceiverBinding,
    RequestShape, ReviewNoticeAuditCause, ReviewNoticeAuditFailure, SelectReviewNotice,
    SharedRefusal, SharedUse,
};
use nessa_agent_domain::agent_execution::{
    executions::{ExecutionId, GrantInitiator, Initiation},
    permissions::PermissionId,
};
use nessa_auth::application::session::AuthenticatedSession;
use nessa_auth::domain::PrincipalId;
use nessa_protocol::product::generated::action_for_method;
use nessa_protocol::product_contract::generated::ConversationErrorCode;
use nessa_protocol::protocol::RequestFrame;
use nessa_session_view::domain::ConversationId;
use nessa_session_view::read_scope::ReadRefusal;
use nessa_types::permissions::{PAIRED_READER, WORK};

/// The paired receiver this session is bound to, when it is paired.
pub(super) async fn paired_receiver(
    state: &ProductRouteState,
    session: &AuthenticatedSession,
) -> Result<Option<String>, &'static str> {
    Ok(paired_binding(state, session)
        .await?
        .map(|binding| binding.receiver_id))
}

/// The paired party `session` is now, by its receiver binding: `None` for
/// the owner's own surface, or when this gateway keeps no receiver bindings.
pub(super) async fn paired_binding(
    state: &ProductRouteState,
    session: &AuthenticatedSession,
) -> Result<Option<ReceiverBinding>, &'static str> {
    let Some((receivers, _, _)) = state.reads.passive_read.as_ref() else {
        return Ok(None);
    };
    binding_of(receivers.as_ref(), session.context())
        .await
        .map_err(refusal_code)
}

pub(super) async fn reader(
    state: &ProductRouteState,
    session: &AuthenticatedSession,
) -> Result<Reader, &'static str> {
    catalogue_reader(state, session)
        .await
        .map(|scope| scope.reader)
}

/// The reader and authoritative catalogue owner resolved at list admission.
pub(super) struct CatalogueReader {
    pub reader: Reader,
    pub owner: PrincipalId,
    pub policy: Option<Arc<dyn ConversationAccessPolicyEvaluator>>,
}

/// Resolve the reader and the binding's catalogue owner together. A peer's
/// signed-in principal is not substituted for its grantor's identity.
pub(super) async fn catalogue_reader(
    state: &ProductRouteState,
    session: &AuthenticatedSession,
) -> Result<CatalogueReader, &'static str> {
    if let Some(phone) = super::owner_phone::current(state, session).await? {
        let owner = phone.receiver().owner_id.clone();
        return Ok(CatalogueReader {
            reader: Reader::OwnerPhone(Box::new(phone)),
            owner,
            policy: None,
        });
    }
    Ok(match paired_binding(state, session).await? {
        Some(binding) => CatalogueReader {
            reader: Reader::PairedDevice {
                receiver_id: binding.receiver_id,
            },
            owner: binding.owner_id,
            policy: Some(
                state
                    .reads
                    .conversation_access
                    .clone()
                    .ok_or(refusal_code(ReadRefusal::Unverifiable))?,
            ),
        },
        None => CatalogueReader {
            reader: Reader::Owner,
            owner: session.context().principal_id().clone(),
            policy: None,
        },
    })
}

pub(super) async fn library_reader(
    state: &ProductRouteState,
    session: &AuthenticatedSession,
) -> Result<(), &'static str> {
    match catalogue_reader(state, session).await?.reader {
        Reader::Owner => Ok(()),
        _ => Err("forbidden"),
    }
}

/// The access policy a paired party is asked of. It is bound with the
/// receiver bindings; a route holding one without the other cannot decide.
fn access_policy(
    state: &ProductRouteState,
) -> Result<&dyn ConversationAccessPolicyEvaluator, &'static str> {
    state
        .reads
        .conversation_access
        .as_deref()
        .ok_or(refusal_code(ReadRefusal::Unverifiable))
}

/// `binding`'s party, signed in as `session`'s principal.
fn party<'a>(binding: &'a ReceiverBinding, session: &'a AuthenticatedSession) -> PairedParty<'a> {
    PairedParty {
        organization: &binding.organization_id,
        signed_in_as: session.context().principal_id(),
        binding_owner: &binding.owner_id,
        receiver: &binding.receiver_id,
    }
}

/// Paired grant admission stays on its existing policy path. An unpaired
/// result carries the application-owned proof of actual audit acknowledgement.
pub(super) enum ReviewNoticeVisibility {
    Hidden,
    Paired,
    Audited(AuditedReviewSelection),
}

/// Resolve the recipient path; the application owns the complete unpaired
/// checked-metadata/current-authority/Cedar/audit transition.
pub(super) async fn may_see_review(
    state: &ProductRouteState,
    session: &AuthenticatedSession,
    review: &PublishedReview,
) -> Result<ReviewNoticeVisibility, ReviewNoticeAuditFailure> {
    match paired_binding(state, session).await {
        Ok(Some(_)) => {
            let Ok(id) = conversation_id(&review.conversation_id) else {
                return Ok(ReviewNoticeVisibility::Hidden);
            };
            Ok(if admit_conversation(state, session, &id).await.is_ok() {
                ReviewNoticeVisibility::Paired
            } else {
                ReviewNoticeVisibility::Hidden
            })
        }
        Ok(None) => unpaired_may_see_review(state, session, review).await,
        Err(_) => Ok(ReviewNoticeVisibility::Hidden),
    }
}

async fn unpaired_may_see_review(
    state: &ProductRouteState,
    session: &AuthenticatedSession,
    review: &PublishedReview,
) -> Result<ReviewNoticeVisibility, ReviewNoticeAuditFailure> {
    let (Some(conversations), Some(policy), Ok(id)) = (
        state.reads.review_metadata.as_ref(),
        state.reads.conversation_access.as_deref(),
        conversation_id(&review.conversation_id),
    ) else {
        return Ok(ReviewNoticeVisibility::Hidden);
    };
    let auditor = state
        .reads
        .review_auditor
        .as_ref()
        .ok_or(ReviewNoticeAuditFailure::Unavailable)?;
    let (Ok(execution), Ok(permission)) = (
        ExecutionId::new(&review.execution_id),
        PermissionId::new(&review.permission_id),
    ) else {
        return Ok(ReviewNoticeVisibility::Hidden);
    };
    let selection = SelectReviewNotice::new(
        conversations,
        state.access.as_ref(),
        state.clock.as_ref(),
        policy,
        auditor,
    )
    .execute(
        session,
        &id,
        execution,
        permission,
        ReviewNoticeAuditCause::SnapshotRefresh,
    )
    .await?;
    Ok(match selection {
        Some(selection) => ReviewNoticeVisibility::Audited(selection),
        None => ReviewNoticeVisibility::Hidden,
    })
}

/// Admit a paired credential's peek, earlier-turns or subscription read through
/// pairing's grant.
pub(super) async fn admit_paired_read(
    state: &ProductRouteState,
    session: &AuthenticatedSession,
    method: &str,
) -> Result<bool, &'static str> {
    if !matches!(
        method,
        "conversation.peek"
            | "conversation.readEarlier"
            | "conversation.subscribe"
            | "conversation.subscribeEvents"
            | "conversation.list"
            | "conversation.observe"
            | "conversation.subscribeList"
            | "conversation.unsubscribe"
            | "grants.subscribe"
            | "grants.page"
            | "grants.unsubscribe"
    ) {
        return Ok(false);
    }
    if paired_binding(state, session).await?.is_none() {
        return Ok(false);
    }
    match admit_grant(state, session, PAIRING_GRANT).await {
        Ok(()) => Ok(true),
        Err("forbidden") => {
            let own = action_for_method(method).ok_or("unknown_method")?;
            admit_grant(state, session, own).await.map(|()| true)
        }
        Err(code) => Err(code),
    }
}

/// Whether `session` may read conversation `id` (`conversation.read`). An
/// ungranted id answers `conversation_not_found`, as one that does not exist
/// does (row G12).
pub(super) async fn admit_conversation(
    state: &ProductRouteState,
    session: &AuthenticatedSession,
    id: &ConversationId,
) -> Result<Option<GrantedConversationRead>, &'static str> {
    let reader = reader(state, session).await?;
    if let Reader::OwnerPhone(phone) = &reader {
        let Some((_, conversations, _)) = state.reads.passive_read.as_ref() else {
            return Err("temporarily_unavailable");
        };
        let target = load_conversation(conversations.as_ref(), id)
            .await
            .map_err(|_| "temporarily_unavailable")?
            .ok_or("conversation_not_found")?;
        return phone
            .admit_conversation(&target, AccessAction::Read)
            .map(|()| None)
            .map_err(refusal_code);
    }
    let Some(binding) = paired_binding(state, session).await? else {
        return Ok(None);
    };
    let Some((_, conversations, grants)) = state.reads.passive_read.as_ref() else {
        return Ok(None);
    };
    let access = PairedAccess::new(access_policy(state)?, party(&binding, session));
    let (conversation, held) = paired_facts(
        conversations.as_ref(),
        grants.as_ref(),
        &binding.receiver_id,
        id,
    )
    .await
    .map_err(paired_code)?;
    if &binding.owner_id != session.context().principal_id() {
        if let Some(grant) = held {
            return access
                .admit_view(conversation, &binding, grant)
                .map(Some)
                .map_err(paired_code);
        }
    }
    access
        .admit(
            AccessAction::Read,
            &conversation,
            held.as_ref().map(|held| held.capabilities),
            RequestShape::default(),
        )
        .map(|()| None)
        .map_err(paired_code)
}

/// Whether this session is a peer gateway that `grant.artifact_read` admits
/// to `id`. `Ok(None)` is an owner surface or a device signed in as the
/// binding owner: those keep the owner check. A peer signs in as itself, so
/// that check would hide a file the grant allows.
pub(super) async fn peer_artifact_read(
    state: &ProductRouteState,
    session: &AuthenticatedSession,
    id: &ConversationId,
) -> Result<Option<()>, &'static str> {
    let Some(binding) = paired_binding(state, session).await? else {
        return Ok(None);
    };
    if &binding.owner_id == session.context().principal_id() {
        return Ok(None);
    }
    let Some((_, conversations, grants)) = state.reads.passive_read.as_ref() else {
        return Err("temporarily_unavailable");
    };
    let access = PairedAccess::new(access_policy(state)?, party(&binding, session));
    let (conversation, held) = paired_facts(
        conversations.as_ref(),
        grants.as_ref(),
        &binding.receiver_id,
        id,
    )
    .await
    .map_err(paired_code)?;
    access
        .admit(
            AccessAction::ArtifactRead,
            &conversation,
            held.as_ref().map(|held| held.capabilities),
            RequestShape::default(),
        )
        .map(|()| Some(()))
        .map_err(paired_code)
}

/// The handler supplies an ID only after canonical typed decoding. Existing
/// metadata is independently scoped by Cedar before effects; absence remains
/// the command owner's fact (missing target, missing receipt, or a new creation),
/// never fabricated target metadata or a Rust permission verdict.
///
/// A live conversation asks `conversation.act`. A tombstone asks
/// `when_deleted`. Delete passes `conversation.erase`, so the owner of a
/// committed tombstone can take the idempotent receipt and resume erasure.
/// Every other command passes `Act`, which the ownership policy refuses once
/// the conversation is deleted.
pub(super) async fn admit_command_target(
    state: &ProductRouteState,
    session: &AuthenticatedSession,
    id: &ConversationId,
    when_deleted: AccessAction,
) -> Result<(), &'static str> {
    let Reader::OwnerPhone(phone) = reader(state, session).await? else {
        return Ok(());
    };
    let Some((_, repository, _)) = state.reads.passive_read.as_ref() else {
        return Err("temporarily_unavailable");
    };
    if let Some(target) = load_conversation(repository.as_ref(), id)
        .await
        .map_err(|_| "temporarily_unavailable")?
    {
        let action = if target.deletion().is_some() {
            when_deleted
        } else {
            AccessAction::Act
        };
        phone
            .admit_conversation(&target, action)
            .map_err(refusal_code)?;
    }
    Ok(())
}

/// A list/index is buffered as one response. Every actual returned candidate
/// asks target policy; a failure refuses the whole batch without a cursor or
/// partial metadata disclosure. Ordinary/legacy readers keep their admission.
pub(super) async fn admit_index_rows(
    state: &ProductRouteState,
    session: &AuthenticatedSession,
    rows: &[nessa_protocol::product::generated::ConversationSummary],
) -> Result<(), ConversationError> {
    let Some(phone) = super::owner_phone::current(state, session)
        .await
        .map_err(|_| ConversationError::Metadata)?
    else {
        return Ok(());
    };
    let Some((_, repository, _)) = state.reads.passive_read.as_ref() else {
        return Err(ConversationError::Metadata);
    };
    for row in rows {
        let id = conversation_id(&row.conversation_id)?;
        let target = load_conversation(repository.as_ref(), &id)
            .await?
            .ok_or(ConversationError::Metadata)?;
        phone
            .admit_entry(
                target.owner(),
                target.app_namespace(),
                target.deletion().is_some(),
            )
            .map_err(|_| ConversationError::Metadata)?;
    }
    Ok(())
}

/// Admit the current catalogue reader, retaining its verified owner and
/// receiver for the read. SQL narrows a device's rows before bounds and
/// each candidate asks Cedar; a peer retains its catalogue-only read path.
pub(super) async fn admit_list(
    state: &ProductRouteState,
    session: &AuthenticatedSession,
) -> Result<CatalogueReader, &'static str> {
    let scope = catalogue_reader(state, session).await?;
    match &scope.reader {
        Reader::OwnerPhone(phone) => phone
            .admit_catalogue(&phone.receiver().owner(), AccessAction::List)
            .map_err(refusal_code)?,
        Reader::PairedDevice { receiver_id } => PairedAccess::new(
            scope
                .policy
                .as_deref()
                .ok_or(refusal_code(ReadRefusal::Unverifiable))?,
            PairedParty {
                organization: session.context().organization_id(),
                signed_in_as: session.context().principal_id(),
                binding_owner: &scope.owner,
                receiver: receiver_id,
            },
        )
        .admit_catalogue(AccessAction::List)
        .map_err(paired_code)?,
        Reader::Owner => {}
    }
    Ok(scope)
}

fn paired_action(method: &str) -> AccessAction {
    match method {
        "conversation.send"
        | "conversation.steer"
        | "conversation.stop"
        | "conversation.answer"
        | "conversation.permissionReview"
        | "conversation.questionReview"
        | "conversation.answerQuestion"
        | "conversation.cancel"
        | "conversation.receipt" => AccessAction::Drive,
        "conversation.message" | "conversation.messageStatus" => AccessAction::Comment,
        _ => AccessAction::Write,
    }
}

const ADMITTED_BY_ITS_OWN_CHECK: [&str; 12] = [
    "conversation.read",
    "conversation.readEarlier",
    "conversation.list",
    "conversation.observe",
    "conversation.subscribe",
    "conversation.subscribeEvents",
    "conversation.peek",
    "conversation.subscribeList",
    "conversation.unsubscribe",
    "grants.subscribe",
    "grants.page",
    "grants.unsubscribe",
];

/// Admitted, a request is answered with who it is from: a turn it starts, or
/// a note it leaves, is saved with the grant that admitted it and the
/// grant's policy revision as read for this command, never a copy of its
/// role, and every other with the owner (rows J15, J17). The initiation
/// says a turn's tools run unchecked; a note runs no tools.
pub(super) async fn admit_request(
    state: &ProductRouteState,
    session: &AuthenticatedSession,
    frame: &RequestFrame,
) -> Result<Initiation, &'static str> {
    if super::socket::is_guest(session) {
        return admit_guest(state, session, frame).await;
    }
    let method = frame.method.as_str();
    let as_owner = || async {
        let action = action_for_method(method).ok_or("unknown_method")?;
        admit_grant(state, session, action).await?;
        Ok(Initiation::owner())
    };
    // Canonical first-party purpose is distinct from a share-grant driver.
    // Cedar admits its published method; decoded target/input admission still
    // precedes each handler effect. The initiation retains existing owner tool
    // approval behavior rather than a Drive grant's unchecked tool execution.
    if super::owner_phone::admit_method(state, session, method)
        .await?
        .is_some()
    {
        return as_owner().await;
    }
    // Ordinary reads and subscription tasks ask the same paired-read owner
    // before the manifest's owner-surface fallback.
    if admit_paired_read(state, session, method).await? {
        return Ok(Initiation::owner());
    }
    let work = action_for_method(method).is_some_and(|action| WORK.contains(&action));
    if !work || ADMITTED_BY_ITS_OWN_CHECK.contains(&method) {
        return as_owner().await;
    }
    let Some((_, conversations, grants)) = state.reads.passive_read.as_ref() else {
        return shared_or_owner(state, session, frame).await;
    };
    let Some(binding) = paired_binding(state, session).await? else {
        return shared_or_owner(state, session, frame).await;
    };
    // A device signs in as its owner. A peer gateway signs in as its own
    // principal. Comment and drive are the grant's capability either way,
    // and the turn is saved as that grant.
    let access = PairedAccess::new(access_policy(state)?, party(&binding, session));
    let action = paired_action(method);
    if action == AccessAction::Write {
        access.admit_catalogue(action).map_err(paired_code)?;
        // No policy permits it today; one that did would let the party
        // send this command as the owner's surface does.
        return as_owner().await;
    }
    admit_grant(state, session, PAIRING_GRANT).await?;
    let id = drive_target(frame)?;
    let (conversation, held) = paired_facts(
        conversations.as_ref(),
        grants.as_ref(),
        &binding.receiver_id,
        &id,
    )
    .await
    .map_err(paired_code)?;
    access
        .admit(
            action,
            &conversation,
            held.as_ref().map(|held| held.capabilities),
            request_shape(frame),
        )
        .map_err(paired_code)?;
    // Every paired permit asks for a grant held, so an admitted command
    // always has one.
    let held = held.ok_or("forbidden")?;
    if matches!(action, AccessAction::Comment | AccessAction::Drive) {
        // The audit names the grant's principal and the epoch just read, and
        // the person when a same-person link is committed. A failure refuses
        // the command before it runs. A retry of this receiver's command
        // keeps the first record. Another receiver, or another command, is
        // recorded on its own.
        grants
            .record_use(GrantUse {
                conversation_id: id,
                action: action.name(),
                command: method.to_owned(),
                principal_id: held.principal_id.clone(),
                receiver_id: binding.receiver_id.clone(),
                policy_revision: held.policy_revision,
                person: held.person.clone(),
                request_id: command_request_id(frame),
                observed_at_ms: state.clock.unix_milliseconds(),
            })
            .await
            .map_err(|_| paired_code(PairedRefusal::Unavailable))?;
    }
    // A receiver id is at most 128 bytes, inside what a record keeps; one of
    // only blanks, which no pairing mints, is refused as unverifiable.
    // The turn names the grant and its revision; what that revision allowed is
    // the grant journal's to say, not a copy on the turn.
    GrantInitiator::new(binding.receiver_id, held.policy_revision)
        .map(Initiation::grant)
        .map_err(|_| refusal_code(ReadRefusal::Unverifiable))
}

const PAIRING_GRANT: &str = PAIRED_READER[0];

/// The command's request id, or the frame id when the command names none.
fn command_request_id(frame: &RequestFrame) -> String {
    frame
        .params
        .get("requestId")
        .and_then(serde_json::Value::as_str)
        .filter(|id| !id.trim().is_empty())
        .unwrap_or(frame.id.as_str())
        .to_owned()
}

/// The conversation a Drive command or a Comment note names. Its params are
/// checked in full by the handler; a command naming none, or no valid id, is
/// refused here as the handler would refuse it.
/// A person's own surface sending a Drive or Comment command: the owner
/// when the policy lets them act on the chat, a person a share lets use it
/// otherwise, and the command saved as theirs. Every other command is
/// admitted by its method's grant as before.
async fn shared_or_owner(
    state: &ProductRouteState,
    session: &AuthenticatedSession,
    frame: &RequestFrame,
) -> Result<Initiation, &'static str> {
    let action = action_for_method(frame.method.as_str()).ok_or("unknown_method")?;
    admit_grant(state, session, action).await?;
    shared_standing(state, session, frame).await
}

async fn admit_guest(
    state: &ProductRouteState,
    session: &AuthenticatedSession,
    frame: &RequestFrame,
) -> Result<Initiation, &'static str> {
    match super::socket::guest_admits(state, session, &frame.method) {
        Ok(true) => shared_standing(state, session, frame).await,
        Ok(false) => Err("forbidden"),
        Err(_) => Err("temporarily_unavailable"),
    }
}

pub(super) async fn shared_standing(
    state: &ProductRouteState,
    session: &AuthenticatedSession,
    frame: &RequestFrame,
) -> Result<Initiation, &'static str> {
    let method = frame.method.as_str();
    let Some(r#use) = shared_use(method) else {
        return Ok(Initiation::owner());
    };
    let Some(service) = state.conversation.service.as_ref() else {
        return Ok(Initiation::owner());
    };
    if r#use == SharedUse::Comment && super::artifacts::names_no_chat(frame) {
        return Ok(Initiation::owner());
    }
    let id = drive_target(frame)?;
    let caller = super::conversation::caller(session, frame.id.clone());
    match service
        .command_standing(&id, &caller, r#use, request_shape(frame))
        .await
    {
        Ok(CommandStanding::Owner) => Ok(Initiation::owner()),
        Ok(CommandStanding::Shared { person, .. }) => Ok(Initiation::shared(person)),
        Err(SharedRefusal::NotFound) => Err(ConversationErrorCode::ConversationNotFound.as_str()),
        Err(SharedRefusal::Deleted) => Err(ConversationErrorCode::ConversationDeleted.as_str()),
        Err(SharedRefusal::CommentOnly) => Err(ConversationErrorCode::ShareCommentOnly.as_str()),
        Err(SharedRefusal::Forbidden) => Err("forbidden"),
        Err(SharedRefusal::Unavailable) => Err("temporarily_unavailable"),
    }
}

/// What a command asks of a share, for every command a share can admit:
/// the Drive and Comment commands, and reading or pausing the decisions a
/// person's own turns asked them, which are theirs to see while they may
/// use the chat. Every other command is never admitted through a share.
fn shared_use(method: &str) -> Option<SharedUse> {
    match method {
        "conversation.decisions" | "conversation.pauseAutoPick" => Some(SharedUse::Drive),
        "artifact.comment" | "artifact.reply" | "artifact.resolve" => Some(SharedUse::Comment),
        _ => match paired_action(method) {
            AccessAction::Drive => Some(SharedUse::Drive),
            AccessAction::Comment => Some(SharedUse::Comment),
            _ => None,
        },
    }
}

fn drive_target(frame: &RequestFrame) -> Result<ConversationId, &'static str> {
    frame
        .params
        .get("conversationId")
        .and_then(serde_json::Value::as_str)
        .and_then(|id| conversation_id(id).ok())
        .ok_or(ConversationErrorCode::InvalidRequest.as_str())
}

/// What a command carries, as far as the policy may care: images named by
/// a digest in the owner's attachment store, files linked by a path on the
/// owner's machine, and the operation a receipt lookup names (row J14).
fn request_shape(frame: &RequestFrame) -> RequestShape<'_> {
    let non_empty = |name: &str| {
        frame
            .params
            .get(name)
            .is_some_and(|value| !value.is_null() && *value != serde_json::json!([]))
    };
    RequestShape {
        attachments: non_empty("attachments"),
        files: non_empty("files"),
        receipt_operation: (frame.method == "conversation.receipt")
            .then(|| {
                frame
                    .params
                    .get("operation")
                    .and_then(serde_json::Value::as_str)
            })
            .flatten(),
        ..RequestShape::default()
    }
}

/// A paired party's refusal as the socket tells it: a conversation it may
/// not see is one that does not exist.
fn paired_code(refusal: PairedRefusal) -> &'static str {
    match refusal {
        PairedRefusal::NotFound => ConversationErrorCode::ConversationNotFound.as_str(),
        PairedRefusal::Deleted => ConversationErrorCode::ConversationDeleted.as_str(),
        PairedRefusal::Forbidden => "forbidden",
        PairedRefusal::Unavailable => ConversationErrorCode::TemporarilyUnavailable.as_str(),
    }
}

/// `WrongOwner` is how an ungranted id is refused; to the socket that is a
/// conversation it cannot see.
fn refusal_code(refusal: ReadRefusal) -> &'static str {
    match refusal {
        ReadRefusal::WrongOwner => ConversationErrorCode::ConversationNotFound.as_str(),
        ReadRefusal::Unauthorized => "unauthorized",
        ReadRefusal::Unverifiable => ConversationErrorCode::TemporarilyUnavailable.as_str(),
        ReadRefusal::InvalidRequest
        | ReadRefusal::Forbidden
        | ReadRefusal::WrongReceiver
        | ReadRefusal::StaleEpoch => "forbidden",
    }
}

#[cfg(test)]
#[path = "../../tests/product/read_access.rs"]
mod tests;
