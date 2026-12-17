//! Saved mirrors of an MCP issue provider's items, what the store keeps of
//! them and the one page write that moves them (docs/state/services/gateway/
//! provider-mirror-sync.md, provider-scopes.md; ProviderMirrorSync.tla).

use super::{IssueFuture, NewIssue};
use crate::domain::{IssueId, ProjectId, ProviderFields};
use nessa_auth::domain::Owner;

/// The source version a sync read: every write names it and lands only while
/// the project still takes its issues from this registration at it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MirrorBinding {
    pub owner: Owner,
    pub project: ProjectId,
    pub registration: String,
    pub version: u64,
}

/// Where the sync of one scope stands. `epoch` moves on with every scan the
/// scope starts; a page fetched under an older one cannot commit.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScopeRow {
    pub scope: String,
    pub epoch: u64,
    pub cursor: Option<String>,
    pub scanning: bool,
    pub scan_cursor: Option<String>,
}

impl ScopeRow {
    /// The cursor the next page is asked from.
    pub fn next_from(&self) -> Option<&str> {
        if self.scanning {
            self.scan_cursor.as_deref()
        } else {
            self.cursor.as_deref()
        }
    }
}

/// A handle the store knows, and where its mirror stands.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MirrorLinkRow {
    pub handle: String,
    pub issue: Option<IssueId>,
    pub scope: String,
    pub item: String,
    pub version: String,
    pub shared: bool,
}

/// What the item said, saved beside its issue row as sent.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MirrorExtras {
    pub native: Option<String>,
    pub url: Option<String>,
    /// The provider's own name for the workflow state.
    pub state: Option<String>,
}

/// A shared mirror as a provider board card shows it.
#[derive(Debug, Clone)]
pub struct MirrorCard {
    pub issue: crate::domain::Issue,
    pub state: Option<String>,
}

/// The issue row a shareable read changes.
#[derive(Debug, Clone)]
pub enum Shared {
    /// The handle has no issue yet: mint one.
    Open(Box<NewIssue>),
    /// The handle's issue moves to what the read said. The store makes the
    /// change from the row as it stands in the page's transaction, so an
    /// earlier write of the same page never makes it stale.
    Follow {
        issue: IssueId,
        fields: Box<ProviderFields>,
    },
}

/// One change of a page, after the gateway read its item.
#[derive(Debug, Clone)]
pub enum MirrorWrite {
    /// A shareable put read whole.
    Share {
        handle: String,
        item: String,
        version: String,
        extras: MirrorExtras,
        issue: Shared,
    },
    /// A put whose read was superseded (`conflict`): its identity and
    /// address apply, its content waits for a later put.
    Place {
        handle: String,
        item: String,
        version: String,
    },
    /// A local-only put, or a read that answered `gone`: the mirror is
    /// withdrawn, keeping its id. Unknown handles are skipped.
    Withdraw { handle: String },
    /// A `remove`: closes the mirror only while its link sits in this scope.
    Remove { handle: String },
}

impl MirrorWrite {
    pub fn handle(&self) -> &str {
        match self {
            Self::Share { handle, .. }
            | Self::Place { handle, .. }
            | Self::Withdraw { handle }
            | Self::Remove { handle } => handle,
        }
    }
}

/// One page of one scope, to commit in one transaction.
#[derive(Debug, Clone)]
pub struct MirrorPage {
    pub scope: String,
    /// The scope's epoch, scan state and cursor the page was asked under.
    pub epoch: u64,
    pub scan: bool,
    pub from: Option<String>,
    pub next: Option<String>,
    pub more: bool,
    pub writes: Vec<MirrorWrite>,
    pub at: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MirrorRefusal {
    /// The source, the scope's epoch, scan state or cursor moved on: drop the
    /// page and read the scope again.
    Fenced,
    /// A handle's issue is not the one the page was planned from (another
    /// write took it first): read the links again and plan the page again.
    Stale,
}

/// What a committed page did, for the sync audit.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PageEffect {
    pub opened: Vec<IssueId>,
    pub followed: usize,
    pub withdrawn: Vec<IssueId>,
    pub skipped: usize,
    /// Scopes an item left without evidence there: each starts a scan.
    pub rescans: Vec<String>,
}

pub trait MirrorStore: Send + Sync {
    /// Makes the scopes the provider attested the ones synced: a new scope
    /// starts with a scan, a scope no longer attested is released and its
    /// mirrors withdrawn. Fenced when the binding is no longer current.
    fn mirror_scopes(
        &self,
        binding: MirrorBinding,
        attested: Vec<String>,
        at: i64,
    ) -> IssueFuture<'_, Result<Vec<ScopeRow>, MirrorRefusal>>;

    fn mirror_links(
        &self,
        binding: MirrorBinding,
        handles: Vec<String>,
    ) -> IssueFuture<'_, Vec<MirrorLinkRow>>;

    fn commit_mirror_page(
        &self,
        binding: MirrorBinding,
        page: MirrorPage,
    ) -> IssueFuture<'_, Result<PageEffect, MirrorRefusal>>;

    /// The registration's shared mirrors, oldest link first, at most
    /// `limit`, and whether there are more.
    fn mirror_cards(
        &self,
        binding: MirrorBinding,
        limit: usize,
    ) -> IssueFuture<'_, (Vec<MirrorCard>, bool)>;

    /// The provider expired the scope's cursor: start a scan from the start,
    /// under a new epoch, if the scope is still at `epoch`.
    fn restart_scan(
        &self,
        binding: MirrorBinding,
        scope: String,
        epoch: u64,
    ) -> IssueFuture<'_, Result<ScopeRow, MirrorRefusal>>;
}

impl Shared {
    /// The issue write a shareable read makes: follow the handle's issue, or
    /// mint one for a handle that has none.
    pub fn for_read(
        link: Option<&MirrorLinkRow>,
        project: &ProjectId,
        item: &str,
        fields: ProviderFields,
        now: i64,
    ) -> Result<Self, crate::domain::ValueError> {
        if let Some(issue) = link.and_then(|link| link.issue.clone()) {
            return Ok(Self::Follow {
                issue,
                fields: Box::new(fields),
            });
        }
        Ok(Self::Open(Box::new(new_mirror(
            project, item, fields, now,
        )?)))
    }
}

/// A new issue standing for a provider's item.
pub fn new_mirror(
    project: &ProjectId,
    item: &str,
    fields: ProviderFields,
    now: i64,
) -> Result<NewIssue, crate::domain::ValueError> {
    use crate::domain::{
        Actor, Entry, EntryId, EntryKind, ExternalIssue, ExternalSource, Issue, IssueEvent,
        IssueNumber, Priority, ProviderItemRef, Tally,
    };
    let id = IssueId::mint();
    let issue = Issue {
        id: id.clone(),
        number: IssueNumber::new(1)?,
        project: project.clone(),
        title: fields.title,
        description: fields.text.description,
        status: fields.status,
        priority: Priority::None,
        labels: fields.labels,
        parent: None,
        external: Vec::new(),
        mirror_of: Some(ExternalIssue::Provider(ProviderItemRef::new(item)?)),
        created_by: Actor::Tracker(ExternalSource::Provider),
        created_at: now,
        updated_at: now,
        version: 0,
        change_seq: 0,
        description_source_bytes: fields.text.cut_from,
        lead: None,
        helpers: Vec::new(),
        tally: Tally::default(),
    };
    let opened = Entry {
        id: EntryId::mint(),
        issue: id,
        at: now,
        author: Actor::Tracker(ExternalSource::Provider),
        kind: EntryKind::Event(IssueEvent::Opened(Box::new(issue.opened()))),
    };
    Ok(NewIssue {
        issue,
        opened,
        only_if: super::Opening::Mirror,
    })
}
