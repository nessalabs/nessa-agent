use nessa_cloud_contract::{
    AnyoneMay, DeletePageRequest, LiveSettingsRequest, PageOptions, PageReach, PageStanding,
    Refusal, ReplaceLinkRequest, TakeDownPageRequest,
};
use nessa_publish_core::Request;
use serde::Serialize;

use super::{
    first::Mine, publishing::Want, service::Acting, After, Caller, PageAct, PageView, Pages,
    Publish, Session,
};
use crate::domain::{
    digest, request_id, Access, Moving, Page, PageProblem, PageRecord, Refused, RequestRecord,
    SwitchCall,
};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChangeAsk {
    pub request: String,
    pub page: String,
    pub change: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Restore {
    pub release: String,
    pub from_draft: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SetAccess {
    pub ask: ChangeAsk,
    pub access: Access,
}

struct Moved {
    revision: u64,
    version: Option<u32>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LiveSettings {
    pub together: bool,
    pub anyone: Option<AnyoneMay>,
}

impl ChangeAsk {
    fn fresh(&self, session: &Session, act: &str, wanted: impl Serialize) -> RequestRecord {
        let input = serde_json::json!([act, self.page, self.change, wanted]).to_string();
        RequestRecord::new(session, digest(input.as_bytes()))
    }

    fn acting<'a>(
        &'a self,
        caller: &'a Caller,
        session: &'a Session,
        act: &'a PageAct,
    ) -> Acting<'a> {
        Acting {
            caller,
            session,
            operation: &self.request,
            page: Some(&self.page),
            decided_on: Some(self.change),
            found: None,
            act,
            again: false,
        }
    }
}

impl Pages {
    pub(super) async fn changed_already(
        &self,
        session: &Session,
        page: &str,
        revision: u64,
        refused: Refused,
        holds: impl Fn(&Page) -> bool,
    ) -> Result<Page, PageProblem> {
        if !matches!(*refused.refusal, Refusal::Changed { .. }) {
            return Err(refused.problem());
        }
        self.as_it_is(session, page, revision, refused.maybe_done, holds)
            .await
    }

    pub(super) async fn as_it_is(
        &self,
        session: &Session,
        page: &str,
        revision: u64,
        maybe_done: bool,
        holds: impl Fn(&Page) -> bool,
    ) -> Result<Page, PageProblem> {
        let unconfirmed = |_| PageProblem::Unconfirmed;
        if maybe_done {
            let now = self.read_page(session, page).await.map_err(unconfirmed)?;
            if now.revision == revision + 1 && holds(&now) {
                return Ok(now);
            }
            if now.revision > revision + 1 {
                return Err(PageProblem::Unconfirmed);
            }
        }
        Err(PageProblem::Stale(
            self.elsewhere(session, page).await.map_err(unconfirmed)?,
        ))
    }

    pub async fn restore(
        &self,
        caller: &Caller,
        ask: &ChangeAsk,
        back: &Restore,
    ) -> Result<PageView, PageProblem> {
        let session = self.session_to_change().await?;
        let (_turn, _) = self.turn_of_page(&session, &ask.page).await?;
        let act = PageAct::Restore {
            release: back.release.clone(),
        };
        let acting = ask.acting(caller, &session, &act);
        let acting = self.asked(acting).await?;
        let ended = self.restore_in_turn(&session, ask, back).await;
        let page = self.page_ended(&acting, ended).await?;
        self.after(caller, &session, &page.page).await
    }

    async fn restore_in_turn(
        &self,
        session: &Session,
        ask: &ChangeAsk,
        back: &Restore,
    ) -> Result<Page, PageProblem> {
        let release = back.release.as_str();
        let fresh = ask.fresh(session, "restore", (release, back.from_draft));
        let held = self.held(&ask.request, &fresh).await?;
        match held.as_ref().map(|held| (&held.state, held)) {
            Some((Request::Switching(switch), held)) => {
                return self
                    .send_switch(session, &ask.request, held, switch, true)
                    .await
            }
            Some((Request::Published(_), _)) => return self.read_page(session, &ask.page).await,
            Some((Request::Refused, _)) => {
                return Err(PageProblem::Stale(
                    self.elsewhere(session, &ask.page).await?,
                ))
            }
            Some((Request::New, _)) | None => {}
        }
        let page = self.read_page(session, &ask.page).await?;
        if page.revision != ask.change {
            return Err(PageProblem::Stale(
                self.elsewhere(session, &ask.page).await?,
            ));
        }
        let is_draft = page
            .draft
            .as_ref()
            .is_some_and(|draft| draft.release == release);
        let switch = |from_draft| SwitchCall {
            page: ask.page.clone(),
            revision: ask.change,
            release: release.to_owned(),
            from_draft,
        };
        if matches!(&page.standing, PageStanding::Live { release: live, .. } if live == release) {
            let kept = RequestRecord {
                state: Request::Published(switch(back.from_draft)),
                ..self.claim(&ask.request, fresh).await?
            };
            self.world.ledger.save_request(&ask.request, &kept).await?;
            return Ok(page);
        }
        if back.from_draft && !is_draft {
            return Err(PageProblem::Stale(
                self.elsewhere(session, &ask.page).await?,
            ));
        }
        let found = self
            .find_release(session, &ask.page, release)
            .await?
            .ok_or(PageProblem::ReleaseNotFound)?;
        let was_live = found.last_live_at_ms.is_some();
        if !was_live && !is_draft {
            return Err(PageProblem::ReleaseNotFound);
        }
        if !session
            .builders
            .release_has_what_is_live(&page, release)
            .await?
        {
            return Err(PageProblem::Stale(
                self.elsewhere(session, &ask.page).await?,
            ));
        }
        let claimed = self.claim(&ask.request, fresh).await?;
        let record = RequestRecord {
            live_before: found.last_live_at_ms,
            ..claimed
        };
        let switch = switch(back.from_draft || !was_live);
        let record = self.save_switch(&ask.request, &record, &switch).await?;
        self.send_switch(session, &ask.request, &record, &switch, false)
            .await
    }

    async fn page_ended(
        &self,
        acting: &Acting<'_>,
        ended: Result<Page, PageProblem>,
    ) -> Result<Page, PageProblem> {
        self.ended(acting, ended, After::of).await
    }

    pub async fn take_down(
        &self,
        caller: &Caller,
        ask: &ChangeAsk,
    ) -> Result<PageView, PageProblem> {
        let session = self.session_to_change().await?;
        let (_turn, record) = self.turn_of_page(&session, &ask.page).await?;
        let act = PageAct::TakeDown;
        let acting = ask.acting(caller, &session, &act);
        let acting = self.asked(acting).await?;
        let ended = self.take_down_in_turn(&session, ask, record).await;
        let page = self.page_ended(&acting, ended).await?;
        self.after(caller, &session, &page.page).await
    }

    async fn take_down_in_turn(
        &self,
        session: &Session,
        ask: &ChangeAsk,
        pending: Option<PageRecord>,
    ) -> Result<Page, PageProblem> {
        if pending.as_ref().is_some_and(|held| held.moving.is_some()) {
            self.settle_pending(session, &ask.page, pending).await?;
        }
        let record = self
            .claim(&ask.request, ask.fresh(session, "takeDown", ()))
            .await?;
        let call = TakeDownPageRequest {
            request_id: request_id(&ask.request, "take-down"),
            revision: ask.change,
        };
        match self
            .answered(record.again, session.pages.take_down_page(&ask.page, &call))
            .await?
        {
            Ok(page) => Ok(page),
            Err(refused) => {
                self.changed_already(session, &ask.page, ask.change, refused, |now| {
                    matches!(now.standing, PageStanding::TakenDown { .. })
                })
                .await
            }
        }
    }

    pub async fn set_options(
        &self,
        caller: &Caller,
        ask: &ChangeAsk,
        options: &PageOptions,
    ) -> Result<PageView, PageProblem> {
        let session = self.session_to_change().await?;
        let (_turn, record) = self.turn_of_page(&session, &ask.page).await?;
        let act = PageAct::SetOptions {
            copies: options.copies,
            searchable: options.searchable,
        };
        let acting = ask.acting(caller, &session, &act);
        let acting = self.asked(acting).await?;
        let ended = self
            .set_options_in_turn(caller, &session, ask, options, record)
            .await;
        let page = self.page_ended(&acting, ended).await?;
        self.after(caller, &session, &page.page).await
    }

    async fn settle_pending(
        &self,
        session: &Session,
        page: &str,
        record: Option<PageRecord>,
    ) -> Result<Page, PageProblem> {
        let page = self.read_page(session, page).await?;
        if let Some(record) = record {
            self.settled(session, &page, record).await?;
        }
        Ok(page)
    }

    async fn set_options_in_turn(
        &self,
        caller: &Caller,
        session: &Session,
        ask: &ChangeAsk,
        options: &PageOptions,
        record: Option<PageRecord>,
    ) -> Result<Page, PageProblem> {
        if options.copies || options.searchable {
            self.may_change(caller, record.as_ref()).await?;
        }
        let fresh = ask.fresh(session, "setOptions", options);
        let held = self.held(&ask.request, &fresh).await?;
        let page = self.settle_pending(session, &ask.page, record).await?;
        let fits = match page.reach {
            PageReach::Public => true,
            PageReach::Link => !options.searchable && !options.copies,
            PageReach::Private => !options.searchable,
        };
        if held.is_none() && !fits {
            return Err(PageProblem::InvalidRequest);
        }
        let asked = self.claim(&ask.request, fresh).await?;
        self.change_options(
            session,
            &ask.request,
            &ask.page,
            ask.change,
            options,
            asked.again,
        )
        .await
    }

    pub async fn set_live(
        &self,
        caller: &Caller,
        ask: &ChangeAsk,
        settings: LiveSettings,
    ) -> Result<PageView, PageProblem> {
        let session = self.session_to_change().await?;
        let (_turn, page) = self.turn_of_page(&session, &ask.page).await?;
        let act = PageAct::SetLive {
            together: settings.together,
            anyone: settings.anyone,
        };
        let acting = ask.acting(caller, &session, &act);
        let acting = self.asked(acting).await?;
        let ended = self
            .set_live_in_turn(caller, &session, ask, settings, page)
            .await;
        self.world.shared.live_changed(&ask.page);
        self.ended(&acting, ended, |live| After {
            change: Some(live.revision),
            ..After::default()
        })
        .await?;
        self.after(caller, &session, &ask.page).await
    }

    async fn set_live_in_turn(
        &self,
        caller: &Caller,
        session: &Session,
        ask: &ChangeAsk,
        settings: LiveSettings,
        page: Option<PageRecord>,
    ) -> Result<nessa_cloud_contract::LivePage, PageProblem> {
        let wanted = (settings.together, settings.anyone);
        let fresh = ask.fresh(session, "setLive", wanted);
        let record = match self.held(&ask.request, &fresh).await? {
            Some(held) => held,
            None => {
                if settings.together {
                    self.can_open(caller, page.as_ref()).await?;
                }
                self.claim(&ask.request, fresh).await?
            }
        };
        let call = LiveSettingsRequest {
            request_id: request_id(&ask.request, "live"),
            revision: ask.change,
            together: settings.together,
            anyone: settings.anyone,
        };
        let refused = match self
            .answered(
                record.again,
                session.pages.change_live_settings(&ask.page, &call),
            )
            .await?
        {
            Ok(live) => return Ok(live),
            Err(refused) => refused,
        };
        if !matches!(*refused.refusal, Refusal::Changed { .. }) {
            return Err(refused.problem());
        }
        let unconfirmed = |_| PageProblem::Unconfirmed;
        if refused.maybe_done {
            let live = self
                .read(session.pages.live_page(&ask.page))
                .await
                .map_err(unconfirmed)?;
            if live.revision == ask.change + 1
                && live.together == settings.together
                && live.anyone == settings.anyone
            {
                return Ok(live);
            }
            if live.revision > ask.change + 1 {
                return Err(PageProblem::Unconfirmed);
            }
        }
        Err(PageProblem::Stale(
            self.elsewhere(session, &ask.page)
                .await
                .map_err(unconfirmed)?,
        ))
    }

    pub async fn delete(&self, caller: &Caller, ask: &ChangeAsk) -> Result<(), PageProblem> {
        let session = self.session_to_change().await?;
        let (_turn, record) = self.turn_of_page(&session, &ask.page).await?;
        let act = PageAct::Delete;
        let acting = ask.acting(caller, &session, &act);
        let acting = self.asked(acting).await?;
        let ended = self.delete_in_turn(caller, &session, ask, record).await;
        self.ended(&acting, ended, |()| After::default()).await
    }

    async fn delete_in_turn(
        &self,
        caller: &Caller,
        session: &Session,
        ask: &ChangeAsk,
        record: Option<PageRecord>,
    ) -> Result<(), PageProblem> {
        self.may_change(caller, record.as_ref()).await?;
        let known = record.is_some();
        let record = self
            .claim(&ask.request, ask.fresh(session, "delete", ()))
            .await?;
        let call = DeletePageRequest {
            request_id: request_id(&ask.request, "delete"),
            revision: ask.change,
        };
        let answered = self
            .answered(record.again, session.pages.delete_page(&ask.page, &call))
            .await?;
        match answered {
            Ok(()) => {}
            Err(refused) if matches!(*refused.refusal, Refusal::NotFound { .. }) && known => {}
            Err(refused) if matches!(*refused.refusal, Refusal::Changed { .. }) => {
                return Err(PageProblem::Stale(
                    self.elsewhere(session, &ask.page)
                        .await
                        .map_err(|_| PageProblem::Unconfirmed)?,
                ))
            }
            Err(refused) => return Err(refused.problem()),
        }
        session
            .builders
            .page_is_gone(&ask.page)
            .await
            .map_err(|_| PageProblem::Unconfirmed)?;
        self.world
            .ledger
            .forget_page(&session.account.id, &ask.page)
            .await
            .map_err(|_| PageProblem::Unconfirmed)
    }

    pub async fn replace_link(
        &self,
        caller: &Caller,
        ask: &ChangeAsk,
    ) -> Result<PageView, PageProblem> {
        let session = self.session_to_change().await?;
        let (_turn, record) = self.turn_of_page(&session, &ask.page).await?;
        let act = PageAct::ReplaceLink;
        let acting = ask.acting(caller, &session, &act);
        let acting = self.asked(acting).await?;
        let ended = self.replace_link_in_turn(&session, ask, record).await;
        self.ended(&acting, ended, |revision| After {
            change: Some(*revision),
            ..After::default()
        })
        .await?;
        self.after(caller, &session, &ask.page).await
    }

    async fn replace_link_in_turn(
        &self,
        session: &Session,
        ask: &ChangeAsk,
        record: Option<PageRecord>,
    ) -> Result<u64, PageProblem> {
        let fresh = ask.fresh(session, "replaceLink", ());
        let held = self.held(&ask.request, &fresh).await?;
        let page = self.settle_pending(session, &ask.page, record).await?;
        if held.is_none() && page.reach != PageReach::Link {
            return Err(PageProblem::InvalidRequest);
        }
        let asked = self.claim(&ask.request, fresh).await?;
        let call = ReplaceLinkRequest {
            request_id: request_id(&ask.request, "link"),
            revision: ask.change,
        };
        let sent = session.pages.replace_link(&ask.page, &call);
        match self.answered(asked.again, sent).await? {
            Ok(link) => Ok(link.revision),
            Err(refused) => self
                .changed_already(session, &ask.page, ask.change, refused, |_| false)
                .await
                .map(|page| page.revision),
        }
    }

    pub async fn set_access(
        &self,
        caller: &Caller,
        set: &SetAccess,
    ) -> Result<PageView, PageProblem> {
        let session = self.session_to_change().await?;
        let ask = &set.ask;
        let (_turn, record) = self.turn_of_page(&session, &ask.page).await?;
        let act = PageAct::SetAccess {
            access: set.access.reach(),
            name: set.access.name(),
        };
        let acting = ask.acting(caller, &session, &act);
        let acting = self.asked(acting).await?;
        let ended = match record {
            Some(record) => self.move_in_turn(caller, &session, set, record).await,
            None => Err(PageProblem::ArtifactNotFound),
        };
        let moved = self
            .ended(&acting, ended, |moved| After {
                change: Some(moved.revision),
                ..After::default()
            })
            .await?;
        self.settle_and_publish(caller, &session, set, &moved)
            .await
            .map_err(|_| PageProblem::Unconfirmed)?;
        self.after(caller, &session, &ask.page).await
    }

    async fn move_in_turn(
        &self,
        caller: &Caller,
        session: &Session,
        set: &SetAccess,
        record: PageRecord,
    ) -> Result<Moved, PageProblem> {
        let ask = &set.ask;
        let fresh = ask.fresh(
            session,
            "setAccess",
            (set.access.reach(), set.access.name()),
        );
        let started = match self.held(&ask.request, &fresh).await? {
            Some(held) => held,
            None => {
                let page = self.read_page(session, &ask.page).await?;
                if page.revision != ask.change {
                    return Err(PageProblem::Stale(
                        self.elsewhere(session, &ask.page).await?,
                    ));
                }
                if page.reach == set.access.reach() {
                    return self.keep_access(session, set, record, page, fresh).await;
                }
                let version = self
                    .can_move(caller, session, &page, &record, &set.access)
                    .await?;
                self.claim(&ask.request, RequestRecord { version, ..fresh })
                    .await?
            }
        };
        let revision = match started.moved {
            Some(revision) => revision,
            None => {
                if started.again {
                    let unconfirmed = |_| PageProblem::Unconfirmed;
                    let page = self
                        .read_page(session, &ask.page)
                        .await
                        .map_err(unconfirmed)?;
                    if page.revision == ask.change {
                        self.can_move(caller, session, &page, &record, &set.access)
                            .await
                            .map_err(unconfirmed)?;
                    }
                }
                let moving = Moving {
                    access: set.access.clone(),
                    revision: ask.change,
                };
                let pending = record.moving.as_ref() == Some(&moving);
                let moved = if started.again && set.access.opens() && !pending {
                    self.opened_before(session, record, &moving).await?
                } else {
                    let record = record.chosen_by(&ask.request);
                    self.move_page(session, &ask.request, record, moving, started.again)
                        .await?
                };
                let revision = moved.page.revision;
                let started = RequestRecord {
                    moved: Some(revision),
                    ..started.clone()
                };
                self.world
                    .ledger
                    .save_request(&ask.request, &started)
                    .await
                    .map_err(|_| PageProblem::Unconfirmed)?;
                revision
            }
        };
        Ok(Moved {
            revision,
            version: started.version,
        })
    }

    async fn opened_before(
        &self,
        session: &Session,
        record: PageRecord,
        moving: &Moving,
    ) -> Result<Mine, PageProblem> {
        let unconfirmed = |_| PageProblem::Unconfirmed;
        let page = self
            .read_page(session, &record.page)
            .await
            .map_err(unconfirmed)?;
        let username = session.account.username.as_deref();
        let recorded = record.reach == moving.access.reach() && record.name == moving.access.name();
        if recorded && moving.made(&page, username) {
            return Ok(Mine { page, record });
        }
        Err(PageProblem::Unconfirmed)
    }

    async fn keep_access(
        &self,
        session: &Session,
        set: &SetAccess,
        record: PageRecord,
        page: Page,
        fresh: RequestRecord,
    ) -> Result<Moved, PageProblem> {
        let username = session.account.username.as_deref();
        let agrees = record.clone().as_found(&page, username).is_some();
        let same = agrees && record.name == set.access.name();
        if !same && !set.access.is_of(&page, username) {
            return Err(PageProblem::InvalidRequest);
        }
        self.world
            .ledger
            .save_page(
                &session.account.id,
                &record.chosen_by(&set.ask.request).moved_to(&set.access),
            )
            .await?;
        let kept = RequestRecord {
            moved: Some(page.revision),
            ..fresh
        };
        self.claim(&set.ask.request, kept).await?;
        Ok(Moved {
            revision: page.revision,
            version: None,
        })
    }

    async fn settle_and_publish(
        &self,
        caller: &Caller,
        session: &Session,
        set: &SetAccess,
        moved: &Moved,
    ) -> Result<(), PageProblem> {
        let ask = &set.ask;
        let record = self
            .world
            .ledger
            .page(&session.account.id, &ask.page)
            .await?
            .ok_or(PageProblem::PageNotFound)?;
        self.world.shared.settle(session, &record).await?;
        let Some(version) = moved.version else {
            return Ok(());
        };
        let act = PageAct::Publish {
            artifact: record.artifact.clone(),
            version,
            access: Some(record.reach),
            opened: None,
        };
        let acting = Acting {
            decided_on: Some(moved.revision),
            ..ask.acting(caller, session, &act)
        };
        let acting = self.asked(acting).await?;
        let publish = Publish {
            request: request_id(&ask.request, "again"),
            artifact: record.artifact,
            version,
            note: None,
            want: Want::Again {
                page: ask.page.clone(),
                change: moved.revision,
            },
            shown: None,
        };
        let ended = self.publish_in_turn(caller, session, &publish).await;
        self.page_ended(&acting, ended).await?;
        Ok(())
    }

    async fn can_move(
        &self,
        caller: &Caller,
        session: &Session,
        page: &Page,
        record: &PageRecord,
        wanted: &Access,
    ) -> Result<Option<u32>, PageProblem> {
        let live = self.read(session.pages.live_page(&page.page)).await?;
        if self.world.shared.stays(page, &live) {
            return Err(PageProblem::SharedContentStays);
        }
        if wanted.opens() {
            self.can_open(caller, Some(record)).await?;
        }
        let version = self.live_version(caller, session, page, record).await?;
        self.world.shared.ready(record).await?;
        Ok(version)
    }

    async fn may_change(
        &self,
        caller: &Caller,
        record: Option<&PageRecord>,
    ) -> Result<(), PageProblem> {
        self.can_open(caller, record)
            .await
            .map_err(|problem| match problem {
                PageProblem::ArtifactNotFound => PageProblem::NotAllowed,
                other => other,
            })
    }

    async fn can_open(
        &self,
        caller: &Caller,
        record: Option<&PageRecord>,
    ) -> Result<(), PageProblem> {
        let Some(record) = record else {
            return Ok(());
        };
        let title = self.world.artifacts.title(caller, &record.artifact);
        title.await?.map(drop).ok_or(PageProblem::ArtifactNotFound)
    }

    async fn live_version(
        &self,
        caller: &Caller,
        session: &Session,
        page: &Page,
        record: &PageRecord,
    ) -> Result<Option<u32>, PageProblem> {
        let PageStanding::Live { release, .. } = &page.standing else {
            return Ok(None);
        };
        let made_here = self
            .world
            .ledger
            .releases(&session.account.id, &page.page)
            .await?
            .into_iter()
            .find(|note| note.release == *release && note.artifact == record.artifact)
            .map(|note| note.version);
        let version = match made_here {
            Some(version) => version,
            None => session
                .builders
                .version_with(caller, &page.page, &record.artifact, release)
                .await?
                .ok_or(PageProblem::ArtifactNotFound)?,
        };
        self.world
            .artifacts
            .version(caller, &record.artifact, version)
            .await?;
        Ok(Some(version))
    }
}
