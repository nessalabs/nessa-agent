use super::access::request_turn;
use crate::product::{
    issue_source::{source_view, sync_status},
    issues::{board_access, project_allowed, requested_owner, wire_card, BoardAccess},
    socket::admit_now,
    state::ProductRouteState,
};
use async_trait::async_trait;
use nessa_auth::{application::session::AuthenticatedSession, domain::Owner};
use nessa_gateway_follows::{Followed, NotRead, Place, Read, Refusal, Row, Then, Woken};
use nessa_issues::{
    application::{IssueError, IssuesService, OldClosed, ProjectCount},
    domain::{Issue, ProjectId},
};
use nessa_product_values::{ErrorCode, SharedRefusal};
use nessa_protocol::product::generated::{
    product_method, FollowErrorCode, IssueCard, IssueCounts, IssueFollowParams, IssueFollowed,
    IssueGithubMark, IssueGithubReads, IssueProjectCount, IssueSourceState, FOLLOW_ASK_AGAIN_MS,
    MAX_ISSUE_COUNTS_PROJECTS,
};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeSet, HashMap},
    sync::Arc,
    time::Duration,
};
use tokio::sync::watch;

const ASKS_AGAIN: Duration = Duration::from_millis(FOLLOW_ASK_AGAIN_MS);
const READ_AT_ONCE: usize = 256;
const REQUEST: &str = product_method::ISSUE_FOLLOW;

const _: () =
    assert!(nessa_conversation::domain::MAX_CHANNELS_PER_OWNER < MAX_ISSUE_COUNTS_PROJECTS);

struct Kept {
    service: Arc<IssuesService>,
    changes: watch::Receiver<u64>,
}

pub(in crate::product) struct Issues {
    state: ProductRouteState,
    kept: Option<Kept>,
    owner: Owner,
    project: Option<ProjectId>,
    closed_since: Option<i64>,
}

struct Reader<'a> {
    issues: &'a Issues,
    service: &'a IssuesService,
    session: AuthenticatedSession,
    access: BoardAccess,
}

struct Reach {
    allowed: HashMap<ProjectId, bool>,
    counts: Option<Vec<ProjectCount>>,
}

impl Issues {
    pub(in crate::product) fn new(
        state: &ProductRouteState,
        session: &AuthenticatedSession,
        follow: &IssueFollowParams,
    ) -> Option<Self> {
        let named = follow
            .owner
            .as_ref()
            .map(|owner| (owner.kind.clone(), owner.id.clone()));
        let owner = requested_owner(session, named.as_ref())?;
        let project = follow.project_id.as_deref().map(ProjectId::new);
        let project = project.transpose().ok()?;
        let closed_since = follow.closed_since.map(i64::try_from);
        let kept = state.issues.clone().map(|service| Kept {
            changes: service.watch(&owner, project.as_ref()),
            service,
        });
        Some(Self {
            state: state.clone(),
            kept,
            owner,
            project,
            closed_since: closed_since.transpose().ok()?,
        })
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
    type Caller = AuthenticatedSession;
    type Change = IssueFollowed;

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
        session: &AuthenticatedSession,
        after: Option<&Place>,
    ) -> Result<Read<IssueFollowed>, NotRead> {
        let never = NotRead::Refused(SharedRefusal::NotSupported.into());
        let service = &self.kept.as_ref().ok_or(never)?.service;
        let _turn = request_turn(&self.state).await?;
        let reader = Reader::admit(self, service, session).await?;
        let reach = reader.reach().await?;
        let head = service.head(self.owner.clone()).await.map_err(failed)?;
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
        let (owner, project) = (self.owner.clone(), self.project.clone());
        let changed = service
            .changed_since(owner, project, seq, closed, READ_AT_ONCE)
            .await
            .map_err(failed)?;
        let last = changed.last().map_or(seq, |issue| issue.change_seq);
        let changes = reader.shown(&changed, &reach, place).await?;
        let then = if changed.len() == READ_AT_ONCE {
            Then::ReadOn(place(last))
        } else {
            Then::Rest {
                place: Some(place(last.max(head.change_seq))),
                facts: reader.facts(&reach).await?,
                look_again: self.project.is_none().then_some(ASKS_AGAIN),
            }
        };
        Ok(Read {
            start,
            changes,
            then,
        })
    }
}

impl<'a> Reader<'a> {
    async fn admit(
        issues: &'a Issues,
        service: &'a IssuesService,
        session: &AuthenticatedSession,
    ) -> Result<Self, NotRead> {
        let access = board_access(service, session, &issues.owner, REQUEST)
            .map_err(|_| unavailable())?
            .ok_or_else(not_permitted)?;
        if issues.project.is_none() && access != BoardAccess::Owner {
            return Err(not_permitted());
        }
        Ok(Self {
            issues,
            service,
            session: session.clone(),
            access,
        })
    }

    async fn may_read(&self, project: &ProjectId) -> Result<bool, NotRead> {
        let Issues { state, owner, .. } = self.issues;
        project_allowed(state, &self.session, REQUEST, owner, self.access, project)
            .await
            .map_err(|_| unavailable())
    }

    async fn reach(&self) -> Result<Reach, NotRead> {
        let mut allowed = HashMap::new();
        if let Some(project) = &self.issues.project {
            if !self.may_read(project).await? {
                return Err(not_permitted());
            }
            allowed.insert(project.clone(), true);
            return Ok(Reach {
                allowed,
                counts: None,
            });
        }
        let counts = self.service.project_counts(self.issues.owner.clone());
        let counts = counts.await.map_err(failed)?;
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
    ) -> Result<Vec<Row<IssueFollowed>>, NotRead> {
        let mut rows = Vec::with_capacity(changed.len());
        for issue in changed {
            match reach.allowed.get(&issue.project) {
                Some(true) => rows.push(Row {
                    change: card(wire_card(issue)),
                    place: Some(place(issue.change_seq)),
                }),
                Some(false) => {}
                None => return Err(NotRead::Again(None)),
            }
        }
        Ok(rows)
    }

    async fn facts(&self, reach: &Reach) -> Result<Vec<IssueFollowed>, NotRead> {
        if let Some(counts) = &reach.counts {
            let projects: Vec<_> = counts
                .iter()
                .filter(|count| reach.allowed.get(&count.project) == Some(&true))
                .map(|count| IssueProjectCount {
                    project_id: count.project.as_str().to_owned(),
                    open: u64::from(count.open),
                })
                .collect();
            return Ok(vec![IssueFollowed {
                counts: Some(IssueCounts { projects }),
                ..nothing()
            }]);
        }
        let Some(project) = &self.issues.project else {
            return Ok(Vec::new());
        };
        let mut facts = Vec::new();
        facts.extend(self.source(project).await?);
        facts.extend(self.github(project).await?);
        Ok(facts)
    }

    async fn source(&self, project: &ProjectId) -> Result<Option<IssueFollowed>, NotRead> {
        let Some(sources) = self.service.sources() else {
            return Ok(None);
        };
        if !self.owner_may(product_method::ISSUE_READ_SOURCE).await? {
            return Ok(None);
        }
        let view = sources
            .view(self.issues.owner.clone(), project.clone())
            .await
            .map_err(|_| unavailable())?;
        Ok(Some(IssueFollowed {
            source: Some(IssueSourceState {
                project_id: project.as_str().to_owned(),
                source: source_view(&view),
                sync: sync_status(&view),
                board_revision: view.row.as_ref().and_then(|row| row.provider_revision),
            }),
            ..nothing()
        }))
    }

    async fn github(&self, project: &ProjectId) -> Result<Option<IssueFollowed>, NotRead> {
        let Some(linked) = self.service.linked() else {
            return Ok(None);
        };
        if !self.owner_may(product_method::ISSUE_READ_GITHUB).await? {
            return Ok(None);
        }
        let reads = linked
            .newest_changes(&self.issues.owner, project)
            .into_iter()
            .map(|(issue, mark)| IssueGithubMark {
                issue_id: issue.as_str().to_owned(),
                mark,
            })
            .collect();
        Ok(Some(IssueFollowed {
            github: Some(IssueGithubReads { reads }),
            ..nothing()
        }))
    }

    async fn owner_may(&self, method: &str) -> Result<bool, NotRead> {
        if self.access != BoardAccess::Owner {
            return Ok(false);
        }
        match admit_now(&self.issues.state, &self.session, method).await {
            Ok(_) => Ok(true),
            Err(code) if code == SharedRefusal::NotAllowed.code() => Ok(false),
            Err(_) => Err(unavailable()),
        }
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

fn nothing() -> IssueFollowed {
    IssueFollowed {
        issue: None,
        source: None,
        counts: None,
        github: None,
    }
}

fn card(issue: IssueCard) -> IssueFollowed {
    IssueFollowed {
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
