use super::{IssueFuture, NewIssue};
use crate::domain::{IssueId, ProjectId, ProviderFields};
use nessa_auth::domain::Owner;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MirrorBinding {
    pub owner: Owner,
    pub project: ProjectId,
    pub registration: String,
    pub version: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScopeSet {
    pub rows: Vec<ScopeRow>,
    pub withdrawn: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScopeRow {
    pub scope: String,
    pub epoch: u64,
    pub cursor: Option<String>,
    pub scanning: bool,
    pub scan_cursor: Option<String>,
}

impl ScopeRow {
    pub fn next_from(&self) -> Option<&str> {
        if self.scanning {
            self.scan_cursor.as_deref()
        } else {
            self.cursor.as_deref()
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MirrorLinkRow {
    pub handle: String,
    pub issue: Option<IssueId>,
    pub scope: String,
    pub item: String,
    pub version: String,
    pub shared: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MirrorExtras {
    pub native: Option<String>,
    pub url: Option<String>,
    pub state: Option<String>,
    pub status: Option<crate::domain::Status>,
}

#[derive(Debug, Clone)]
pub struct MirrorCard {
    pub issue: crate::domain::Issue,
    pub state: Option<String>,
}

pub const GITHUB_REGISTRATION: &str = "00000000-0000-4000-8000-676974687562";

pub fn github_scope(repository: u64) -> String {
    format!("repository-{repository}")
}

pub fn github_number(registration: &str, native: Option<&str>) -> Option<u64> {
    github_native(registration, native)?["number"]
        .as_u64()
        .filter(|number| *number > 0)
}

pub fn github_reference(
    registration: &str,
    native: Option<&str>,
) -> Option<crate::domain::GithubIssueRef> {
    let number = github_number(registration, native)?;
    let native = github_native(registration, native)?;
    crate::domain::GithubRepo::parse(native["repository"].as_str()?)
        .ok()?
        .issue(number)
        .ok()
}

fn github_native(registration: &str, native: Option<&str>) -> Option<serde_json::Value> {
    if registration != GITHUB_REGISTRATION {
        return None;
    }
    serde_json::from_str(native?).ok()
}

impl NewIssue {
    pub fn mirroring(mut self, reference: crate::domain::GithubIssueRef) -> Self {
        use crate::domain::{EntryKind, ExternalIssue, IssueEvent};
        self.issue.external = vec![ExternalIssue::Github(reference.clone())];
        self.issue.mirror_of = Some(ExternalIssue::Github(reference));
        self.opened.kind = EntryKind::Event(IssueEvent::Opened(Box::new(self.issue.opened())));
        self
    }
}

#[derive(Debug, Clone)]
pub enum Shared {
    Open {
        new: Box<NewIssue>,
        fields: Box<ProviderFields>,
    },
    Follow {
        issue: IssueId,
        fields: Box<ProviderFields>,
    },
}

#[derive(Debug, Clone)]
pub enum MirrorWrite {
    Share {
        handle: String,
        item: String,
        version: String,
        extras: MirrorExtras,
        issue: Shared,
    },
    Place {
        handle: String,
        item: String,
        version: String,
    },
    Withdraw {
        handle: String,
        item: String,
        version: String,
    },
    Remove {
        handle: String,
    },
}

impl MirrorWrite {
    pub fn handle(&self) -> &str {
        match self {
            Self::Share { handle, .. }
            | Self::Place { handle, .. }
            | Self::Withdraw { handle, .. }
            | Self::Remove { handle } => handle,
        }
    }
}

#[derive(Debug, Clone)]
pub struct MirrorPage {
    pub scope: String,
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
    Fenced,
    Stale,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PageEffect {
    pub opened: Vec<IssueId>,
    pub followed: usize,
    pub withdrawn: Vec<IssueId>,
    pub skipped: usize,
    pub rescans: Vec<String>,
}

pub trait MirrorStore: Send + Sync {
    fn mirror_scopes(
        &self,
        binding: MirrorBinding,
        attested: Vec<String>,
        at: i64,
    ) -> IssueFuture<'_, Result<ScopeSet, MirrorRefusal>>;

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

    fn mirror_cards(
        &self,
        binding: MirrorBinding,
        limit: usize,
    ) -> IssueFuture<'_, (Vec<MirrorCard>, bool)>;

    fn mirror_card(
        &self,
        binding: MirrorBinding,
        issue: IssueId,
    ) -> IssueFuture<'_, Option<MirrorCard>>;

    fn mirror_synced(
        &self,
        binding: MirrorBinding,
        outcome: super::SyncOutcome,
        at: i64,
    ) -> IssueFuture<'_, Result<(), MirrorRefusal>>;

    fn restart_scan(
        &self,
        binding: MirrorBinding,
        scope: String,
        epoch: u64,
    ) -> IssueFuture<'_, Result<ScopeRow, MirrorRefusal>>;
}

impl Shared {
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
        Ok(Self::Open {
            new: Box::new(new_mirror(project, item, fields.clone(), now)?),
            fields: Box::new(fields),
        })
    }
}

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
        status: crate::domain::provider_opening_status(fields.status),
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
