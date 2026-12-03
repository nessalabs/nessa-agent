//! What a list subscription sends after its first frame: the rows of a
//! catalogue changed past the revision it last delivered, and the rows whose
//! live facts (a running turn, its plan, its questions) moved without a
//! revision. Neither reads a transcript or walks the whole catalogue
//! (docs/state/services/gateway/list-feed.md).
use super::{list_entries, listed_ids, ConversationCaller, ConversationError, ConversationService};
use crate::application::{
    CatalogueHead, ChangeCursor, Changed, ConversationAccessPolicyEvaluator, ListedConversation,
    Reader,
};
use nessa_auth::domain::{Owner, PrincipalId};
use nessa_protocol::conversation::domain::ConversationId;
use nessa_protocol::conversation::view::ConversationListEntry;

/// One row a pass over a catalogue's changes took, as a list shows it.
#[derive(Clone, Debug, PartialEq)]
pub enum ListChange {
    /// Put this row in place.
    Listed(Box<ConversationListEntry>),
    /// Take this conversation out of the list.
    Removed(String),
}

/// One page of a catalogue's changes, admitted for the caller.
#[derive(Clone, Debug, PartialEq)]
pub struct ListChanges {
    /// The catalogue's incarnation and head when the page read.
    pub head: CatalogueHead,
    /// In pass order, each with where the pass resumes after it.
    pub rows: Vec<(Option<ChangeCursor>, ListChange)>,
    /// A row of the caller's could not be read back.
    pub unreadable: bool,
    /// Present when more rows remain.
    pub next: Option<ChangeCursor>,
}

/// Which page of a catalogue's changes to read: the rows past `since`,
/// after `after`, at most `limit` of them.
pub struct ChangePage {
    /// The change revision already delivered; zero for every row.
    pub since: u64,
    /// Where the previous page of this pass stopped.
    pub after: Option<ChangeCursor>,
    /// The most rows to take.
    pub limit: usize,
}

/// The rows of the conversations open here and of the ones asked about,
/// and which were open here when read.
#[derive(Clone, Debug, PartialEq)]
pub struct LiveRows {
    /// As the caller's list shows them.
    pub rows: Vec<ConversationListEntry>,
    /// The conversations open here when read.
    pub open: Vec<ConversationId>,
}

/// Where a list's caller reads from.
pub struct ListScope<'a> {
    /// Who is reading.
    pub reader: &'a Reader,
    /// Whose list it is.
    pub owner: &'a PrincipalId,
    /// A paired reader's policy.
    pub policy: Option<&'a dyn ConversationAccessPolicyEvaluator>,
}

impl ConversationService {
    /// One `page` of `catalogue`'s rows changed past its `since` under
    /// `archived`, for `caller`. `catalogue` must be one the caller reaches
    /// ([`Self::reached_catalogues`]). A row the policy does not let the
    /// caller see is removed. With `since` zero this pages through every row.
    ///
    /// # Errors
    /// `InvalidInput` for a catalogue the caller does not reach; the
    /// listing's and the policy's failures otherwise.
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

    /// The rows of the conversations open here now, and of `also`, as the
    /// caller's list under `archived` shows them, so a list can send the
    /// ones whose running turn, plan or questions moved. One the caller may
    /// not list, or that is not under `archived`, is left out. `also` names
    /// the ones open at the last read, so a turn that ended as its
    /// conversation closed is still read once.
    ///
    /// # Errors
    /// The listing's and the policy's failures.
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
