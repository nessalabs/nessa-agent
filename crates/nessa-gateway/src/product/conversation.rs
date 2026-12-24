use super::{read_access::CatalogueReader, socket::success, state::ProductRouteState};
use crate::conversation::application::{
    error_code, CatalogueHead, ConversationCaller, ConversationError, ConversationService,
    FailureRetry, GrantedConversationRead, ObservationPage, ReadOpening, Reader, RequestedAgent,
};
use nessa_agent_ports::agent_execution::agents::AgentError;
use nessa_auth::application::session::AuthenticatedSession;
use nessa_auth::domain::{GroupId, OwnerRef, PrincipalId};
use nessa_contract_sessions::shapes::{
    ConversationListResult, ConversationLive, ConversationObserveCursor, ConversationObserveResult,
    ConversationRow, ConversationView as WireConversationView,
};
use nessa_conversation::artifact_wire::{artifact_people, name_artifacts};
use nessa_conversation::asks_wire::told_ask;
use nessa_peer_gateways::infrastructure::PeerLiveRecordSelection;
use nessa_product_values::shapes::WorkOwner;
use nessa_product_values::shapes::{
    ApprovalMode as WireApprovalMode, ApprovalModeChoice, ConversationPlanProgress,
    ConversationSummary,
};
use nessa_projection::CommittedCursor;
use nessa_protocol::product::passive_read::decimal_u64;
use nessa_protocol::protocol::{OutgoingMessage, ResponseFrame, MAX_PAYLOAD_BYTES};
use nessa_session_view::domain::ConversationApprovalMode;
use nessa_session_view::domain::ConversationId;
use nessa_session_view::view::{
    ConversationList, ConversationObservation, ConversationObservationCursor,
    ConversationView as ApplicationConversationView,
};
use nessa_types::agents::AgentId;
use serde_json::{json, Value};

/// A refused conversation command — any method, reads included — as one
/// warning in the gateway log, at the socket's answer to every request,
/// passive record reads included: admission, share commands, a check answering its own code, and an error
/// alike. Only the method and the wire code; the causes a code keeps only
/// one of are the line `trace_refusal_causes` writes beside it. A read's own
/// span may also have warned.
pub(super) fn trace_refused_command(method: &str, response: &OutgoingMessage) {
    if let OutgoingMessage::Response(ResponseFrame {
        ok: false,
        error: Some(error),
        ..
    }) = response
    {
        trace_refused(method, &error.code);
    }
}

pub(super) fn trace_refused(method: &str, code: &str) {
    if !method.starts_with("conversation.")
        && !method.starts_with("decision.")
        && !method.starts_with("project.")
        && !method.starts_with("rule.")
    {
        return;
    }
    tracing::warn!(method, code, "conversation command refused");
}

pub(super) struct ReadView {
    pub(super) view: WireConversationView,
    pub(super) cursor: Option<CommittedCursor>,
    pub(super) live_route: Option<PeerLiveRecordSelection>,
}

/// The view `conversation.read` answers, with where in the committed history
/// it was folded through. A subscription's frame is this same read
/// (`docs/design/record-subscriptions.md`), so there is one read path.
pub(super) async fn read_view(
    state: &ProductRouteState,
    service: &ConversationService,
    session: &AuthenticatedSession,
    id: &ConversationId,
    request_id: &str,
    opening: ReadOpening,
    granted: Option<&GrantedConversationRead>,
) -> Result<ReadView, ConversationError> {
    let replica = match granted {
        Some(_) => None,
        None => super::shared_chat::open_replica(state, session, id).await?,
    };
    if let Some(opened) = replica {
        state
            .local_timings
            .observe(&opened.view, state.clock.unix_milliseconds());
        // A replica with no transcript cursor is not a view. An empty
        // incarnation is not one the client will accept.
        if opened.cursor.incarnation.is_empty() {
            return Err(ConversationError::Unavailable);
        }
        // The grantor's model may not be installed here. The transcript still
        // renders; this gateway is not going to run that agent. A replica
        // with no selection is not given a passive view: there is no saved
        // agent to keep.
        let mut view = wire_view(state, opened.view, WithoutListing::Passive).await?;
        name_note_authors(state, session, &mut view).await;
        return Ok(ReadView {
            view,
            cursor: Some(opened.cursor),
            live_route: opened.live_route,
        });
    }
    let read = match granted {
        Some(admission) => service.read_granted_view(admission).await,
        None => {
            service
                .read_at(id.clone(), caller(session, request_id.to_owned()), opening)
                .await
        }
    };
    // After the service answers, so a refusal keeps the error it returned.
    // The subscriber is the gateway log; nothing here changes the frame the
    // caller is sent.
    trace_conversation_read(id, read.as_ref().err());
    let (view, cursor) = read?;
    state
        .local_timings
        .observe(&view, state.clock.unix_milliseconds());
    let mut view = if granted.is_some() {
        let mut fields = passive_view_fields(state, view)?;
        publish_retry(&mut fields, None);
        serde_json::from_value(Value::Object(fields)).map_err(|_| ConversationError::Unavailable)?
    } else {
        wire_view(state, view, WithoutListing::Unavailable).await?
    };
    name_note_authors(state, session, &mut view).await;
    Ok(ReadView {
        view,
        cursor,
        live_route: None,
    })
}

/// Each comment's author named from the reader's own organization registry,
/// as it holds them now. The registry is the one owner of a name; a person
/// it does not hold, or a registry that cannot be read, leaves the name off
/// and the window shows its fallback.
async fn name_note_authors(
    state: &ProductRouteState,
    session: &AuthenticatedSession,
    view: &mut WireConversationView,
) {
    let names = person_names(
        state,
        session,
        view.notes
            .iter()
            .filter_map(|note| note.author.person.as_deref())
            .chain(artifact_people(&view.artifacts)),
    )
    .await;
    name_notes(&mut view.notes, &names, session.context().principal_id());
    name_artifacts(&mut view.artifacts, &names);
}

async fn person_names<'a>(
    state: &ProductRouteState,
    session: &AuthenticatedSession,
    people: impl Iterator<Item = &'a str>,
) -> std::collections::BTreeMap<PrincipalId, nessa_auth::domain::PersonName> {
    let people: Vec<PrincipalId> = people
        .filter_map(|person| PrincipalId::new(person).ok())
        .collect::<std::collections::BTreeSet<_>>()
        .into_iter()
        .collect();
    match (people.is_empty(), state.accounts.people.as_ref()) {
        (false, Some(registry)) => registry
            .names(session.context().organization_id(), &people)
            .await
            .unwrap_or_default(),
        _ => std::collections::BTreeMap::new(),
    }
}

/// Each note's `personName` from `names`, by its author's principal, and
/// `you` on the notes `reader` left; a note whose author `names` does not
/// hold carries no name.
fn name_notes(
    notes: &mut [nessa_contract_sessions::shapes::ConversationNote],
    names: &std::collections::BTreeMap<PrincipalId, nessa_auth::domain::PersonName>,
    reader: &PrincipalId,
) {
    for note in notes {
        let person = note
            .author
            .person
            .as_deref()
            .and_then(|person| PrincipalId::new(person).ok());
        note.author.person_name = person
            .as_ref()
            .and_then(|person| names.get(person))
            .map(|name| name.as_str().to_owned());
        note.author.you = person
            .as_ref()
            .is_some_and(|person| person == reader)
            .then_some(true);
    }
}

pub(super) async fn observe_list(
    state: &ProductRouteState,
    service: &ConversationService,
    session: &AuthenticatedSession,
    archived: bool,
    from: Option<ConversationObserveCursor>,
    request_id: &str,
    scope: &CatalogueReader,
) -> Result<ConversationObserveResult, ConversationError> {
    let shared_mark = from.as_ref().and_then(super::shared_chat::shared_page_mark);
    let shared_skip = shared_mark.as_ref().map_or(0, |mark| mark.offset);
    let shared_expected = shared_mark.as_ref().map(|mark| mark.fingerprint);
    let mut room = nessa_sync::replication::catalogue::MAX_CATALOGUE_ENTRIES;
    loop {
        let mut observed = if shared_mark.is_some() {
            ConversationObserveResult {
                conversations: Vec::new(),
                complete: true,
                cursor: None,
            }
        } else {
            let cursor = match from.as_ref() {
                Some(cursor) => Some(observation_cursor(clone_observe_cursor(cursor))?),
                None => None,
            };
            let observed = service
                .observe_for(
                    caller(session, request_id.to_owned()),
                    archived,
                    ObservationPage {
                        cursor,
                        max_entries: room,
                    },
                    &scope.reader,
                    &scope.owner,
                    scope.policy.as_deref(),
                )
                .await;
            trace_conversation_observe(observed.as_ref().err());
            observe_result(observed?)
        };
        super::read_access::admit_index_rows(state, session, row_ids(&observed.conversations))
            .await?;
        let appended = append_shared(
            state,
            session,
            &scope.reader,
            archived,
            &mut SharedPage {
                rows: &mut observed.conversations,
                complete: &mut observed.complete,
                limit: room,
                skip: shared_skip,
                expected: shared_expected,
            },
        )
        .await?;
        if let Some((next, fingerprint)) =
            appended.and_then(|appended| Some((appended.next?, appended.fingerprint)))
        {
            if observed.cursor.is_none() {
                observed.cursor = Some(super::shared_chat::shared_page_cursor(
                    from.as_ref(),
                    next,
                    fingerprint,
                ));
            }
        }
        let fitting = rows_within_frame(
            request_id,
            &ConversationObserveResult {
                conversations: Vec::new(),
                complete: false,
                cursor: observed.cursor.as_ref().map(clone_observe_cursor),
            },
            &observed.conversations,
        );
        match observe_room(room, observed.conversations.len(), fitting) {
            ObserveRoom::Send => return Ok(observed),
            ObserveRoom::Retry(fewer) => room = fewer,
            ObserveRoom::Unfinished => {
                super::state::note_limit("product.max_payload_bytes");
                return Ok(ConversationObserveResult {
                    conversations: Vec::new(),
                    complete: false,
                    cursor: None,
                });
            }
        }
    }
}

pub(super) async fn read_list(
    state: &ProductRouteState,
    service: &ConversationService,
    session: &AuthenticatedSession,
    archived: bool,
    request_id: &str,
    scope: &CatalogueReader,
) -> Result<(ConversationListResult, Option<CatalogueHead>), ConversationError> {
    let listed = service
        .list_for(
            caller(session, request_id.to_owned()),
            archived,
            &scope.reader,
            &scope.owner,
            scope.policy.as_deref(),
        )
        .await;
    // The desktop's index asks this list first. An incomplete list continues
    // as conversation.observe. The subject tells a list from a read.
    trace_conversation_index(listed.as_ref().err());
    let (listed, head) = listed?;
    let mut listed = list_result(listed, state.view_clock.unix_milliseconds());
    super::read_access::admit_index_rows(state, session, row_ids(&listed.conversations)).await?;
    if let Some(appended) = append_shared(
        state,
        session,
        &scope.reader,
        archived,
        &mut SharedPage {
            rows: &mut listed.conversations,
            complete: &mut listed.complete,
            limit: crate::conversation::application::MAX_LISTED_CONVERSATIONS,
            skip: 0,
            expected: None,
        },
    )
    .await?
    {
        listed.shared_conversation_ids = appended.shared_ids;
    }
    // The frame keeps the newest rows. A granted chat appended after the
    // local page would otherwise be the first row cut when the frame fills.
    listed.conversations.sort_by(|left, right| {
        right
            .updated_at_ms
            .cmp(&left.updated_at_ms)
            .then_with(|| left.conversation_id.cmp(&right.conversation_id))
    });
    Ok((listed, head))
}

/// One catalogue page shared chats may be appended to.
struct SharedPage<'a> {
    rows: &'a mut Vec<ConversationSummary>,
    complete: &'a mut bool,
    limit: usize,
    /// How many replicas an earlier page of this walk already returned.
    skip: usize,
    /// The replica-list fingerprint that `skip` was counted in. `None` on the
    /// first page of a walk.
    expected: Option<u32>,
}

/// The owner's list also names chats a peer granted, from the peer cache,
/// when Cedar's `owner.list` allows this caller that catalogue. Rows are
/// appended only when the local page is already complete. The shared ids are
/// still returned then, so an incomplete local page can drop a revoked grant.
/// Replicas that do not fit keep the page incomplete. The `Some` offset is
/// where the next page starts, and only when this page could not hold them.
/// A cache that cannot be read leaves the local rows in place and names no
/// shared ids.
async fn append_shared(
    state: &ProductRouteState,
    session: &AuthenticatedSession,
    reader: &Reader,
    archived: bool,
    page: &mut SharedPage<'_>,
) -> Result<Option<super::shared_chat::SharedAppend>, ConversationError> {
    if !matches!(reader, Reader::Owner) {
        return Ok(None);
    }
    if !super::shared_chat::catalogue_admitted(state, session, true).await? {
        return Ok(None);
    }
    let Some(chats) = super::shared_chat::source(state) else {
        return Ok(None);
    };
    match chats.list(archived).await {
        Ok(mut catalogue) => {
            let local = super::shared_chat::local_ids(state, &catalogue.rows).await?;
            catalogue.rows = super::shared_chat::omit_local(catalogue.rows, &local);
            let shared_ids = catalogue
                .complete
                .then(|| {
                    catalogue
                        .rows
                        .iter()
                        .map(|row| row.conversation_id.clone())
                        .collect()
                })
                .and_then(super::shared_chat::shared_membership);
            if !*page.complete {
                return Ok(Some(super::shared_chat::SharedAppend {
                    next: None,
                    fingerprint: super::shared_chat::replica_fingerprint(&catalogue.rows),
                    shared_ids,
                }));
            }
            let mut appended = super::shared_chat::append_catalogue(
                page.rows,
                catalogue,
                page.limit,
                page.complete,
                page.skip,
                page.expected,
            );
            appended.shared_ids = shared_ids;
            Ok(Some(appended))
        }
        Err(error) => {
            tracing::warn!(
                error = %error,
                "shared chats were left out of the conversation list"
            );
            *page.complete = false;
            Ok(None)
        }
    }
}

/// Who sends a conversation command: the credential's verified identity.
/// The caller's optional client metadata is deliberately not used to
/// attribute SDK commands.
pub(super) fn caller(session: &AuthenticatedSession, request_id: String) -> ConversationCaller {
    ConversationCaller::signed_in(session, request_id)
}

pub(super) fn conversation_id(value: &str) -> Result<ConversationId, ConversationError> {
    ConversationId::new(value).map_err(|_| ConversationError::InvalidInput)
}

#[derive(Clone, Copy)]
enum WithoutListing {
    Passive,
    Unavailable,
}

/// The authenticated catalog owns display facts and preset descriptions. The
/// application view owns the committed selection; the wire joins them once.
///
/// It is stamped with the gateway's own time as `serverNowMs`, read from the
/// view clock as the view is made: the timeline each deadline's `dueAtMs` was
/// promised on, so a client measures the deadline against that rather than
/// its own clock (`a_view_carries_the_gateways_time_from_its_clock`).
async fn wire_view(
    state: &ProductRouteState,
    view: ApplicationConversationView,
    without_listing: WithoutListing,
) -> Result<WireConversationView, ConversationError> {
    let selection = view
        .selection
        .clone()
        .ok_or(ConversationError::Unavailable)?;
    let Some(listing) = state.agents_listing() else {
        return match without_listing {
            WithoutListing::Passive => passive_view(state, view).await,
            WithoutListing::Unavailable => Err(ConversationError::Unavailable),
        };
    };
    let model = listing
        .agents
        .iter()
        .find(|agent| agent.agent == selection.agent.name())
        .and_then(|agent| {
            agent
                .models
                .iter()
                .find(|model| model.model_id == selection.model)
        })
        .filter(|model| {
            model
                .approval_modes
                .iter()
                .any(|mode| mode.id.as_str() == selection.approval_mode.as_str())
        });
    let Some(model) = model else {
        return passive_view(state, view).await;
    };
    let conversation_id = view.conversation_id.clone();
    let mut value = serde_json::to_value(view).map_err(|_| ConversationError::Unavailable)?;
    let fields = value
        .as_object_mut()
        .ok_or(ConversationError::Unavailable)?;
    fields.insert(
        "serverNowMs".into(),
        json!(state.view_clock.unix_milliseconds()),
    );
    fields.insert(
        "approvalMode".into(),
        json!(selection.approval_mode.as_str()),
    );
    fields.insert("model".into(), json!(selection.model));
    fields.insert(
        "approvalModes".into(),
        serde_json::to_value(&model.approval_modes).map_err(|_| ConversationError::Unavailable)?,
    );
    if let Some(runtime) = fields.get_mut("runtime") {
        let runtime = runtime
            .as_object_mut()
            .ok_or(ConversationError::Unavailable)?;
        runtime.insert("agent".into(), json!(selection.agent.name()));
        runtime.insert("model".into(), json!(selection.model));
        runtime.insert("modelName".into(), json!(model.display_name));
        runtime.insert(
            "contextWindowTokens".into(),
            json!(model.max_context_window_tokens),
        );
        runtime.insert("reasoning".into(), Value::Bool(model.reasoning));
    }
    publish_service_facts(state, &conversation_id, fields).await?;
    serde_json::from_value(value).map_err(|_| ConversationError::Unavailable)
}

async fn publish_service_facts(
    state: &ProductRouteState,
    conversation_id: &str,
    fields: &mut serde_json::Map<String, Value>,
) -> Result<(), ConversationError> {
    if let Some(service) = state.conversation.service.as_ref() {
        let id =
            ConversationId::new(conversation_id).map_err(|_| ConversationError::InvalidInput)?;
        let snapshot = service.usage_limit_snapshot(&id).await?;
        fields.insert("usageLimitAutoContinue".into(), json!(snapshot.enabled));
        publish_retry(fields, service.failure_retry(&id));
        if let Some(open) = snapshot.open {
            if let Some(messages) = fields.get_mut("messages").and_then(Value::as_array_mut) {
                for message in messages {
                    let Some(object) = message.as_object_mut() else {
                        continue;
                    };
                    if object.get("executionId").and_then(Value::as_str)
                        != Some(open.causal_execution.as_str())
                    {
                        continue;
                    }
                    if let Some(limit) = object.get_mut("usageLimit").and_then(Value::as_object_mut)
                    {
                        limit.insert("autoResuming".into(), json!(true));
                    }
                }
            }
        }
    } else {
        publish_retry(fields, None);
    }
    Ok(())
}

/// Says a failure waits for a retry only while the retry loop will send it
/// (`failure_retry`), on the turn the history says is owed: the newest one,
/// since only the newest chain waits. Any other owed mark is the history's
/// eligibility alone, which promises nothing, so it is taken off.
fn publish_retry(fields: &mut serde_json::Map<String, Value>, retry: Option<FailureRetry>) {
    let Some(messages) = fields.get_mut("messages").and_then(Value::as_array_mut) else {
        return;
    };
    let mut waiting = retry;
    for message in messages.iter_mut().rev() {
        let Some(object) = message.as_object_mut() else {
            continue;
        };
        if object.get("retryOwed") != Some(&Value::Bool(true)) {
            continue;
        }
        match waiting.take() {
            Some(FailureRetry { at_ms: Some(at_ms) }) => {
                object.insert("retryAtMs".into(), json!(at_ms));
            }
            Some(FailureRetry { at_ms: None }) => {}
            None => {
                object.remove("retryOwed");
            }
        }
    }
}

async fn passive_view(
    state: &ProductRouteState,
    view: ApplicationConversationView,
) -> Result<WireConversationView, ConversationError> {
    let conversation_id = view.conversation_id.clone();
    let mut fields = passive_view_fields(state, view)?;
    publish_service_facts(state, &conversation_id, &mut fields).await?;
    serde_json::from_value(Value::Object(fields)).map_err(|_| ConversationError::Unavailable)
}

fn passive_view_fields(
    state: &ProductRouteState,
    view: ApplicationConversationView,
) -> Result<serde_json::Map<String, Value>, ConversationError> {
    let selection = view
        .selection
        .clone()
        .ok_or(ConversationError::Unavailable)?;
    let Value::Object(mut fields) =
        serde_json::to_value(view).map_err(|_| ConversationError::Unavailable)?
    else {
        return Err(ConversationError::Unavailable);
    };
    fields.insert(
        "serverNowMs".into(),
        json!(state.view_clock.unix_milliseconds()),
    );
    fields.insert(
        "approvalMode".into(),
        json!(selection.approval_mode.as_str()),
    );
    fields.insert("model".into(), json!(selection.model));
    fields.insert("approvalModes".into(), passive_approval_modes()?);
    // The catalog's context window and display name are not known here.
    fields.remove("runtime");
    Ok(fields)
}

/// Every persisted approval mode, so a saved selection stays a choice the
/// client accepts. The set is [`ConversationApprovalMode::ALL`].
fn passive_approval_modes() -> Result<Value, ConversationError> {
    let choices = ConversationApprovalMode::ALL
        .iter()
        .copied()
        .map(|mode| ApprovalModeChoice {
            id: match mode {
                ConversationApprovalMode::Ask => WireApprovalMode::Ask,
                ConversationApprovalMode::Auto => WireApprovalMode::Auto,
                ConversationApprovalMode::Full => WireApprovalMode::Full,
            },
            name: match mode {
                ConversationApprovalMode::Ask => "Ask",
                ConversationApprovalMode::Auto => "Auto",
                ConversationApprovalMode::Full => "Full",
            }
            .to_owned(),
            description: match mode {
                ConversationApprovalMode::Ask => "The provider asks before it acts.",
                ConversationApprovalMode::Auto => "The provider proceeds where it can.",
                ConversationApprovalMode::Full => "The provider proceeds without asking.",
            }
            .to_owned(),
        })
        .collect::<Vec<_>>();
    serde_json::to_value(choices).map_err(|_| ConversationError::Unavailable)
}

/// The agent a creation names, if it names one.
///
/// A name no adapter exists for is carried inward rather than refused here. It
/// is still refused — a misspelling is not the installation fact the service's
/// "not configured for that agent" states, so it keeps its own code — but only
/// at the point the name would be used, which is never for a conversation that
/// already exists. The wire says as much: `agent` is "Ignored when the
/// conversation already exists". Refusing it here made one stale remembered
/// name fail every send, close, reorder and permission answer in every
/// conversation on the machine, because the panel sends it on all of them.
pub(super) fn requested_agent(value: Option<&str>) -> Option<RequestedAgent> {
    value.map(|name| AgentId::parse(name).map_or(RequestedAgent::Unknown, RequestedAgent::Known))
}

/// The list cut, newest first, to what fits one response frame, and marked
/// incomplete when anything was cut: the caller walks `conversation.observe`
/// for the rest, as for any incomplete list. Five hundred rows are more than
/// one frame holds, and a response past the frame closes the socket, so an
/// uncut list of a few hundred conversations would take the caller's socket
/// with it (`a_list_longer_than_a_frame_is_cut_and_says_so`). A list
/// subscription's frame is cut the same way (`subscription::target::fitted`).
/// Compact JSON is the sum of its parts, so each row is measured once.
pub(super) fn fitted_list(
    mut list: ConversationListResult,
    request_id: &str,
) -> ConversationListResult {
    let empty = ConversationListResult {
        conversations: Vec::new(),
        complete: false,
        shared_conversation_ids: list.shared_conversation_ids.clone(),
        server_now_ms: list.server_now_ms,
    };
    let keep = rows_within_frame(request_id, &empty, &list.conversations);
    if keep < list.conversations.len() {
        list.conversations.truncate(keep);
        list.complete = false;
    }
    list
}

fn rows_within_frame<T: serde::Serialize>(
    request_id: &str,
    empty: &T,
    rows: &[ConversationSummary],
) -> usize {
    let Ok(empty) = success(request_id, empty).to_wire_text() else {
        return rows.len();
    };
    let budget = MAX_PAYLOAD_BYTES as usize;
    let mut size = empty.len();
    let mut keep = 0;
    for (index, row) in rows.iter().enumerate() {
        let Ok(row) = serde_json::to_string(row) else {
            break;
        };
        // A comma before every row but the first.
        size += row.len() + usize::from(index > 0);
        if size > budget {
            break;
        }
        keep += 1;
    }
    keep
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ObserveRoom {
    Send,
    Retry(usize),
    Unfinished,
}

fn observe_room(room: usize, rows: usize, fitting: usize) -> ObserveRoom {
    if fitting >= rows {
        ObserveRoom::Send
    } else if room <= 1 {
        ObserveRoom::Unfinished
    } else {
        ObserveRoom::Retry(fitting.clamp(1, room - 1))
    }
}

/// A list as the wire carries it, saying whether the bound left any out
/// (`a_cut_list_says_so_on_the_wire`).
fn list_result(listed: ConversationList, server_now_ms: u64) -> ConversationListResult {
    ConversationListResult {
        conversations: listed.conversations.into_iter().map(wire_summary).collect(),
        complete: listed.complete,
        shared_conversation_ids: None,
        server_now_ms,
    }
}

pub fn wire_summary(entry: nessa_session_view::view::ConversationListEntry) -> ConversationSummary {
    ConversationSummary {
        conversation_id: entry.conversation_id,
        title: entry.title,
        preview: entry.preview,
        created_at_ms: entry.created_at_ms,
        updated_at_ms: entry.updated_at_ms,
        running: entry.running,
        running_since_ms: entry.running_since_ms,
        plan: entry.plan.map(wire_plan),
        archived: entry.archived,
        channel_id: entry.channel_id,
        ask: entry.ask.map(told_ask),
        questions: wire_questions(entry.questions),
    }
}

fn row_ids(rows: &[ConversationSummary]) -> impl Iterator<Item = &str> {
    rows.iter().map(|row| row.conversation_id.as_str())
}

pub(super) fn wire_row(entry: nessa_session_view::view::ConversationListEntry) -> ConversationRow {
    ConversationRow {
        conversation_id: entry.conversation_id,
        title: entry.title,
        preview: entry.preview,
        created_at_ms: entry.created_at_ms,
        updated_at_ms: entry.updated_at_ms,
        archived: entry.archived,
        channel_id: entry.channel_id,
        ask: entry.ask.map(told_ask),
    }
}

pub(super) fn wire_live(
    entry: nessa_session_view::view::ConversationListEntry,
) -> Option<ConversationLive> {
    let live = ConversationLive {
        conversation_id: entry.conversation_id,
        running: entry.running,
        running_since_ms: entry.running_since_ms,
        plan: entry.plan.map(wire_plan),
        questions: wire_questions(entry.questions),
    };
    (live.running || live.plan.is_some() || live.questions.is_some()).then_some(live)
}

/// The questions a row lists, on the wire only when there are some.
fn wire_questions(
    questions: Vec<nessa_session_view::view::ConversationQuestionEntry>,
) -> Option<Vec<nessa_product_values::shapes::ConversationQuestionEntry>> {
    (!questions.is_empty()).then(|| {
        questions
            .into_iter()
            .map(
                |entry| nessa_product_values::shapes::ConversationQuestionEntry {
                    question: entry.question,
                    message: entry.message,
                },
            )
            .collect()
    })
}

fn wire_plan(plan: nessa_session_view::view::ListedPlan) -> ConversationPlanProgress {
    ConversationPlanProgress {
        completed: plan.completed.into(),
        in_progress: plan.in_progress.into(),
        total: plan.total.into(),
    }
}

fn clone_observe_cursor(cursor: &ConversationObserveCursor) -> ConversationObserveCursor {
    ConversationObserveCursor {
        incarnation: cursor.incarnation.clone(),
        boundary: cursor.boundary.clone(),
        creation: cursor.creation.clone(),
        id: cursor.id.clone(),
        owner: cursor.owner.as_ref().map(|owner| WorkOwner {
            kind: owner.kind.clone(),
            id: owner.id.clone(),
        }),
    }
}

fn observation_cursor(
    cursor: ConversationObserveCursor,
) -> Result<ConversationObservationCursor, ConversationError> {
    Ok(ConversationObservationCursor {
        incarnation: cursor.incarnation,
        boundary: decimal_u64(&cursor.boundary).map_err(|_| ConversationError::InvalidInput)?,
        creation: decimal_u64(&cursor.creation).map_err(|_| ConversationError::InvalidInput)?,
        id: conversation_id(&cursor.id)?.to_string(),
        owner: match cursor.owner {
            None => None,
            Some(owner) => Some(match owner.kind.as_str() {
                "person" => OwnerRef::Person(
                    PrincipalId::new(owner.id).map_err(|_| ConversationError::InvalidInput)?,
                ),
                "group" => OwnerRef::Group(
                    GroupId::new(owner.id).map_err(|_| ConversationError::InvalidInput)?,
                ),
                _ => return Err(ConversationError::InvalidInput),
            }),
        },
    })
}

fn observe_result(observed: ConversationObservation) -> ConversationObserveResult {
    ConversationObserveResult {
        conversations: observed
            .conversations
            .into_iter()
            .map(|entry| ConversationSummary {
                conversation_id: entry.conversation_id,
                title: entry.title,
                preview: entry.preview,
                created_at_ms: entry.created_at_ms,
                updated_at_ms: entry.updated_at_ms,
                running: entry.running,
                running_since_ms: entry.running_since_ms,
                plan: entry.plan.map(wire_plan),
                archived: entry.archived,
                channel_id: entry.channel_id,
                ask: entry.ask.map(told_ask),
                questions: wire_questions(entry.questions),
            })
            .collect(),
        complete: observed.complete,
        cursor: observed.cursor.map(|cursor| ConversationObserveCursor {
            incarnation: cursor.incarnation,
            boundary: cursor.boundary.to_string(),
            creation: cursor.creation.to_string(),
            id: cursor.id,
            owner: cursor.owner.map(|owner| WorkOwner {
                kind: owner.kind().to_owned(),
                id: owner.id().to_owned(),
            }),
        }),
    }
}

/// A `conversation.read` on the process tracing subscriber.
///
/// The ask is a debug event on a `conversation.read` span. A watched
/// conversation is read every poll, so the ask stays out of the default
/// gateway log; the span is info, and a refusal is a warning on it, so that
/// log keeps the conversation, the wire code, and a hint the code collapses
/// — busy, a socket — and never the error's text.
fn trace_conversation_read(id: &ConversationId, error: Option<&ConversationError>) {
    let span = tracing::info_span!(
        "conversation.read",
        conversation_id = %id,
        method = "conversation.read",
        subject = "conversation",
    );
    let _entered = span.enter();
    tracing::debug!("conversation read asked");
    let Some(error) = error else {
        return;
    };
    tracing::warn!(
        conversation_id = %id,
        method = "conversation.read",
        subject = "conversation",
        code = error_code(error).as_str(),
        hint = read_refusal_hint(error),
        "conversation read refused",
    );
}

/// A `conversation.list` — the desktop's index — on the same subscriber.
pub(super) fn trace_conversation_index(error: Option<&ConversationError>) {
    let span = tracing::info_span!(
        "conversation.list",
        method = "conversation.list",
        subject = "index",
    );
    let _entered = span.enter();
    tracing::debug!("conversation index asked");
    let Some(error) = error else {
        return;
    };
    tracing::warn!(
        method = "conversation.list",
        subject = "index",
        code = error_code(error).as_str(),
        hint = read_refusal_hint(error),
        "conversation index refused",
    );
}

/// A `conversation.observe` page — the rest of the desktop's index — on the
/// same subscriber. The list span stays the bounded newest-first read.
fn trace_conversation_observe(error: Option<&ConversationError>) {
    let span = tracing::info_span!(
        "conversation.observe",
        method = "conversation.observe",
        subject = "index",
    );
    let _entered = span.enter();
    tracing::debug!("conversation index page asked");
    let Some(error) = error else {
        return;
    };
    tracing::warn!(
        method = "conversation.observe",
        subject = "index",
        code = error_code(error).as_str(),
        hint = read_refusal_hint(error),
        "conversation index page refused",
    );
}

/// A static hint already on the error, where the wire code collapses several
/// causes into one. Absent when the code itself is the whole story. Never a
/// `Display` string: those carry transport text.
fn read_refusal_hint(error: &ConversationError) -> Option<&'static str> {
    match error {
        ConversationError::Unavailable => Some("unavailable"),
        ConversationError::TurnRunning => Some("turn-running"),
        ConversationError::Capacity => Some("capacity"),
        ConversationError::Agent(error) => agent_read_hint(error),
        _ => None,
    }
}

fn agent_read_hint(error: &AgentError) -> Option<&'static str> {
    match error {
        AgentError::Busy => Some("busy"),
        AgentError::Transport(_) => Some("socket"),
        AgentError::Closed => Some("closed"),
        AgentError::Deadline | AgentError::StartupDeadline(_) => Some("deadline"),
        AgentError::Backpressure => Some("backpressure"),
        AgentError::AttachmentUnavailable(_) => Some("attachment"),
        _ => None,
    }
}

#[cfg(test)]
#[path = "../../tests/conversation/read_trace.rs"]
mod read_trace;
#[cfg(test)]
#[path = "../../tests/conversation/wire_list.rs"]
mod wire_list;
#[cfg(test)]
#[path = "../../tests/conversation/wire_model_changes.rs"]
mod wire_model_changes;
#[cfg(test)]
#[path = "../../tests/conversation/wire_observe_room.rs"]
mod wire_observe_room;
#[cfg(test)]
mod note_names {
    use super::{artifact_people, name_artifacts, name_notes};
    use nessa_auth::domain::{PersonName, PrincipalId};
    use nessa_contract_sessions::shapes::{
        ConversationMessageDelivery, ConversationMessageState, ConversationNote,
        ConversationNoteAuthor, ConversationNoteAuthorKind,
    };
    use nessa_product_values::shapes::ConversationArtifact;
    use std::collections::BTreeMap;

    fn note(person: Option<&str>, stale: Option<&str>) -> ConversationNote {
        ConversationNote {
            message_id: "n".into(),
            text: "t".into(),
            accepted_at_ms: 1,
            delivery: ConversationMessageDelivery::RecordOnly,
            delivery_state: ConversationMessageState::Recorded,
            execution_id: None,
            retired_reason: None,
            after_execution_id: None,
            author: ConversationNoteAuthor {
                kind: ConversationNoteAuthorKind::Grant,
                surface: "desktop".into(),
                person: person.map(Into::into),
                person_name: stale.map(Into::into),
                you: stale.map(|_| true),
                agent: None,
            },
        }
    }

    #[test]
    fn each_comment_carries_the_name_the_registry_holds_and_no_other() {
        let names = BTreeMap::from([(
            PrincipalId::new("kai").unwrap(),
            PersonName::new("Kai Moreno").unwrap(),
        )]);
        let mut notes = vec![
            note(Some("kai"), None),
            note(Some("gone"), Some("an old name")),
            note(None, Some("not a person")),
        ];
        name_notes(&mut notes, &names, &PrincipalId::new("gone").unwrap());
        let shown: Vec<_> = notes
            .iter()
            .map(|note| (note.author.person_name.as_deref(), note.author.you))
            .collect();
        assert_eq!(
            shown,
            vec![(Some("Kai Moreno"), None), (None, Some(true)), (None, None)]
        );
    }

    #[test]
    fn spec_plugin_010_an_app_saved_version_names_its_person_from_the_registry() {
        let names = BTreeMap::from([(
            PrincipalId::new("kai").unwrap(),
            PersonName::new("Kai Moreno").unwrap(),
        )]);
        let artifact = |kind: &str, source: serde_json::Value, person: &str| {
            serde_json::from_value::<ConversationArtifact>(serde_json::json!({
                "artifactId": "0f".repeat(16),
                "version": 1,
                "source": source,
                "actor": {"kind": kind, "person": person, "surface": "app"},
                "recordedAt": 1,
                "name": "Cells.md",
                "digest": format!("sha256:{}", "0f".repeat(32)),
                "mimeType": "text/markdown",
                "size": 8
            }))
            .unwrap()
        };
        let mut artifacts = vec![
            artifact(
                "person",
                serde_json::json!({"kind": "app", "app": "notes"}),
                "kai",
            ),
            artifact("person", serde_json::json!({"kind": "person"}), "gone"),
            artifact(
                "agent",
                serde_json::json!({"kind": "lease", "lease": "l"}),
                "kai",
            ),
        ];
        assert_eq!(
            artifact_people(&artifacts).collect::<Vec<_>>(),
            ["kai", "gone"]
        );
        name_artifacts(&mut artifacts, &names);
        let shown: Vec<_> = artifacts
            .iter()
            .map(|artifact| artifact.actor.person_name.as_deref())
            .collect();
        assert_eq!(shown, vec![Some("Kai Moreno"), None, None]);
    }
}
