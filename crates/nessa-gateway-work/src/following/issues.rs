use std::{
    collections::{BTreeSet, HashMap},
    sync::Arc,
    time::Duration,
};

use async_trait::async_trait;
use nessa_auth::{application::session::AuthenticatedSession, domain::Owner};
use nessa_contract_work::{
    limits::MAX_ISSUE_COUNTS_PROJECTS,
    methods::names::{ISSUES_FOLLOW, ISSUES_GET_GITHUB, ISSUES_GET_SOURCE},
    shapes::{
        IssueCard, IssueCounts, IssueErrorCode, IssueGithubMark, IssueGithubReads,
        IssueProjectCount, IssueSourceState, IssuesFollowParams, IssuesFollowed,
    },
};
use nessa_gateway_follows::{Followed, NotRead, Place, Read, Refusal, Row, Then, Woken};
use nessa_gateway_frame::{follows::Admitted, FollowCheck};
use nessa_issues::{
    application::{IssueError, IssuesService, OldClosed, ProjectCount, SharedAction, SourceView},
    domain::{Issue, ProjectId},
};
use nessa_issues_wire::{source_view, sync_status, wire_card};
use nessa_product_values::{
    limits::FOLLOW_ASK_AGAIN_MS, shapes::FollowErrorCode, SharedRefusal,
};
use sha2::{Digest, Sha256};
use tokio::sync::watch;

const ASKS_AGAIN: Duration = Duration::from_millis(FOLLOW_ASK_AGAIN_MS);
const READ_AT_ONCE: usize = 256;
const GATHERS: Duration = Duration::from_millis(250);

const _: () =
    assert!(nessa_conversation::domain::MAX_CHANNELS_PER_OWNER < MAX_ISSUE_COUNTS_PROJECTS);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IssueBoardAccess {
    Owner,
    Shared(SharedAction),
}

#[derive(Clone, Copy, Debug)]
pub struct IssueFollowUnavailable;

#[derive(Clone, Copy, Debug)]
pub struct ProviderNotKnown;

#[async_trait]
pub trait IssuesFollowDoor: Send + Sync {
    fn requested_owner(
        &self,
        session: &AuthenticatedSession,
        named: Option<&(String, String)>,
    ) -> Option<Owner>;

    fn board_access(
        &self,
        service: &IssuesService,
        session: &AuthenticatedSession,
        owner: &Owner,
        method: &'static str,
    ) -> Result<Option<IssueBoardAccess>, IssueFollowUnavailable>;

    async fn plugin_reads(
        &self,
        owner: &Owner,
        project: &ProjectId,
    ) -> Result<(), IssueErrorCode>;

    async fn project_allowed(
        &self,
        session: &AuthenticatedSession,
        follow_id: &str,
        owner: &Owner,
        access: IssueBoardAccess,
        project: &ProjectId,
    ) -> Result<bool, IssueErrorCode>;

    async fn available_provider(
        &self,
        session: &AuthenticatedSession,
        follow_id: &str,
        project: &ProjectId,
        view: &SourceView,
    ) -> Result<Option<String>, ProviderNotKnown>;

    async fn admit_method(
        &self,
        session: &AuthenticatedSession,
        method: &'static str,
    ) -> Result<bool, IssueFollowUnavailable>;
}

struct Kept {
    service: Arc<IssuesService>,
    changes: watch::Receiver<u64>,
}

#[derive(Clone)]
pub struct IssuesFollowBoard {
    door: Arc<dyn IssuesFollowDoor>,
    issues: Option<Arc<IssuesService>>,
    follow_id: String,
    owner: Owner,
    project: Option<ProjectId>,
    plugin: bool,
}

pub struct Issues {
    board: IssuesFollowBoard,
    kept: Option<Kept>,
    closed_since: Option<i64>,
}

struct Reader<'a> {
    board: &'a IssuesFollowBoard,
    service: &'a IssuesService,
    session: &'a AuthenticatedSession,
    access: IssueBoardAccess,
}

struct Facts {
    told: Vec<IssuesFollowed>,
    unread: bool,
}

struct Reach {
    allowed: HashMap<ProjectId, bool>,
    counts: Option<Vec<ProjectCount>>,
}

impl IssuesFollowBoard {
    pub async fn access(
        &self,
        session: &AuthenticatedSession,
    ) -> Result<Option<IssueBoardAccess>, NotRead> {
        let Some(service) = &self.issues else {
            return Ok(None);
        };
        if self.plugin {
            return self.plugin_access().await.map(Some);
        }
        let access = self
            .door
            .board_access(service, session, &self.owner, ISSUES_FOLLOW)
            .map_err(|_| unavailable())?
            .ok_or_else(not_permitted)?;
        let permitted = match &self.project {
            Some(project) => self.may_read(session, access, project).await?,
            None => access == IssueBoardAccess::Owner,
        };
        permitted.then_some(Some(access)).ok_or_else(not_permitted)
    }

    async fn plugin_access(&self) -> Result<IssueBoardAccess, NotRead> {
        let project = self.project.as_ref().ok_or_else(not_permitted)?;
        match self.door.plugin_reads(&self.owner, project).await {
            Ok(()) => Ok(IssueBoardAccess::Owner),
            Err(IssueErrorCode::Unavailable) => Err(unavailable()),
            Err(_) => Err(not_permitted()),
        }
    }

    async fn may_read(
        &self,
        session: &AuthenticatedSession,
        access: IssueBoardAccess,
        project: &ProjectId,
    ) -> Result<bool, NotRead> {
        self.door
            .project_allowed(session, &self.follow_id, &self.owner, access, project)
            .await
            .map_err(|_| unavailable())
    }
}

#[async_trait]
impl FollowCheck for IssuesFollowBoard {
    type Proof = Option<IssueBoardAccess>;

    async fn check(
        &self,
        session: &AuthenticatedSession,
    ) -> Result<Option<IssueBoardAccess>, NotRead> {
        self.access(session).await
    }
}

impl Issues {
    pub fn open(
        door: Arc<dyn IssuesFollowDoor>,
        issues: Option<Arc<IssuesService>>,
        session: &AuthenticatedSession,
        plugin: bool,
        follow: &IssuesFollowParams,
    ) -> Option<(Self, IssuesFollowBoard)> {
        let named = follow
            .owner
            .as_ref()
            .map(|owner| (owner.kind.clone(), owner.id.clone()));
        let owner = door.requested_owner(session, named.as_ref())?;
        let project = follow.project_id.as_deref().map(ProjectId::new);
        let project = project.transpose().ok()?;
        let closed_since = follow.closed_since.map(i64::try_from).transpose().ok()?;
        let kept = issues.clone().map(|service| Kept {
            changes: service.watch(&owner, project.as_ref()),
            service,
        });
        let board = IssuesFollowBoard {
            door,
            issues,
            follow_id: follow.follow_id.clone(),
            owner,
            project,
            plugin,
        };
        Some((
            Self {
                board: board.clone(),
                kept,
                closed_since,
            },
            board,
        ))
    }

    fn hidden(&self, reach: &Reach) -> String {
        let hidden: BTreeSet<_> = reach
            .allowed
            .iter()
            .filter(|(_, allowed)| !**allowed)
            .map(|(project, _)| project.as_str())
            .collect();
        if hidden.is_empty() {
            return "all".to_owned();
        }
        let mut hash = Sha256::new();
        for project in hidden {
            hash.update(project);
            hash.update(b"\n");
        }
        hash.finalize()[..8]
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect()
    }
}

#[async_trait]
impl Followed for Issues {
    type Caller = Admitted<Option<IssueBoardAccess>>;
    type Change = IssuesFollowed;

    async fn changed(&mut self) -> Woken {
        let Some(kept) = &mut self.kept else {
            return Woken::Closed;
        };
        match kept.changes.changed().await {
            Ok(()) => Woken::Changed,
            Err(_) => Woken::Closed,
        }
    }

    async fn read(
        &mut self,
        caller: &Admitted<Option<IssueBoardAccess>>,
        after: Option<&Place>,
    ) -> Result<Read<IssuesFollowed>, NotRead> {
        let never = || NotRead::Refused(SharedRefusal::NotSupported.into());
        let service = &self.kept.as_ref().ok_or_else(never)?.service;
        let access = caller.proof.ok_or_else(never)?;
        let reader = Reader {
            board: &self.board,
            service,
            session: &caller.session,
            access,
        };
        let reach = reader.reach().await?;
        let head = service
            .head(self.board.owner.clone())
            .await
            .map_err(failed)?;
        let told = Told {
            history: head.incarnation,
            closed_since: self.closed_since,
            hidden: self.hidden(&reach),
        };
        let at = after.and_then(|after| told.position(after, head.change_seq));
        let start = at.is_none();
        let Position { seq, until } = at.unwrap_or(Position {
            seq: 0,
            until: head.change_seq,
        });
        let place = |seq| told.place(&Position { seq, until });
        let closed = OldClosed {
            until,
            since: self.closed_since,
        };
        let owner = self.board.owner.clone();
        let project = self.board.project.clone();
        let changed = service
            .changed_since(owner, project, seq, closed, READ_AT_ONCE)
            .await
            .map_err(failed)?;
        let last = changed.last().map_or(seq, |issue| issue.change_seq);
        let changes = reader.shown(&changed, &reach, place).await?;
        let then = if changed.len() == READ_AT_ONCE {
            Then::ReadOn(Some(place(last)))
        } else {
            let Facts { told, unread } = reader.facts(&reach).await?;
            Then::Rest {
                place: Some(place(last.max(head.change_seq))),
                facts: told,
                look_again: (unread || self.board.project.is_none()).then_some(ASKS_AGAIN),
            }
        };
        Ok(Read {
            start,
            changes,
            then,
        })
    }

    fn gathers(&self) -> Duration {
        match self.board.project {
            Some(_) => Duration::ZERO,
            None => GATHERS,
        }
    }
}

impl Reader<'_> {
    async fn may_read(&self, project: &ProjectId) -> Result<bool, NotRead> {
        let (board, access) = (self.board, self.access);
        board.may_read(self.session, access, project).await
    }

    async fn reach(&self) -> Result<Reach, NotRead> {
        if let Some(project) = &self.board.project {
            return Ok(Reach {
                allowed: HashMap::from([(project.clone(), true)]),
                counts: None,
            });
        }
        let counts = self.service.project_counts(self.board.owner.clone());
        let counts = counts.await.map_err(failed)?;
        let mut allowed = HashMap::new();
        for count in &counts {
            let may_read = self.may_read(&count.project).await?;
            allowed.insert(count.project.clone(), may_read);
        }
        Ok(Reach {
            allowed,
            counts: Some(counts),
        })
    }

    async fn shown(
        &self,
        changed: &[Issue],
        reach: &Reach,
        place: impl Fn(u64) -> Place,
    ) -> Result<Vec<Row<IssuesFollowed>>, NotRead> {
        let mut rows = Vec::with_capacity(changed.len());
        for issue in changed {
            let may_read = match reach.allowed.get(&issue.project) {
                Some(may_read) => *may_read,
                None => self.may_read(&issue.project).await?,
            };
            if may_read {
                rows.push(Row {
                    change: card(wire_card(issue)),
                    place: Some(place(issue.change_seq)),
                });
            }
        }
        Ok(rows)
    }

    async fn facts(&self, reach: &Reach) -> Result<Facts, NotRead> {
        if let Some(counts) = &reach.counts {
            let projects: Vec<_> = counts
                .iter()
                .filter(|count| reach.allowed.get(&count.project) == Some(&true))
                .map(|count| IssueProjectCount {
                    project_id: count.project.as_str().to_owned(),
                    open: u64::from(count.open),
                })
                .collect();
            return Ok(Facts {
                told: vec![IssuesFollowed {
                    counts: Some(IssueCounts { projects }),
                    ..nothing()
                }],
                unread: false,
            });
        }
        let mut facts = Facts {
            told: Vec::new(),
            unread: false,
        };
        if let Some(project) = &self.board.project {
            self.source(project, &mut facts).await?;
            self.github(project, &mut facts).await?;
        }
        Ok(facts)
    }

    async fn source(&self, project: &ProjectId, facts: &mut Facts) -> Result<(), NotRead> {
        let Some(sources) = self.service.sources() else {
            return Ok(());
        };
        if !self.also_may(ISSUES_GET_SOURCE).await? {
            return Ok(());
        }
        let owner = self.board.owner.clone();
        let Ok(view) = sources.view(owner, project.clone()).await else {
            facts.unread = true;
            facts.told.push(IssuesFollowed {
                source_unreadable: Some(true),
                ..nothing()
            });
            return Ok(());
        };
        let provider = self.provider(project, &view).await;
        facts.unread = provider.is_err();
        facts.told.push(IssuesFollowed {
            source: Some(IssueSourceState {
                available_provider: provider.unwrap_or_default(),
                project_id: project.as_str().to_owned(),
                source: source_view(&view),
                sync: sync_status(&view),
                board_revision: view.row.as_ref().and_then(|row| row.provider_revision),
            }),
            ..nothing()
        });
        Ok(())
    }

    async fn provider(
        &self,
        project: &ProjectId,
        view: &SourceView,
    ) -> Result<Option<String>, ProviderNotKnown> {
        let own = self.board.door.requested_owner(self.session, None);
        if own.as_ref() != Some(&self.board.owner) {
            return Ok(None);
        }
        self.board
            .door
            .available_provider(self.session, &self.board.follow_id, project, view)
            .await
    }

    async fn github(&self, project: &ProjectId, facts: &mut Facts) -> Result<(), NotRead> {
        let Some(linked) = self.service.linked() else {
            return Ok(());
        };
        if !self.also_may(ISSUES_GET_GITHUB).await? {
            return Ok(());
        }
        let reads = linked
            .newest_changes(&self.board.owner, project)
            .into_iter()
            .map(|(issue, mark)| IssueGithubMark {
                issue_id: issue.as_str().to_owned(),
                mark,
            })
            .collect();
        facts.told.push(IssuesFollowed {
            github: Some(IssueGithubReads { reads }),
            ..nothing()
        });
        Ok(())
    }

    async fn also_may(&self, method: &'static str) -> Result<bool, NotRead> {
        if self.board.plugin {
            return Ok(false);
        }
        let access =
            self.board
                .door
                .board_access(self.service, self.session, &self.board.owner, method);
        if access.map_err(|_| unavailable())? != Some(self.access) {
            return Ok(false);
        }
        self.board
            .door
            .admit_method(self.session, method)
            .await
            .map_err(|_| unavailable())
    }
}

#[derive(Debug, PartialEq, Eq)]
struct Position {
    seq: u64,
    until: u64,
}

struct Told {
    history: String,
    closed_since: Option<i64>,
    hidden: String,
}

impl Told {
    fn reach(&self) -> String {
        let since = self
            .closed_since
            .map_or_else(String::new, |at| at.to_string());
        format!("{since}/{}/{}", self.hidden, self.history)
    }

    fn place(&self, at: &Position) -> Place {
        Place::new(format!("{}/{}/{}", at.seq, at.until, self.reach()))
    }

    fn position(&self, place: &Place, head: u64) -> Option<Position> {
        let mut parts = place.as_str().splitn(3, '/');
        let seq = parts.next()?.parse().ok()?;
        let until = parts.next()?.parse().ok()?;
        let same = parts.next()? == self.reach();
        (same && seq <= head && until <= head).then_some(Position { seq, until })
    }
}

fn nothing() -> IssuesFollowed {
    IssuesFollowed {
        issue: None,
        source: None,
        source_unreadable: None,
        counts: None,
        github: None,
    }
}

fn card(issue: IssueCard) -> IssuesFollowed {
    IssuesFollowed {
        issue: Some(issue),
        ..nothing()
    }
}

fn unavailable() -> NotRead {
    NotRead::Again(Some(SharedRefusal::Unavailable.into()))
}

fn failed(_: IssueError) -> NotRead {
    unavailable()
}

fn not_permitted() -> NotRead {
    NotRead::Refused(Refusal {
        code: FollowErrorCode::IssueNotPermitted.as_str(),
        details: None,
    })
}
