use super::super::asked_of;
use super::super::list_entries;
use super::super::listed_ids;
use super::super::question_entries;
use super::super::ConversationCaller;
use super::super::ConversationService;
use super::super::LiveConversation;
use super::super::LiveTurn;
use super::super::ObservationPage;
use super::super::MAX_LISTED_CONVERSATIONS;
use crate::application::CatalogueHead;
use crate::application::ConversationAccessPolicyEvaluator;
use crate::application::ConversationError;
use crate::application::ListedConversation;
use crate::application::ObservationCursor;
use crate::application::ObservedConversations;
use crate::application::Reader;
use futures_util::FutureExt;
use nessa_agent_domain::agent_execution::executions::InvocationKind;
use nessa_agent_domain::agent_execution::executions::InvocationStage;
use nessa_agent_ports::agent_execution::executions::ExecutionUpdate;
use nessa_agent_ports::agent_execution::sessions::InvocationRecord;
use nessa_agent_ports::agent_execution::sessions::SessionSnapshot;
use nessa_auth::domain::Owner;
use nessa_auth::domain::PrincipalId;
use nessa_conversation_core::ConversationId;
use nessa_projection::IntoView;
use nessa_session_view::view::ConversationList;
use nessa_session_view::view::ConversationObservation;
use nessa_session_view::view::ConversationObservationCursor;
use nessa_session_view::view::ListedPlan;
use std::collections::HashMap;
use std::collections::HashSet;
use std::sync::Arc;

fn live_turn(snapshot: &SessionSnapshot) -> LiveTurn {
    let Some(turn) = row_turn(snapshot) else {
        return LiveTurn::default();
    };
    let running_edge = turn
        .scheduling
        .last()
        .filter(|edge| turn.result.is_none() && edge.stage == InvocationStage::Running);
    let plan = turn
        .events
        .iter()
        .rev()
        .find_map(|event| match event.update() {
            ExecutionUpdate::Plan(plan) => Some(plan),
            _ => None,
        })
        .filter(|plan| !plan.is_empty())
        .map(|plan| ListedPlan {
            completed: plan.completed(),
            in_progress: plan.in_progress(),
            total: plan.total(),
        });
    LiveTurn {
        running: running_edge.is_some(),
        since_ms: running_edge.and_then(|edge| edge.at_ms),
        plan,
        questions: Vec::new(),
        initiator: asked_of(turn).map(str::to_owned),
    }
}

/// The one turn a list row describes: the turn running now, or else the
/// newest one admitted. A turn is an invocation that runs as its own
/// execution, a steering message dispatched on its own included; one
/// injected into another execution is part of that one, and a steering
/// message not yet placed is not a turn yet.
fn row_turn(snapshot: &SessionSnapshot) -> Option<&InvocationRecord> {
    let own = |record: &&InvocationRecord| {
        record
            .scheduling
            .iter()
            .all(|edge| edge.stage != InvocationStage::Injected)
            && record.scheduling.iter().any(|edge| {
                edge.kind == InvocationKind::Queued || edge.stage == InvocationStage::Running
            })
    };
    snapshot
        .invocations
        .iter()
        .filter(own)
        .find(|record| {
            record.result.is_none()
                && record
                    .scheduling
                    .last()
                    .is_some_and(|edge| edge.stage == InvocationStage::Running)
        })
        .or_else(|| snapshot.invocations.iter().rev().find(own))
}

impl ConversationService {
    /// Every conversation this caller owns and has not deleted, most recently
    /// updated first, at most [`MAX_LISTED_CONVERSATIONS`] of them: those not
    /// archived, or, when `archived`, only those that are.
    ///
    /// Read from [`ConversationListing`], which reads only this caller's
    /// conversations and at most one more than the bound, and from what is
    /// live on this gateway for those it returns. Nothing is resolved: no
    /// provider is opened and no session storage is opened to draw a list
    /// (`listing_shows_only_the_callers_conversations_and_opens_nothing`).
    /// What a list costs is the caller's own conversations, never the
    /// gateway's (`a_list_reads_only_the_callers_conversations_however_many_others_there_are`).
    ///
    /// A conversation with no summary is left out: nothing was ever said in
    /// it — one opened only to hold an upload, say — and a list of what was
    /// said has nothing to show for it
    /// (`a_conversation_nothing_was_said_in_is_not_listed`). Only something
    /// said makes a summary — archiving makes none
    /// (`archiving_a_conversation_nothing_was_said_in_changes_nothing`) — so
    /// "has a summary" and "something was said" are the one rule. That includes
    /// conversations from before summaries were kept, which are not given a
    /// summary after the fact. A conversation naming an agent this build
    /// cannot open is listed like any other: it is its owner's to see and to
    /// delete. The bound is applied after ownership and the archive filter
    /// (`the_archive_filter_applies_before_the_bound`), and the list says
    /// whether it is whole ([`ConversationList::complete`]): a list exactly at
    /// the bound with nothing behind it is complete
    /// (`a_list_says_whether_the_bound_left_any_out`), and one that met a
    /// record or summary of this caller's it could not read is not — only
    /// this caller's, since nobody else's is read
    /// (`an_unreadable_row_makes_its_owners_list_incomplete_and_nobody_elses`).
    pub async fn list(
        &self,
        caller: ConversationCaller,
        archived: bool,
    ) -> Result<ConversationList, ConversationError> {
        let owner = caller.principal_id.clone();
        self.list_for(caller, archived, &Reader::Owner, &owner, None)
            .await
            .map(|(list, _)| list)
    }

    /// Read the bounded list for this reader without opening an agent. A paired
    /// result carries the catalogue head acquired with its rows; cancellation
    /// releases the service admission and does not retain live agent handles.
    pub async fn list_for(
        &self,
        caller: ConversationCaller,
        archived: bool,
        reader: &Reader,
        owner: &PrincipalId,
        paired_policy: Option<&dyn ConversationAccessPolicyEvaluator>,
    ) -> Result<(ConversationList, Option<CatalogueHead>), ConversationError> {
        let _admission = self.admit().await?;
        caller.actor()?;
        // An owner's own surface also lists what each group they are in
        // owns; a paired reader lists only its binding owner's.
        let own = Owner::person(caller.organization_id.clone(), owner.clone());
        let owners = match reader {
            Reader::Owner => self.reached_owners(&caller, own)?,
            _ => vec![own],
        };
        // One past the bound, so the list can say whether it left any out.
        let mut listed = crate::application::ports::ListedConversations::default();
        for owner in &owners {
            let part = self
                .inner
                .listing
                .list(owner, archived, MAX_LISTED_CONVERSATIONS + 1, reader)
                .await?;
            listed.head = listed.head.or(part.head);
            listed.unreadable += part.unreadable;
            listed.conversations.extend(part.conversations);
        }
        let made_for_it = match reader {
            Reader::Owner => self.listed_in_app_projects(&caller, archived).await?,
            _ => Vec::new(),
        };
        let merged = owners.len() > 1 || !made_for_it.is_empty();
        let known: HashSet<ConversationId> =
            listed_ids(&listed.conversations).into_iter().collect();
        listed.conversations.extend(
            made_for_it
                .into_iter()
                .filter(|row| !known.contains(row.conversation.id())),
        );
        // One catalogue is already in the listing's order; several are
        // merged into it: latest first, then by id.
        if merged {
            listed.conversations.sort_by(|left, right| {
                right
                    .summary
                    .updated_at_ms()
                    .cmp(&left.summary.updated_at_ms())
                    .then_with(|| {
                        left.conversation
                            .id()
                            .to_string()
                            .cmp(&right.conversation.id().to_string())
                    })
            });
        }
        listed.conversations.truncate(MAX_LISTED_CONVERSATIONS + 1);
        let complete =
            listed.unreadable == 0 && listed.conversations.len() <= MAX_LISTED_CONVERSATIONS;
        let head = if matches!(reader, Reader::PairedDevice { .. }) {
            Some(listed.head.ok_or(ConversationError::Metadata)?)
        } else {
            None
        };
        // Found by the listing, decided by the access policy: a row it
        // returns that is not this caller's, or is deleted, is not shown
        // whatever listing is wired here
        // (`a_list_shows_only_what_the_domain_lets_the_caller_see`).
        let owned: Vec<ListedConversation> = self
            .admitted_for(listed.conversations, &caller, reader, owner, paired_policy)?
            .into_iter()
            .take(MAX_LISTED_CONVERSATIONS)
            .collect();
        let running = self.running_ids(&owned).await;
        let channels = self.listed_channels(listed_ids(&owned)).await?;
        Ok((
            ConversationList {
                conversations: list_entries(
                    &owned,
                    &running,
                    &channels,
                    reader,
                    &self.asks_for_list(&caller),
                ),
                complete,
            },
            head,
        ))
    }

    /// One page of every summary this caller owns under `archived`, in
    /// creation order, from [`ConversationListing::observe`].
    ///
    /// The newest-first list stays bounded by [`MAX_LISTED_CONVERSATIONS`].
    /// This walks the catalogue page instead, and still opens no provider
    /// (`observing_every_stored_summary_opens_nothing`). A page that is not
    /// [`ConversationObservation::complete`] is not the whole catalogue. The
    /// running flag is the same question [`Self::list`] asks, and only for
    /// the rows this page returns.
    pub async fn observe(
        &self,
        caller: ConversationCaller,
        archived: bool,
        cursor: Option<ConversationObservationCursor>,
    ) -> Result<ConversationObservation, ConversationError> {
        let owner = caller.principal_id.clone();
        self.observe_for(
            caller,
            archived,
            ObservationPage {
                cursor,
                max_entries: nessa_sync::replication::catalogue::MAX_CATALOGUE_ENTRIES,
            },
            &Reader::Owner,
            &owner,
            None,
        )
        .await
    }

    /// Continue the current observation cursor in this reader's grant scope.
    /// Uses the existing incarnation/boundary/creation cursor and opens no agent.
    pub async fn observe_for(
        &self,
        caller: ConversationCaller,
        archived: bool,
        page: ObservationPage,
        reader: &Reader,
        owner: &PrincipalId,
        paired_policy: Option<&dyn ConversationAccessPolicyEvaluator>,
    ) -> Result<ConversationObservation, ConversationError> {
        let ObservationPage {
            cursor,
            max_entries,
        } = page;
        let _admission = self.admit().await?;
        caller.actor()?;
        let own = Owner::person(caller.organization_id.clone(), owner.clone());
        let mut owners = match reader {
            Reader::Owner => self.reached_owners(&caller, own.clone())?,
            _ => vec![own.clone()],
        };
        owners.sort_by(|left, right| left.subject().cmp(right.subject()));
        owners.dedup();
        let (at, position) = match cursor {
            None => (0, None),
            Some(cursor) => {
                let named = cursor
                    .owner
                    .clone()
                    .unwrap_or_else(|| own.subject().clone());
                match owners.iter().position(|each| each.subject() == &named) {
                    Some(at) if cursor.boundary == 0 => (at, None),
                    Some(at) => (
                        at,
                        Some(ObservationCursor {
                            incarnation: cursor.incarnation,
                            boundary: cursor.boundary,
                            creation: cursor.creation,
                            id: ConversationId::new(&cursor.id)
                                .map_err(|_| ConversationError::InvalidInput)?,
                        }),
                    ),
                    None => (
                        owners
                            .iter()
                            .position(|each| each.subject() > &named)
                            .unwrap_or(owners.len()),
                        None,
                    ),
                }
            }
        };
        let Some(walked) = owners.get(at) else {
            return Ok(ConversationObservation {
                conversations: Vec::new(),
                complete: true,
                cursor: None,
            });
        };
        let observed = self
            .inner
            .listing
            .observe(walked, archived, position, max_entries, reader)
            .await?;
        let named = (walked != &own).then(|| walked.subject().clone());
        let ObservedConversations {
            conversations,
            complete,
            cursor,
        } = observed;
        let next = owners.get(at + 1).filter(|_| complete);
        let cursor = match (cursor, next) {
            (Some(cursor), _) => Some(ConversationObservationCursor {
                incarnation: cursor.incarnation,
                boundary: cursor.boundary,
                creation: cursor.creation,
                id: cursor.id.to_string(),
                owner: named,
            }),
            (None, Some(next)) => Some(ConversationObservationCursor {
                incarnation: "start".to_owned(),
                boundary: 0,
                creation: 0,
                id: "00000000-0000-0000-0000-000000000000".to_owned(),
                owner: Some(next.subject().clone()),
            }),
            (None, None) => None,
        };
        let complete = complete && next.is_none();
        let owned: Vec<ListedConversation> =
            self.admitted_for(conversations, &caller, reader, owner, paired_policy)?;
        let running = self.running_ids(&owned).await;
        let channels = self.listed_channels(listed_ids(&owned)).await?;
        Ok(ConversationObservation {
            conversations: list_entries(
                &owned,
                &running,
                &channels,
                reader,
                &self.asks_for_list(&caller),
            ),
            complete,
            cursor,
        })
    }

    /// Which of `owned` are open here with a turn under way.
    ///
    /// Only a conversation that finished opening has anything to say about
    /// running; one still opening, or whose opening failed, is not waited on.
    /// Asked only after the rows are in hand, and let go of before the answer
    /// is: a list waiting on storage holds nothing live, so it never keeps a
    /// stopped agent, or its history's lease
    /// (`a_list_waiting_on_its_listing_does_not_keep_a_deleted_history_leased`).
    pub(in crate::application::service) async fn running_ids(
        &self,
        owned: &[ListedConversation],
    ) -> HashMap<ConversationId, LiveTurn> {
        let live: HashMap<ConversationId, Arc<LiveConversation>> = {
            let owners = self.inner.conversations.lock().await;
            owned
                .iter()
                .filter_map(|listed| {
                    let id = listed.conversation.id();
                    let slot = owners.get(id)?;
                    let live = slot.value.get()?.as_ref().ok()?;
                    Some((id.clone(), live.clone()))
                })
                .collect()
        };
        let mut turns = HashMap::new();
        for (id, live) in live {
            let pending = live.agent.pending_questions().unwrap_or_default();
            let turn = live
                .agent
                .session_manager()
                .read_snapshot(|snapshot| LiveTurn {
                    questions: question_entries(&pending, Some(snapshot), &|_| true),
                    ..live_turn(snapshot)
                })
                .await;
            if let Some(turn) = turn {
                turns.insert(id, turn);
            }
        }
        turns
    }
}
