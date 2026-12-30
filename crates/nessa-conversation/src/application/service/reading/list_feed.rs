use super::super::{
    answers_any_review, list_entries, listed_ids, ConversationCaller, ConversationError,
    ConversationService,
};
use crate::application::{
    Catalogue, CatalogueHead, ChangeCursor, Changed, ConversationAccessPolicyEvaluator,
    ListedConversation, Reader,
};
use nessa_auth_ports::domain::{Owner, PrincipalId};
use nessa_conversation_core::ConversationId;
use nessa_session_view::view::ConversationListEntry;
use std::collections::HashMap;
use tokio::sync::watch;

#[derive(Clone, Debug, PartialEq)]
pub enum ListChange {
    Listed(Box<ConversationListEntry>),
    Removed(String),
}

#[derive(Clone, Debug, PartialEq)]
pub struct AwaitedReview {
    pub execution: String,
    pub permission: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct OpenRow {
    pub entry: ConversationListEntry,
    pub reviews: Vec<AwaitedReview>,
    pub ended_ms: Option<u64>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ListChanges {
    pub head: CatalogueHead,
    pub rows: Vec<(ChangeCursor, ListChange)>,
    pub unreadable: bool,
    pub next: Option<ChangeCursor>,
}

pub struct ChangePage {
    pub since: u64,
    pub after: Option<ChangeCursor>,
    pub limit: usize,
}

pub struct ListScope<'a> {
    pub reader: &'a Reader,
    pub owner: &'a PrincipalId,
    pub policy: Option<&'a dyn ConversationAccessPolicyEvaluator>,
}

impl ConversationService {
    pub async fn catalogues_of(
        &self,
        caller: &ConversationCaller,
        reader: &Reader,
        own: Owner,
    ) -> Result<Vec<Catalogue>, ConversationError> {
        match reader {
            Reader::Owner => self.reached_catalogues(caller, own).await,
            _ => Ok(vec![Catalogue::whole(own)]),
        }
    }

    pub async fn list_changes(
        &self,
        caller: ConversationCaller,
        archived: bool,
        scope: &ListScope<'_>,
        catalogue: &Catalogue,
        page: ChangePage,
    ) -> Result<ListChanges, ConversationError> {
        let _admission = self.admit().await?;
        caller.actor()?;
        let own = Owner::person(caller.organization_id.clone(), scope.owner.clone());
        let reached = self.catalogues_of(&caller, scope.reader, own).await?;
        if !reached.contains(catalogue) {
            return Err(ConversationError::InvalidInput);
        }
        let page = self
            .inner
            .listing
            .changes(
                catalogue,
                archived,
                page.since,
                page.after,
                page.limit,
                scope.reader,
            )
            .await?;
        let listed: Vec<ListedConversation> = page
            .rows
            .iter()
            .filter_map(|(_, changed)| match changed {
                Changed::Listed(listed) => Some((**listed).clone()),
                Changed::Removed(_) => None,
            })
            .collect();
        let admitted =
            self.admitted_for(listed, &caller, scope.reader, scope.owner, scope.policy)?;
        let channels = self.listed_channels(listed_ids(&admitted)).await?;
        let entries = list_entries(
            &admitted,
            &HashMap::new(),
            &channels,
            scope.reader,
            &self.asks_for_list(&caller),
        );
        let mut shown = entries.into_iter().peekable();
        let rows = page
            .rows
            .into_iter()
            .map(|(cursor, changed)| {
                let id = match &changed {
                    Changed::Listed(listed) => listed.conversation.id().to_string(),
                    Changed::Removed(id) => id.to_string(),
                };
                let row = match (changed, shown.peek()) {
                    (Changed::Listed(_), Some(entry)) if entry.conversation_id == id => {
                        ListChange::Listed(Box::new(shown.next().expect("peeked")))
                    }
                    _ => ListChange::Removed(id),
                };
                (cursor, row)
            })
            .collect();
        Ok(ListChanges {
            head: page.head,
            rows,
            unreadable: page.unreadable > 0,
            next: page.next,
        })
    }

    pub async fn open_conversations(&self) -> Vec<ConversationId> {
        let live = self.inner.conversations.lock().await;
        live.keys().cloned().collect()
    }

    pub async fn open_or_ringing<T>(&self, rings: &HashMap<String, T>) -> Vec<ConversationId> {
        let mut ids = self.open_conversations().await;
        ids.extend(rings.keys().filter_map(|id| ConversationId::new(id).ok()));
        ids.sort_by_key(ToString::to_string);
        ids.dedup();
        ids
    }

    pub async fn listed_rows(
        &self,
        caller: ConversationCaller,
        archived: bool,
        scope: &ListScope<'_>,
        ids: &[ConversationId],
    ) -> Result<Vec<ConversationListEntry>, ConversationError> {
        let rows = self.open_rows(caller, archived, scope, ids).await?;
        Ok(rows.into_iter().map(|row| row.entry).collect())
    }

    pub fn app_review_changes(&self) -> watch::Receiver<()> {
        self.inner.app_reviews_changed.subscribe()
    }

    pub async fn open_rows(
        &self,
        caller: ConversationCaller,
        archived: bool,
        scope: &ListScope<'_>,
        ids: &[ConversationId],
    ) -> Result<Vec<OpenRow>, ConversationError> {
        let _admission = self.admit().await?;
        caller.actor()?;
        if ids.is_empty() {
            return Ok(Vec::new());
        }
        let own = Owner::person(caller.organization_id.clone(), scope.owner.clone());
        let reached = self.catalogues_of(&caller, scope.reader, own).await?;
        let listed = self
            .inner
            .listing
            .listed(ids, archived, scope.reader)
            .await?
            .into_iter()
            .filter(|row| {
                reached
                    .iter()
                    .any(|one| row.conversation.allows(&one.owner))
            })
            .collect();
        let admitted =
            self.admitted_for(listed, &caller, scope.reader, scope.owner, scope.policy)?;
        let running = self.running_ids(&admitted).await;
        let channels = self.listed_channels(listed_ids(&admitted)).await?;
        let asks_for = self.asks_for_list(&caller);
        let entries = list_entries(&admitted, &running, &channels, scope.reader, &asks_for);
        let owners = !matches!(scope.reader, Reader::PairedDevice { .. });
        let rest = admitted.iter().map(|row| {
            let turn = running.get(row.conversation.id());
            let reviews = turn
                .filter(|turn| {
                    owners
                        && (answers_any_review(&caller, turn.of_a_guest)
                            || asks_for(&row.conversation, turn.initiator.as_deref()))
                })
                .map_or_else(Vec::new, |turn| turn.reviews.clone());
            (reviews, turn.and_then(|turn| turn.ended_ms))
        });
        let rows = entries.into_iter().zip(rest);
        Ok(rows
            .map(|(entry, (reviews, ended_ms))| OpenRow {
                entry,
                reviews,
                ended_ms,
            })
            .collect())
    }
}
