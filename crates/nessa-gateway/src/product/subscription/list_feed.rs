//! A list subscription as a change feed (docs/state/services/gateway/list-feed.md,
//! model `ListFeed.tla`). The first frame replaces what the client holds.
//! After it, a pass reads only the rows of each catalogue changed past the
//! revision it delivered through, the rows open here whose live facts may
//! have moved, and the peer caches' rows when they changed, and sends the
//! rows that differ from what it sent before. A pass that can no longer say
//! what changed (a new store incarnation, a change in the catalogues the
//! caller reaches, a reader under a policy that may move without a
//! revision) reads every row and sends the difference.

use super::target::envelope_bytes;
use crate::conversation::application::{
    CatalogueHead, ChangeCursor, ChangePage, ConversationError, ConversationService, ListChange,
    ListScope, Reader,
};
use crate::product::{
    conversation::{caller, wire_summary},
    read_access::{self, CatalogueReader},
    shared_chat,
    state::ProductRouteState,
};
use nessa_auth::application::session::AuthenticatedSession;
use nessa_auth::domain::Owner;
use nessa_protocol::conversation::domain::ConversationId;
use nessa_protocol::product::generated::{
    ConversationListed, ConversationSummary, MAX_PAYLOAD_BYTES,
};
use std::collections::{hash_map::DefaultHasher, HashMap, HashSet};
use std::hash::{Hash, Hasher};

/// Rows one store read takes.
const PAGE_ROWS: usize = 256;
/// Rows and removals one frame may carry, as the schema bounds them.
const FRAME_ROWS: usize = 500;
const FRAME_REMOVALS: usize = 1500;
/// A pass whose catalogue changes incarnation while it reads starts over at
/// most this many times before it is refused as unavailable.
const PASS_ATTEMPTS: usize = 3;

/// What one subscription delivered, so the next pass sends only what moved.
pub(super) struct ListFeed {
    subscription_id: String,
    /// Each catalogue's incarnation and the revision delivered through.
    marks: Vec<(Owner, CatalogueHead)>,
    /// A digest of each row the client holds, by conversation id.
    held: HashMap<String, u64>,
    /// The held rows that came from a peer cache.
    shared: HashSet<String>,
    /// A peer cache changed since the shared rows were read.
    shared_moved: bool,
    /// The conversations open here at the last pass.
    open: Vec<ConversationId>,
    started: bool,
}

/// What one pass read, before it is folded into the feed.
struct Read {
    marks: Vec<(Owner, CatalogueHead)>,
    rows: Vec<ConversationSummary>,
    removed: Vec<String>,
    /// Every local row listed now, on a pass that read them all.
    every: Option<HashSet<String>>,
    /// Stored rows of the caller's that could not be read back.
    unreadable: usize,
}

/// The peer caches' rows, when they were read.
struct Shared {
    rows: Vec<ConversationSummary>,
    /// Every peer cache was read: a held shared row not among `rows` left.
    complete: bool,
}

impl ListFeed {
    pub(super) fn new(subscription_id: String) -> Self {
        Self {
            subscription_id,
            marks: Vec::new(),
            held: HashMap::new(),
            shared: HashSet::new(),
            shared_moved: false,
            open: Vec::new(),
            started: false,
        }
    }

    /// A peer cache changed: the next pass reads the shared rows again.
    pub(super) fn shared_moved(&mut self) {
        self.shared_moved = true;
    }

    /// One pass: the frames to send, in order, empty when nothing the client
    /// holds changed. The feed moves only when the pass succeeds.
    ///
    /// # Errors
    /// The listing's, the policy's and the peer cache's admission failures.
    pub(super) async fn pass(
        &mut self,
        state: &ProductRouteState,
        service: &ConversationService,
        session: &AuthenticatedSession,
        scope: &CatalogueReader,
        archived: bool,
        request_id: &str,
    ) -> Result<Vec<ConversationListed>, ConversationError> {
        let who = caller(session, request_id.to_owned());
        let first = Owner::person(who.organization_id.clone(), scope.owner.clone());
        let owners = match scope.reader {
            Reader::Owner => service.reached_catalogues(&who, first)?,
            _ => vec![first],
        };
        let list = ListScope {
            reader: &scope.reader,
            owner: &scope.owner,
            policy: scope.policy.as_deref(),
        };
        let mut every =
            !self.started || scope.policy.is_some() || !same_owners(&owners, &self.marks);
        let mut attempt = 0;
        let read = loop {
            attempt += 1;
            match self
                .read_catalogues(service, &who, archived, &list, &owners, every)
                .await?
            {
                Some(read) => break read,
                None if attempt < PASS_ATTEMPTS => every = true,
                None => return Err(ConversationError::Unavailable),
            }
        };
        let live = service
            .live_list_rows(who.clone(), archived, &list, &self.open)
            .await?;
        let shared = if self.started && read.every.is_none() && !self.shared_moved {
            None
        } else {
            Some(read_shared(state, session, &scope.reader, archived).await?)
        };
        let mut named: HashMap<String, usize> = HashMap::new();
        let mut rows: Vec<ConversationSummary> = Vec::new();
        let mut put = |row: ConversationSummary| match named.get(&row.conversation_id) {
            Some(&at) => rows[at] = row,
            None => {
                named.insert(row.conversation_id.clone(), rows.len());
                rows.push(row);
            }
        };
        for row in read.rows {
            put(row);
        }
        for entry in live.rows {
            put(wire_summary(entry));
        }
        let mut shared_now = self.shared.clone();
        if let Some(shared) = shared {
            let read: HashSet<String> = shared
                .rows
                .iter()
                .map(|row| row.conversation_id.clone())
                .collect();
            if shared.complete {
                shared_now = read;
            } else {
                shared_now.extend(read);
            }
            for row in shared.rows {
                put(row);
            }
        }
        let mut removed: Vec<String> = read.removed;
        removed.retain(|id| !named.contains_key(id));
        for id in self.shared.difference(&shared_now) {
            if !named.contains_key(id) {
                removed.push(id.clone());
            }
        }
        if let Some(every) = &read.every {
            for id in self.held.keys() {
                if !every.contains(id) && !shared_now.contains(id) && !named.contains_key(id) {
                    removed.push(id.clone());
                }
            }
        }
        removed.sort();
        removed.dedup();
        let replace = !self.started;
        let mut held = self.held.clone();
        let mut fresh: Vec<ConversationSummary> = rows
            .into_iter()
            .filter(|row| {
                let digest = digest(row);
                held.insert(row.conversation_id.clone(), digest) != Some(digest)
            })
            .collect();
        let removed: Vec<String> = removed
            .into_iter()
            .filter(|id| held.contains_key(id))
            .collect();
        for id in &removed {
            held.remove(id);
        }
        fresh.sort_by(|left, right| {
            right
                .updated_at_ms
                .cmp(&left.updated_at_ms)
                .then_with(|| left.conversation_id.cmp(&right.conversation_id))
        });
        read_access::admit_index_rows(state, session, &fresh).await?;
        if read.unreadable > 0 {
            tracing::warn!(
                rows = read.unreadable,
                "stored conversations were left out of the list: they could not be read"
            );
        }
        let frames = if replace || !fresh.is_empty() || !removed.is_empty() {
            frames(
                &self.subscription_id,
                replace,
                fresh,
                if replace { Vec::new() } else { removed },
                state.view_clock.unix_milliseconds(),
            )
        } else {
            Vec::new()
        };
        self.marks = read.marks;
        self.held = held;
        self.shared = shared_now;
        self.shared_moved = false;
        self.open = live.open;
        self.started = true;
        Ok(frames)
    }

    /// Each catalogue's rows past its mark, or every row when `every`.
    /// `None` when a catalogue's incarnation is not the one marked, or moved
    /// while its pages were read: the pass reads every row instead.
    async fn read_catalogues(
        &self,
        service: &ConversationService,
        who: &crate::conversation::application::ConversationCaller,
        archived: bool,
        list: &ListScope<'_>,
        owners: &[Owner],
        every: bool,
    ) -> Result<Option<Read>, ConversationError> {
        let mut read = Read {
            marks: Vec::with_capacity(owners.len()),
            rows: Vec::new(),
            removed: Vec::new(),
            every: every.then(HashSet::new),
            unreadable: 0,
        };
        for owner in owners {
            let mark = (!every)
                .then(|| {
                    self.marks
                        .iter()
                        .find(|(marked, _)| marked == owner)
                        .map(|(_, head)| head)
                })
                .flatten();
            let since = mark.map_or(0, |head| head.revision);
            let mut after: Option<ChangeCursor> = None;
            let mut incarnation: Option<String> = mark.map(|head| head.incarnation.clone());
            let head = loop {
                let page = service
                    .list_changes(
                        who.clone(),
                        archived,
                        list,
                        owner,
                        ChangePage {
                            since,
                            after: after.take(),
                            limit: PAGE_ROWS,
                        },
                    )
                    .await?;
                match &incarnation {
                    Some(known) if *known != page.head.incarnation => return Ok(None),
                    Some(_) => {}
                    None => incarnation = Some(page.head.incarnation.clone()),
                }
                read.unreadable += usize::from(page.unreadable);
                for (_, row) in page.rows {
                    match row {
                        ListChange::Listed(entry) => {
                            if let Some(every) = read.every.as_mut() {
                                every.insert(entry.conversation_id.clone());
                            }
                            read.rows.push(wire_summary(*entry));
                        }
                        ListChange::Removed(id) => {
                            if read.every.is_none() {
                                read.removed.push(id);
                            }
                        }
                    }
                }
                match page.next {
                    Some(next) => after = Some(next),
                    None => break page.head,
                }
            };
            read.marks.push((owner.clone(), head));
        }
        Ok(Some(read))
    }
}

/// The owners a pass reads are the ones the feed holds marks for.
fn same_owners(owners: &[Owner], marks: &[(Owner, CatalogueHead)]) -> bool {
    owners.len() == marks.len()
        && owners
            .iter()
            .all(|owner| marks.iter().any(|(marked, _)| marked == owner))
}

/// The chats a peer granted, from the peer cache, when Cedar's `owner.list`
/// allows this caller that catalogue. Not the owner's list, or no cache: no
/// rows. A cache that cannot be read is no rows and incomplete, so the rows
/// held from it stay.
async fn read_shared(
    state: &ProductRouteState,
    session: &AuthenticatedSession,
    reader: &Reader,
    archived: bool,
) -> Result<Shared, ConversationError> {
    let none = |complete| Shared {
        rows: Vec::new(),
        complete,
    };
    if !matches!(reader, Reader::Owner) {
        return Ok(none(true));
    }
    if !shared_chat::catalogue_admitted(state, session, true).await? {
        return Ok(none(true));
    }
    let Some(chats) = shared_chat::source(state) else {
        return Ok(none(true));
    };
    match chats.list(archived).await {
        Ok(catalogue) => {
            let local = shared_chat::local_ids(state, &catalogue.rows).await?;
            Ok(Shared {
                rows: shared_chat::omit_local(catalogue.rows, &local),
                complete: catalogue.complete,
            })
        }
        Err(error) => {
            tracing::warn!(
                error = %error,
                "shared chats were left out of the conversation list"
            );
            Ok(none(false))
        }
    }
}

fn digest(row: &ConversationSummary) -> u64 {
    let mut hasher = DefaultHasher::new();
    serde_json::to_string(row)
        .expect("generated row serializes")
        .hash(&mut hasher);
    hasher.finish()
}

/// `rows` and `removed` cut into frames that each fit the socket's bound.
/// Only the first says `replace`, and only the last says `complete`: the
/// pass ends with it.
fn frames(
    subscription_id: &str,
    replace: bool,
    rows: Vec<ConversationSummary>,
    removed: Vec<String>,
    server_now_ms: u64,
) -> Vec<ConversationListed> {
    let empty = |replace| ConversationListed {
        subscription_id: subscription_id.to_owned(),
        replace,
        conversations: Vec::new(),
        removed: Vec::new(),
        complete: false,
        server_now_ms,
    };
    let base = serde_json::to_string(&empty(true))
        .expect("generated payload serializes")
        .len();
    let budget = (MAX_PAYLOAD_BYTES as usize).saturating_sub(envelope_bytes());
    let mut frames = vec![empty(replace)];
    let mut size = base;
    let start = |frames: &mut Vec<ConversationListed>, size: &mut usize| {
        frames.push(empty(false));
        *size = base;
    };
    for row in rows {
        let bytes = serde_json::to_string(&row)
            .expect("generated row serializes")
            .len()
            + 1;
        let frame = frames.last().expect("one frame");
        if !frame.conversations.is_empty()
            && (size + bytes > budget || frame.conversations.len() == FRAME_ROWS)
        {
            start(&mut frames, &mut size);
        }
        size += bytes;
        frames
            .last_mut()
            .expect("one frame")
            .conversations
            .push(row);
    }
    for id in removed {
        let bytes = id.len() + 3;
        let frame = frames.last().expect("one frame");
        if (!frame.conversations.is_empty() || !frame.removed.is_empty())
            && (size + bytes > budget || frame.removed.len() == FRAME_REMOVALS)
        {
            start(&mut frames, &mut size);
        }
        size += bytes;
        frames.last_mut().expect("one frame").removed.push(id);
    }
    if let Some(last) = frames.last_mut() {
        last.complete = true;
    }
    frames
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(n: usize, preview: usize) -> ConversationSummary {
        ConversationSummary {
            conversation_id: format!("00000000-0000-4000-8000-{n:012}"),
            title: Some(format!("chat {n}")),
            preview: Some("x".repeat(preview)),
            created_at_ms: 1,
            updated_at_ms: n as u64,
            running: false,
            running_since_ms: None,
            plan: None,
            archived: false,
            channel_id: None,
            ask: None,
            questions: None,
        }
    }

    #[test]
    fn rows_too_many_for_one_frame_go_in_several_that_each_fit() {
        let rows: Vec<_> = (0..400).map(|n| row(n, 400)).collect();
        let sent = frames("s", true, rows, Vec::new(), 1);
        assert!(sent.len() > 1);
        assert!(sent[0].replace);
        assert!(sent[1..].iter().all(|frame| !frame.replace));
        assert!(sent[..sent.len() - 1].iter().all(|frame| !frame.complete));
        assert!(sent.last().expect("frames").complete);
        assert_eq!(
            sent.iter()
                .map(|frame| frame.conversations.len())
                .sum::<usize>(),
            400
        );
        for frame in &sent {
            let text = serde_json::to_string(frame).expect("serializes");
            assert!(text.len() + envelope_bytes() <= MAX_PAYLOAD_BYTES as usize);
        }
    }

    #[test]
    fn an_empty_replay_is_one_replacing_frame() {
        let sent = frames("s", true, Vec::new(), Vec::new(), 1);
        assert_eq!(sent.len(), 1);
        assert!(sent[0].replace && sent[0].complete);
    }

    #[test]
    fn a_row_digest_follows_every_field_the_client_sees() {
        let idle = row(1, 10);
        let mut running = row(1, 10);
        running.running = true;
        assert_ne!(digest(&idle), digest(&running));
        assert_eq!(digest(&idle), digest(&row(1, 10)));
    }
}
