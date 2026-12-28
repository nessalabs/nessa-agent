use std::future::Future;
use std::sync::Arc;

use async_trait::async_trait;
use nessa_cloud_contract::{PageReach, PageRole, PageStanding};
use tokio::sync::OwnedMutexGuard;

use super::{
    sightings::{Sight, Sightings},
    turns::Turns,
    AccountProblem, Accounts, After, ArtifactVersions, AuditRecord, Builder, Caller, DraftView,
    Found, FoundLive, Ledger, LedgerUnavailable, Outcome, PageAct, PageKeys, PageView, PagesAudit,
    Session, SharedContent,
};
use crate::domain::{
    link, whole_link, Elsewhere, Page, PageProblem, PageRecord, Refused, ServiceProblem,
};

#[derive(Clone)]
pub struct World {
    pub accounts: Arc<dyn Accounts>,
    pub artifacts: Arc<dyn ArtifactVersions>,
    pub keys: Arc<dyn PageKeys>,
    pub shared: Arc<dyn SharedContent>,
    pub ledger: Arc<dyn Ledger>,
    pub audit: Arc<dyn PagesAudit>,
    pub entropy: Arc<dyn nessa_cloud_sealing::Entropy>,
}

pub struct Pages {
    pub(super) world: World,
    turns: Arc<Turns>,
    pub(super) sightings: Arc<Sightings>,
}

#[derive(Clone)]
pub(super) struct Acting<'a> {
    pub(super) caller: &'a Caller,
    pub(super) session: &'a Session,
    pub(super) operation: &'a str,
    pub(super) page: Option<&'a str>,
    pub(super) decided_on: Option<u64>,
    pub(super) found: Option<Found>,
    pub(super) act: &'a PageAct,
    pub(super) again: bool,
}

impl Acting<'_> {
    fn known(&self, problem: PageProblem) -> PageProblem {
        match problem {
            PageProblem::Unavailable
            | PageProblem::StorageUnavailable
            | PageProblem::AuditUnavailable
                if self.again =>
            {
                PageProblem::Unconfirmed
            }
            problem => problem,
        }
    }
}

fn unread(problem: PageProblem) -> PageProblem {
    match problem {
        PageProblem::StorageUnavailable => PageProblem::Unconfirmed,
        problem => problem,
    }
}

pub(super) fn person_of<'a>(everyone: &'a [Builder], account: &str) -> Option<&'a Builder> {
    everyone.iter().find(|person| person.account == account)
}

struct OneSignIn(Result<Session, AccountProblem>);

#[async_trait]
impl Accounts for OneSignIn {
    async fn session(&self) -> Result<Session, AccountProblem> {
        self.0.clone()
    }
}

impl Pages {
    pub fn new(world: World) -> Self {
        Self {
            world,
            turns: Arc::default(),
            sightings: Arc::default(),
        }
    }

    #[must_use]
    pub fn signed_in_as(&self, signed_in: Result<Session, AccountProblem>) -> Self {
        let world = World {
            accounts: Arc::new(OneSignIn(signed_in)),
            ..self.world.clone()
        };
        Self {
            world,
            turns: self.turns.clone(),
            sightings: self.sightings.clone(),
        }
    }

    pub(super) async fn session(&self) -> Result<Session, PageProblem> {
        Ok(self.world.accounts.session().await?)
    }

    pub(super) async fn session_to_change(&self) -> Result<Session, PageProblem> {
        self.session().await.map_err(unread)
    }

    pub(super) async fn turn_of_artifact(
        &self,
        session: &Session,
        artifact: &str,
    ) -> OwnedMutexGuard<()> {
        self.turns.take(&session.account.id, artifact).await
    }

    pub(super) async fn turn_of_page(
        &self,
        session: &Session,
        page: &str,
    ) -> Result<(OwnedMutexGuard<()>, Option<PageRecord>), PageProblem> {
        let account = &session.account.id;
        let ledger = &self.world.ledger;
        let unread = |problem: LedgerUnavailable| unread(problem.into());
        let mut record = ledger.page(account, page).await.map_err(unread)?;
        loop {
            let holder = |record: &Option<PageRecord>| {
                record
                    .as_ref()
                    .map_or(page, |record| &record.artifact)
                    .to_owned()
            };
            let turn = self.turns.take(account, &holder(&record)).await;
            let now = ledger.page(account, page).await.map_err(unread)?;
            if holder(&now) == holder(&record) {
                return Ok((turn, now));
            }
            record = now;
        }
    }

    pub(super) async fn answered<Answer>(
        &self,
        again: bool,
        call: impl Future<Output = Result<Answer, ServiceProblem>> + Send,
    ) -> Result<Result<Answer, Refused>, PageProblem> {
        match call.await {
            Ok(answer) => Ok(Ok(answer)),
            Err(ServiceProblem::Refused(refused)) => Ok(Err(Refused {
                maybe_done: refused.maybe_done || again,
                ..refused
            })),
            Err(ServiceProblem::NotSent) if !again => Err(PageProblem::Unavailable),
            Err(ServiceProblem::NotSent | ServiceProblem::Lost) => Err(PageProblem::Unconfirmed),
        }
    }

    pub(super) async fn read<Answer>(
        &self,
        call: impl Future<Output = Result<Answer, ServiceProblem>> + Send,
    ) -> Result<Answer, PageProblem> {
        match self.answered(false, call).await {
            Ok(answer) => answer.map_err(Refused::unseen),
            Err(PageProblem::Unconfirmed) => Err(PageProblem::Unavailable),
            Err(problem) => Err(problem),
        }
    }

    pub(super) async fn read_page(
        &self,
        session: &Session,
        page: &str,
    ) -> Result<Page, PageProblem> {
        self.read(session.pages.read_page(page)).await
    }

    pub(super) async fn elsewhere(
        &self,
        session: &Session,
        page: &str,
    ) -> Result<Box<Elsewhere>, PageProblem> {
        let (seen, page) = self
            .sighted(
                session,
                || self.read_page(session, page),
                |page| {
                    vec![Sight {
                        page: page.clone(),
                        live: None,
                    }]
                },
            )
            .await?;
        let (release, at_ms) = match &page.standing {
            PageStanding::Live { release, since_ms } => (Some(release.clone()), Some(*since_ms)),
            _ => (None, None),
        };
        let made_by = match &release {
            Some(release) => self
                .find_release(session, &page.page, release)
                .await
                .ok()
                .flatten()
                .map(|found| found.created_by),
            None => None,
        };
        let who = match made_by {
            Some(account) => {
                person_of(&session.builders.everyone(&page.page).await, &account).cloned()
            }
            None => None,
        };
        Ok(Box::new(Elsewhere {
            seen,
            change: page.revision,
            release,
            person: who.as_ref().map(|who| who.person.clone()),
            by: who.and_then(|who| who.name),
            at_ms,
        }))
    }

    pub(super) async fn title(
        &self,
        caller: &Caller,
        record: Option<&PageRecord>,
    ) -> Option<String> {
        match record {
            Some(record) => self
                .world
                .artifacts
                .title(caller, &record.artifact)
                .await
                .unwrap_or_default(),
            None => None,
        }
    }

    pub(super) async fn view(
        &self,
        caller: &Caller,
        session: &Session,
        page: Page,
        live: Option<nessa_cloud_contract::LivePage>,
        seen: u64,
    ) -> Result<PageView, PageProblem> {
        let account = &session.account.id;
        let record = self.world.ledger.page(account, &page.page).await?;
        let title = self.title(caller, record.as_ref()).await;
        let live_release = match &page.standing {
            PageStanding::Live { release, .. } => Some(release),
            _ => None,
        };
        let shown_draft = page.draft.as_ref().filter(|_| live.is_some());
        let notes = match (live_release, shown_draft) {
            (None, None) => Vec::new(),
            _ => self.world.ledger.releases(account, &page.page).await?,
        };
        let artifact_version = record.as_ref().and_then(|record| {
            notes
                .iter()
                .find(|note| {
                    Some(&note.release) == live_release && note.artifact == record.artifact
                })
                .map(|note| note.version)
        });
        let draft = match shown_draft {
            Some(draft) => Some(DraftView {
                release: draft.release.clone(),
                url: draft.url.clone(),
                made_here: notes
                    .iter()
                    .find(|note| note.release == draft.release)
                    .map(|note| (note.artifact.clone(), note.version)),
                by: person_of(&session.builders.everyone(&page.page).await, &draft.by)
                    .and_then(|person| person.name.clone()),
                at_ms: draft.at_ms,
                has_live: session
                    .builders
                    .release_has_what_is_live(&page, &draft.release)
                    .await
                    .unwrap_or(false),
            }),
            None => None,
        };
        let role = match (live.as_ref().and_then(|live| live.role), &record) {
            (Some(role), _) => role,
            (None, Some(record)) => record.role,
            (None, None) => self
                .read(session.pages.live_page(&page.page))
                .await?
                .role
                .unwrap_or(PageRole::View),
        };
        Ok(PageView {
            draft,
            url: link(&page, title.as_deref()),
            link: match record.is_none() || title.is_some() {
                true => self.link_of(caller, session, &page, role).await,
                false => None,
            },
            badge: session.account.badge,
            access_fixed: live
                .as_ref()
                .is_some_and(|live| self.world.shared.stays(&page, live)),
            page,
            live,
            record,
            title,
            artifact_version,
            role,
            seen,
        })
    }

    async fn link_of(
        &self,
        caller: &Caller,
        session: &Session,
        page: &Page,
        role: PageRole,
    ) -> Option<String> {
        if page.reach != PageReach::Link {
            return None;
        }
        let link = self.read(session.pages.page_link(&page.page)).await.ok()?;
        let Some(key) = &link.key else {
            return Some(link.url);
        };
        let held = self.key_in_link(caller, session, &page.page, role, key);
        let held = held.await.ok()?;
        whole_link(&link.url, held.secret.expose())
    }

    pub(super) async fn look(
        &self,
        caller: &Caller,
        session: &Session,
        page: &str,
    ) -> Result<PageView, PageProblem> {
        let (seen, sight) = self
            .sighted(
                session,
                || async {
                    let live = self.read(session.pages.live_page(page)).await?;
                    Ok(Sight {
                        page: self.read_page(session, page).await?,
                        live: Some(live),
                    })
                },
                |sight| vec![sight.clone()],
            )
            .await?;
        self.view(caller, session, sight.page, sight.live, seen)
            .await
    }

    async fn found(&self, acting: &Acting<'_>) -> Option<Found> {
        let pages = &acting.session.pages;
        let page = pages.read_page(acting.page?).await.ok()?;
        let live = match acting.act {
            PageAct::SetLive { .. } => pages.live_page(&page.page).await.ok(),
            _ => None,
        };
        Some(Found {
            change: page.revision,
            reach: page.reach,
            url: page.url,
            options: page.options,
            standing: page.standing,
            live: live.map(|live| FoundLive {
                change: live.revision,
                together: live.together,
                anyone: live.anyone,
            }),
        })
    }

    pub(super) async fn asked<'a>(&self, acting: Acting<'a>) -> Result<Acting<'a>, PageProblem> {
        let held = self
            .world
            .ledger
            .request(acting.operation)
            .await
            .map_err(|problem| unread(problem.into()))?;
        let acting = Acting {
            again: held.is_some_and(|held| held.account == acting.session.account.id),
            found: self.found(&acting).await,
            ..acting
        };
        self.record(&acting, Outcome::Requested)
            .await
            .map_err(|problem| acting.known(problem))?;
        Ok(acting)
    }

    pub(super) async fn ended<Answer>(
        &self,
        acting: &Acting<'_>,
        ended: Result<Answer, PageProblem>,
        after: impl Fn(&Answer) -> After,
    ) -> Result<Answer, PageProblem> {
        let ended = ended.map_err(|problem| acting.known(problem));
        let outcome = match &ended {
            Ok(answer) => Outcome::Done(after(answer)),
            Err(problem) => Outcome::Failed {
                cause: problem.cause(),
            },
        };
        match (ended, self.record(acting, outcome).await) {
            (Ok(_), Err(_)) => Err(PageProblem::Unconfirmed),
            (ended, _) => ended,
        }
    }

    pub async fn note(&self, record: &AuditRecord) -> Result<(), PageProblem> {
        Ok(self.world.audit.record(record).await?)
    }

    async fn record(&self, acting: &Acting<'_>, outcome: Outcome) -> Result<(), PageProblem> {
        let record = AuditRecord {
            operation: acting.operation.to_owned(),
            account: acting.session.account.id.clone(),
            caller: acting.caller.clone(),
            page: acting.page.map(str::to_owned),
            decided_on: acting.decided_on,
            found: acting.found.clone(),
            act: acting.act.clone(),
            outcome,
        };
        self.note(&record).await
    }
}
