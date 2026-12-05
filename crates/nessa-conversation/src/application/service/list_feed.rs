use super::{list_entries, listed_ids, ConversationCaller, ConversationError, ConversationService};
use crate::application::{
    CatalogueHead, ChangeCursor, Changed, ConversationAccessPolicyEvaluator, ListedConversation,
    Reader,
};
use nessa_auth::domain::{Owner, PrincipalId};
use nessa_protocol::conversation::domain::ConversationId;
use nessa_protocol::conversation::view::ConversationListEntry;

#[derive(Clone, Debug, PartialEq)]
pub enum ListChange {
    Listed(Box<ConversationListEntry>),
    Removed(String),
}

#[derive(Clone, Debug, PartialEq)]
pub struct ListChanges {
    pub head: CatalogueHead,
    pub rows: Vec<(Option<ChangeCursor>, ListChange)>,
    pub unreadable: bool,
    pub next: Option<ChangeCursor>,
}

pub struct ChangePage {
    pub since: u64,
    pub after: Option<ChangeCursor>,
    pub limit: usize,
}

#[derive(Clone, Debug, PartialEq)]
pub struct LiveRows {
    pub rows: Vec<ConversationListEntry>,
    pub open: Vec<ConversationId>,
}

pub struct ListScope<'a> {
    pub reader: &'a Reader,
    pub owner: &'a PrincipalId,
    pub policy: Option<&'a dyn ConversationAccessPolicyEvaluator>,
}

impl ConversationService {
    pub async fn list_changes(
        &self,
        caller: ConversationCaller,
        archived: bool,
        scope: &ListScope<'_>,
        catalogue: &Owner,
        page: ChangePage,
    ) -> Result<ListChanges, ConversationError> {
        let _admission = self.admit().await?;
        caller.actor()?;
        let own = Owner::person(caller.organization_id.clone(), scope.owner.clone());
        let reached = match scope.reader {
            Reader::Owner => self.reached_owners(&caller, own)?,
            _ => vec![own],
        };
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
        let running = self.running_ids(&admitted).await;
        let channels = self.listed_channels(listed_ids(&admitted)).await?;
        let entries = list_entries(
            &admitted,
            &running,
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

    pub async fn live_list_rows(
        &self,
        caller: ConversationCaller,
        archived: bool,
        scope: &ListScope<'_>,
        also: &[ConversationId],
    ) -> Result<LiveRows, ConversationError> {
        let _admission = self.admit().await?;
        caller.actor()?;
        let open: Vec<ConversationId> = {
            let live = self.inner.conversations.lock().await;
            live.keys().cloned().collect()
        };
        let mut ids = open.clone();
        ids.extend(also.iter().cloned());
        ids.sort_by_key(ToString::to_string);
        ids.dedup();
        if ids.is_empty() {
            return Ok(LiveRows {
                rows: Vec::new(),
                open,
            });
        }
        let own = Owner::person(caller.organization_id.clone(), scope.owner.clone());
        let reached = match scope.reader {
            Reader::Owner => self.reached_owners(&caller, own)?,
            _ => vec![own],
        };
        let listed = self
            .inner
            .listing
            .listed(&ids, archived, scope.reader)
            .await?
            .into_iter()
            .filter(|row| reached.iter().any(|owner| row.conversation.allows(owner)))
            .collect();
        let admitted =
            self.admitted_for(listed, &caller, scope.reader, scope.owner, scope.policy)?;
        let running = self.running_ids(&admitted).await;
        let channels = self.listed_channels(listed_ids(&admitted)).await?;
        Ok(LiveRows {
            rows: list_entries(
                &admitted,
                &running,
                &channels,
                scope.reader,
                &self.asks_for_list(&caller),
            ),
            open,
        })
    }
}
