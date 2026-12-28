use nessa_cloud_contract::{
    KeyRef, Mode, PageKind, PageReach, PageRole, PageStanding, StartReleaseRequest,
};
use nessa_publish_core::{
    begin,
    content::{files, kind_of, File, Kind},
    decide, Ask, Begin, Decided, PageNow, Request, Slot, Switch,
};
use tokio::sync::watch;

use super::{
    files::{private_version, public_version, Version},
    first::{first_is_allowed, Mine},
    service::Acting,
    After, ArtifactVersion, AuditRecord, Caller, KeySecret, Outcome, PageAct, PageView, Pages,
    PublishFirst, ReleaseAsk, Session,
};
use crate::domain::{
    content_of, digest, is_made_as, request_id, same_address, Access, Asked, Making, Page,
    PageProblem, PageRecord, PageSlot, Refused, RequestRecord, SwitchCall,
};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Want {
    First(PublishFirst),
    Again { page: String, change: u64 },
}

#[derive(Clone, Debug)]
pub struct Publish {
    pub request: String,
    pub artifact: String,
    pub version: u32,
    pub note: Option<String>,
    pub want: Want,
    pub shown: Option<Shown>,
}

#[derive(Clone, Debug)]
pub struct Shown {
    pub account: String,
    pub url: Option<String>,
    pub stop: watch::Receiver<bool>,
}

pub(super) struct Ready {
    pub(super) kind: PageKind,
    pub(super) files: Vec<File>,
    pub(super) digest: String,
}

pub(super) fn page_kind(kind: Kind) -> PageKind {
    match kind {
        Kind::App => PageKind::App,
        Kind::Doc => PageKind::Doc,
    }
}

pub(super) fn ready(artifact: ArtifactVersion) -> Result<Ready, PageProblem> {
    let kind = kind_of(&artifact.media_type).ok_or(PageProblem::NotPublishable)?;
    if artifact.bytes.is_empty() {
        return Err(PageProblem::NotPublishable);
    }
    Ok(Ready {
        kind: page_kind(kind),
        digest: digest(&artifact.bytes),
        files: files(kind, artifact.bytes),
    })
}

impl Publish {
    pub(super) fn input(&self) -> String {
        let want = match &self.want {
            Want::First(first) => serde_json::json!({
                "access": first.access.reach(),
                "name": first.access.name(),
                "options": first.options,
                "together": first.together,
                "anyone": first.anyone,
            }),
            Want::Again { page, change } => serde_json::json!({"page": page, "change": change}),
        };
        let all = serde_json::json!([self.artifact, self.version, self.note, want]);
        digest(all.to_string().as_bytes())
    }

    fn ask(&self) -> Ask<&str> {
        match &self.want {
            Want::First(_) => Ask::First,
            Want::Again { page, change } => Ask::Again {
                page,
                revision: *change,
            },
        }
    }

    fn still_wanted(&self) -> Result<(), PageProblem> {
        match &self.shown {
            Some(shown) if *shown.stop.borrow() => Err(PageProblem::TurnEnded),
            _ => Ok(()),
        }
    }

    pub(super) fn change(&self) -> Option<u64> {
        match &self.want {
            Want::First(_) => None,
            Want::Again { change, .. } => Some(*change),
        }
    }

    fn page(&self) -> Option<&str> {
        match &self.want {
            Want::First(_) => None,
            Want::Again { page, .. } => Some(page),
        }
    }
}

impl Pages {
    pub async fn publish(
        &self,
        caller: &Caller,
        publish: &Publish,
    ) -> Result<PageView, PageProblem> {
        let act = PageAct::Publish {
            artifact: publish.artifact.clone(),
            version: publish.version,
            access: match &publish.want {
                Want::First(first) => Some(first.access.reach()),
                Want::Again { .. } => None,
            },
            opened: match &publish.want {
                Want::First(first) => Some(first.opened()),
                Want::Again { .. } => None,
            },
        };
        let session = match (self.session_to_change().await, &publish.shown) {
            (Ok(session), Some(shown)) if shown.account != session.account.id => {
                Err((PageProblem::Stale(Box::default()), shown))
            }
            (Err(problem), Some(shown)) => Err((problem, shown)),
            (session, _) => Ok(session?),
        };
        let session = match session {
            Ok(session) => session,
            Err((problem, shown)) => {
                self.note(&AuditRecord {
                    operation: publish.request.clone(),
                    account: shown.account.clone(),
                    caller: caller.clone(),
                    page: publish.page().map(str::to_owned),
                    decided_on: publish.change(),
                    found: None,
                    act,
                    outcome: Outcome::Failed {
                        cause: problem.cause(),
                    },
                })
                .await?;
                return Err(problem);
            }
        };
        let _turn = self.turn_of_artifact(&session, &publish.artifact).await;
        let acting = self
            .asked(Acting {
                caller,
                session: &session,
                operation: &publish.request,
                page: publish.page(),
                decided_on: publish.change(),
                found: None,
                act: &act,
                again: false,
            })
            .await?;
        let ended = self.publish_in_turn(caller, &session, publish).await;
        let page = ended
            .as_ref()
            .ok()
            .map(|page| page.page.clone())
            .or_else(|| publish.page().map(str::to_owned));
        let page = self
            .ended(
                &Acting {
                    page: page.as_deref(),
                    ..acting
                },
                ended,
                After::of,
            )
            .await?;
        self.after(caller, &session, &page.page).await
    }

    pub(super) async fn after(
        &self,
        caller: &Caller,
        session: &Session,
        page: &str,
    ) -> Result<PageView, PageProblem> {
        self.look(caller, session, page)
            .await
            .map_err(|_| PageProblem::Unconfirmed)
    }

    pub(super) async fn publish_in_turn(
        &self,
        caller: &Caller,
        session: &Session,
        publish: &Publish,
    ) -> Result<Page, PageProblem> {
        let account = &session.account.id;
        let ledger = &self.world.ledger;
        let asked = &publish.request;
        let fresh = RequestRecord {
            version: Some(publish.version),
            ..RequestRecord::new(session, publish.input())
        };
        let record = self
            .held(asked, &fresh)
            .await?
            .unwrap_or_else(|| fresh.clone());
        let slot = ledger.slot(account, &publish.artifact).await?;
        let (held, making) = match &slot {
            PageSlot::Empty => (Slot::Empty, None),
            PageSlot::Making(making) => (Slot::Making(making.request.as_str()), Some(making)),
            PageSlot::Page(record) => (Slot::Page(record.page.as_str()), None),
        };
        match begin(held, borrowed(&record.state), publish.ask(), asked) {
            Begin::Send(switch) => {
                self.send_switch(session, asked, &record, &owned(switch), true)
                    .await
            }
            Begin::Published(switch) => self.read_page(session, switch.page).await,
            Begin::Refused => Err(self.refused_before(session, publish, &slot).await?),
            Begin::OtherPage => Err(PageProblem::PageNotFound),
            Begin::Make(request) => {
                let Want::First(first) = &publish.want else {
                    return Err(PageProblem::InvalidRequest);
                };
                let ready = self.first_ready(caller, session, publish, first).await?;
                Self::shown_can_be_made(session, publish, first)?;
                publish.still_wanted()?;
                let record = self.claim(asked, fresh).await?;
                let tried_before = making.is_some();
                let making = making.cloned().unwrap_or_else(|| Making {
                    request: request.to_owned(),
                    kind: ready.kind,
                    access: first.access.clone(),
                });
                let own = Making {
                    request: asked.clone(),
                    kind: ready.kind,
                    access: first.access.clone(),
                };
                let borrowed = making.request != own.request;
                let artifact = &publish.artifact;
                let made = self
                    .make_page(caller, session, artifact, asked, making, tried_before)
                    .await;
                let mine = match made {
                    Err(_)
                        if borrowed && ledger.slot(account, artifact).await? == PageSlot::Empty =>
                    {
                        self.make_page(caller, session, artifact, asked, own, false)
                            .await?
                    }
                    made => made?,
                };
                self.put_live(caller, session, publish, &record, ready, mine)
                    .await
            }
            Begin::Look(page) => {
                let ready = match &publish.want {
                    Want::First(first) => self.first_ready(caller, session, publish, first).await?,
                    Want::Again { .. } => self.ready(caller, publish).await?,
                };
                publish.still_wanted()?;
                let record = self.claim(asked, fresh).await?;
                let mine = match (
                    self.mine(session, &publish.artifact, page, publish, record.again)
                        .await,
                    &publish.want,
                ) {
                    (Err(PageProblem::PageNotFound), Want::First(first)) => {
                        Self::shown_can_be_made(session, publish, first)?;
                        ledger.forget_page(account, page).await?;
                        let making = Making {
                            request: asked.clone(),
                            kind: ready.kind,
                            access: first.access.clone(),
                        };
                        self.make_page(caller, session, &publish.artifact, asked, making, false)
                            .await?
                    }
                    (mine, _) => mine?,
                };
                self.put_live(caller, session, publish, &record, ready, mine)
                    .await
            }
        }
    }

    async fn ready(&self, caller: &Caller, publish: &Publish) -> Result<Ready, PageProblem> {
        ready(
            self.world
                .artifacts
                .version(caller, &publish.artifact, publish.version)
                .await?,
        )
    }

    async fn first_ready(
        &self,
        caller: &Caller,
        session: &Session,
        publish: &Publish,
        first: &PublishFirst,
    ) -> Result<Ready, PageProblem> {
        let ready = self.ready(caller, publish).await?;
        if !first_is_allowed(ready.kind, first) {
            return Err(PageProblem::InvalidRequest);
        }
        self.can_lock(caller, session, &first.access).await?;
        Ok(ready)
    }

    fn shown_can_be_made(
        session: &Session,
        publish: &Publish,
        first: &PublishFirst,
    ) -> Result<(), PageProblem> {
        let shown = publish.shown.as_ref().and_then(|shown| shown.url.as_ref());
        let username = session.account.username.as_deref();
        match (shown, first.access.name()) {
            (Some(url), Some(name)) if !is_made_as(url, &name, username) => {
                Err(PageProblem::Stale(Box::default()))
            }
            _ => Ok(()),
        }
    }

    pub(super) async fn can_lock(
        &self,
        caller: &Caller,
        session: &Session,
        access: &Access,
    ) -> Result<(), PageProblem> {
        match content_of(access.reach()) {
            Mode::Public => Ok(()),
            Mode::Private => Ok(self.world.keys.ready(caller, &session.account.id).await?),
        }
    }

    async fn refused_before(
        &self,
        session: &Session,
        publish: &Publish,
        slot: &PageSlot,
    ) -> Result<PageProblem, PageProblem> {
        let PageSlot::Page(record) = slot else {
            return Ok(PageProblem::PageNotFound);
        };
        let now = self.elsewhere(session, &record.page).await?;
        Ok(match publish.want {
            Want::First(_) => PageProblem::AlreadyPublished(now),
            Want::Again { .. } => PageProblem::Stale(now),
        })
    }

    async fn put_live(
        &self,
        caller: &Caller,
        session: &Session,
        publish: &Publish,
        record: &RequestRecord,
        ready: Ready,
        mut mine: Mine,
    ) -> Result<Page, PageProblem> {
        if mine.record.kind != ready.kind {
            return Err(PageProblem::NotPublishable);
        }
        if mine.page.stopped_by_nessa {
            return Err(PageProblem::Stopped);
        }
        let mut decided = decide(&publish.ask(), now(&mine.page));
        if let (Decided::At(_), Want::First(first)) = (decided, &publish.want) {
            let username = session.account.username.as_deref();
            if !first.access.is_of(&mine.page, username) {
                Self::shown_can_be_made(session, publish, first)?;
            }
            mine = self
                .fit(
                    (caller, session),
                    &publish.request,
                    mine,
                    first,
                    record.again,
                )
                .await?;
            decided = decide(&publish.ask(), now(&mine.page));
        }
        let revision = match decided {
            Decided::At(revision) => revision,
            Decided::AlreadyPublished => {
                return Err(PageProblem::AlreadyPublished(
                    self.elsewhere(session, &mine.page.page).await?,
                ))
            }
            Decided::Moved => {
                return Err(PageProblem::Stale(
                    self.elsewhere(session, &mine.page.page).await?,
                ))
            }
        };
        if !session
            .builders
            .has_what_is_live(caller, &mine.page, &publish.artifact, publish.version)
            .await?
        {
            return Err(PageProblem::Stale(
                self.elsewhere(session, &mine.page.page).await?,
            ));
        }
        if let Some(url) = publish.shown.as_ref().and_then(|shown| shown.url.as_ref()) {
            if !same_address(url, &mine.page.url) {
                return Err(PageProblem::Stale(
                    self.elsewhere(session, &mine.page.page).await?,
                ));
            }
        }
        let page = mine.page.page.clone();
        let ask = ReleaseAsk {
            request: publish.request.clone(),
            page: page.clone(),
            artifact: publish.artifact.clone(),
            version: publish.version,
            note: publish.note.clone(),
        };
        publish.still_wanted()?;
        let release = self
            .send_release(caller, session, &ask, &mine, &ready)
            .await?;
        let switch = SwitchCall {
            page,
            revision,
            release,
            from_draft: false,
        };
        publish.still_wanted()?;
        let record = self.save_switch(&publish.request, record, &switch).await?;
        self.send_switch(session, &publish.request, &record, &switch, false)
            .await
    }

    async fn locked(
        &self,
        caller: &Caller,
        session: &Session,
        Mine { page, record }: &Mine,
        files: &[File],
    ) -> Result<Version, PageProblem> {
        match record.content() {
            Mode::Public => Ok(public_version(files.to_vec())),
            Mode::Private => {
                let held = self.key_of(caller, session, page, record).await?;
                private_version(
                    self.world.entropy.as_ref(),
                    &page.page,
                    &held.key,
                    &held.secret,
                    files,
                )
                .map_err(|_| PageProblem::StorageUnavailable)
            }
        }
    }

    async fn key_of(
        &self,
        caller: &Caller,
        session: &Session,
        page: &Page,
        record: &PageRecord,
    ) -> Result<KeySecret, PageProblem> {
        let (keys, account) = (&self.world.keys, &session.account.id);
        if record.reach == PageReach::Link {
            let link = self.read(session.pages.page_link(&page.page)).await?;
            let key = link.key.ok_or(PageProblem::AccessChanged)?;
            return self
                .key_in_link(caller, session, &page.page, record.role, &key)
                .await;
        }
        if record.role == PageRole::Owner {
            return Ok(keys.key_for_room(caller, account, &page.room).await?);
        }
        let owner = Self::owner_of(session, &page.page).await?;
        Ok(keys
            .shared_key_for_room(caller, account, &owner, &page.room)
            .await?)
    }

    async fn owner_of(session: &Session, page: &str) -> Result<String, PageProblem> {
        let everyone = session.builders.everyone(page).await;
        everyone
            .into_iter()
            .find(|person| person.role == PageRole::Owner)
            .map(|owner| owner.account)
            .ok_or(PageProblem::Unavailable)
    }

    pub(super) async fn key_in_link(
        &self,
        caller: &Caller,
        session: &Session,
        page: &str,
        role: PageRole,
        key: &KeyRef,
    ) -> Result<KeySecret, PageProblem> {
        let account = &session.account.id;
        let owner = match role {
            PageRole::Owner => account.clone(),
            _ => Self::owner_of(session, page).await?,
        };
        let keys = &self.world.keys;
        Ok(keys.key_in_link(caller, account, &owner, page, key).await?)
    }

    pub(super) async fn send_files(
        &self,
        caller: &Caller,
        session: &Session,
        request: &str,
        mine: &Mine,
        files: &[File],
    ) -> Result<String, PageProblem> {
        let page = &mine.page.page;
        let version = self.locked(caller, session, mine, files).await?;
        let body =
            serde_json::to_vec(&version.content).map_err(|_| PageProblem::StorageUnavailable)?;
        let call = StartReleaseRequest {
            request_id: request_id(request, &format!("start:{}", digest(&body))),
            content: version.content,
        };
        let started = self
            .answered(false, session.pages.start_release(page, &call))
            .await
            .map_err(nothing_visible)?
            .map_err(Refused::unseen)?;
        for missing in &started.missing {
            let bytes = version.bytes.get(missing).ok_or(PageProblem::Unavailable)?;
            self.answered(
                false,
                session
                    .pages
                    .upload_file(page, &started.release, missing, bytes),
            )
            .await
            .map_err(nothing_visible)?
            .map_err(Refused::unseen)?;
        }
        Ok(started.release)
    }
}

fn nothing_visible(problem: PageProblem) -> PageProblem {
    match problem {
        PageProblem::Unconfirmed => PageProblem::Unavailable,
        problem => problem,
    }
}

fn lent(switch: &SwitchCall) -> Switch<&str, &str> {
    Switch {
        page: &switch.page,
        revision: switch.revision,
        release: &switch.release,
        from_draft: switch.from_draft,
    }
}

fn borrowed(state: &Asked) -> Request<&str, &str> {
    match state {
        Request::New => Request::New,
        Request::Refused => Request::Refused,
        Request::Switching(held) => Request::Switching(lent(held)),
        Request::Published(held) => Request::Published(lent(held)),
    }
}

fn owned(switch: Switch<&str, &str>) -> SwitchCall {
    Switch {
        page: switch.page.to_owned(),
        revision: switch.revision,
        release: switch.release.to_owned(),
        from_draft: switch.from_draft,
    }
}

pub(super) fn now(page: &Page) -> PageNow {
    PageNow {
        revision: page.revision,
        was_live: page.standing != PageStanding::Unpublished,
    }
}
