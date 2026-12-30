use super::super::{
    asked_of, awaited_reviews, is_of_a_guest, list_entries, listed_ids, question_entries,
    ConversationCaller, ConversationService, LiveConversation, LiveTurn, MAX_LISTED_CONVERSATIONS,
};
use crate::application::{
    CatalogueHead, ConversationAccessPolicyEvaluator, ConversationError, ListedConversation,
    ObservationCursor, ObservedConversations, Reader,
};
use nessa_agent_domain::agent_execution::executions::{InvocationKind, InvocationStage};
use nessa_agent_ports::agent_execution::executions::ExecutionUpdate;
use nessa_agent_ports::agent_execution::sessions::{InvocationRecord, SessionSnapshot};
use nessa_auth_ports::domain::{Owner, PrincipalId};
use nessa_conversation_core::ConversationId;
use nessa_session_view::view::{
    ConversationList, ConversationObservation, ConversationObservationCursor, ListedPlan,
};
use std::collections::{HashMap, HashSet};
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
        ended_ms: turn.result.as_ref().and_then(|_| last_noted_ms(turn)),
        plan,
        questions: Vec::new(),
        reviews: Vec::new(),
        initiator: asked_of(turn).map(str::to_owned),
        of_a_guest: is_of_a_guest(turn),
    }
}

fn last_noted_ms(turn: &InvocationRecord) -> Option<u64> {
    turn.scheduling.iter().rev().find_map(|edge| edge.at_ms)
}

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

pub struct ObservationPage {
    pub cursor: Option<ConversationObservationCursor>,
    pub max_entries: usize,
}

impl ConversationService {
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
        let own = Owner::person(caller.organization_id.clone(), owner.clone());
        let owners = match reader {
            Reader::Owner => self.reached_owners(&caller, own)?,
            _ => vec![own],
        };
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

    pub(in crate::application::service) async fn running_ids(
        &self,
        owned: &[ListedConversation],
    ) -> HashMap<ConversationId, LiveTurn> {
        self.running_among(owned.iter().map(|listed| listed.conversation.id()))
            .await
    }

    pub(in crate::application::service) async fn running_among(
        &self,
        ids: impl Iterator<Item = &ConversationId>,
    ) -> HashMap<ConversationId, LiveTurn> {
        let live: HashMap<ConversationId, Arc<LiveConversation>> = {
            let owners = self.inner.conversations.lock().await;
            ids.filter_map(|id| {
                let slot = owners.get(id)?;
                let live = slot.value.get()?.as_ref().ok()?;
                Some((id.clone(), live.clone()))
            })
            .collect()
        };
        let mut turns = HashMap::new();
        for (id, live) in live {
            let pending = live.questions();
            let turn = live
                .agent
                .session()
                .read_snapshot(|snapshot| LiveTurn {
                    questions: question_entries(&pending, Some(snapshot), &|_| true),
                    reviews: awaited_reviews(&live, snapshot),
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
