use nessa_cloud_contract::{
    AnyoneMay, ChangePageOptionsRequest, ChangePageReachRequest, CreatePageRequest,
    LiveSettingsRequest, NewPageReach, PageAccess, PageKind, PageOptions, PageReach, PageRole,
    PageStanding,
};

use super::{Caller, Opened, Pages, Publish, Session, Want};
use crate::domain::{
    request_id, Access, Making, Moving, Page, PageProblem, PageRecord, PageSlot, Refused,
};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PublishFirst {
    pub access: Access,
    pub options: PageOptions,
    pub together: bool,
    pub anyone: Option<AnyoneMay>,
}

impl PublishFirst {
    pub fn opened(&self) -> Opened {
        Opened {
            name: self.access.name(),
            copies: self.options.copies,
            searchable: self.options.searchable,
            together: self.together,
            anyone: self.anyone,
        }
    }
}

pub(super) struct Mine {
    pub(super) page: Page,
    pub(super) record: PageRecord,
}

impl Pages {
    pub(super) async fn make_page(
        &self,
        caller: &Caller,
        session: &Session,
        artifact: &str,
        asked: &str,
        making: Making,
        tried_before: bool,
    ) -> Result<Mine, PageProblem> {
        let account = &session.account.id;
        let ledger = &self.world.ledger;
        ledger.save_making(account, artifact, &making).await?;
        let access = making.access.before_it_opens();
        let call = CreatePageRequest {
            request_id: request_id(&making.request, "create"),
            kind: making.kind,
            access: match access.name() {
                Some(name) => PageAccess::Public { name },
                None => PageAccess::Private,
            },
        };
        let page = match self
            .answered(tried_before, session.pages.create_page(&call))
            .await
        {
            Err(problem) => {
                if problem == PageProblem::Unavailable {
                    ledger
                        .forget_making(account, artifact, &making.request)
                        .await?;
                }
                return Err(problem);
            }
            Ok(Ok(page)) => page,
            Ok(Err(refused)) => {
                if refused.names_no_page() {
                    ledger
                        .forget_making(account, artifact, &making.request)
                        .await?;
                }
                return Err(refused.unseen());
            }
        };
        let record = PageRecord {
            page: page.page.clone(),
            artifact: artifact.to_owned(),
            owner: caller.principal.clone(),
            kind: making.kind,
            reach: access.reach(),
            name: access.name(),
            was_public: access.reach() == PageReach::Public,
            moving: None,
            chosen_by: asked.to_owned(),
            role: PageRole::Owner,
        };
        ledger.save_page(account, &record).await?;
        if tried_before {
            let now = self.read_page(session, &page.page).await?;
            return self.agreed_before_first(session, now, record).await;
        }
        Ok(Mine { page, record })
    }

    pub(super) async fn mine(
        &self,
        session: &Session,
        artifact: &str,
        page: &str,
        publish: &Publish,
        again: bool,
    ) -> Result<Mine, PageProblem> {
        let PageSlot::Page(record) = self
            .world
            .ledger
            .slot(&session.account.id, artifact)
            .await?
        else {
            return Err(PageProblem::PageNotFound);
        };
        let first = matches!(publish.want, Want::First(_));
        let record = match first && !again {
            true => record.chosen_by(&publish.request),
            false => record,
        };
        if first && !again {
            self.world
                .ledger
                .save_page(&session.account.id, &record)
                .await?;
        }
        let page = self.read_page(session, page).await?;
        match &publish.want {
            Want::First(_) => self.agreed_before_first(session, page, record).await,
            Want::Again { .. } => self.agreed(session, page, record).await,
        }
    }

    async fn agreed_before_first(
        &self,
        session: &Session,
        page: Page,
        record: PageRecord,
    ) -> Result<Mine, PageProblem> {
        match page.standing {
            PageStanding::Unpublished => Ok(Mine { page, record }),
            _ => self.agreed(session, page, record).await,
        }
    }

    pub(super) async fn settled(
        &self,
        session: &Session,
        page: &Page,
        record: PageRecord,
    ) -> Result<PageRecord, PageProblem> {
        let username = session.account.username.as_deref();
        let found = match record.clone().as_found(page, username) {
            Some(found) if found != record => found,
            _ => return Ok(record),
        };
        self.world
            .ledger
            .save_page(&session.account.id, &found)
            .await?;
        Ok(found)
    }

    pub(super) async fn agreed(
        &self,
        session: &Session,
        page: Page,
        record: PageRecord,
    ) -> Result<Mine, PageProblem> {
        let record = self.settled(session, &page, record).await?;
        if record.reach != page.reach {
            return Err(PageProblem::AccessChanged);
        }
        Ok(Mine { page, record })
    }

    pub(super) async fn move_page(
        &self,
        (caller, session): (&Caller, &Session),
        request: &str,
        record: PageRecord,
        moving: Moving,
        again: bool,
    ) -> Result<Mine, PageProblem> {
        let Moving { access, revision } = &moving;
        let page = record.page.as_str();
        let revision = *revision;
        let account = &session.account.id;
        let username = session.account.username.as_deref();
        let to = self
            .new_reach((caller, session), page, access, revision)
            .await;
        let to = to.map_err(|problem| match again {
            true => PageProblem::Unconfirmed,
            false => problem,
        })?;
        let closed = match access {
            Access::Public { .. } => record.clone(),
            Access::Link | Access::Private => record.clone().moved_to(&Access::Private),
        };
        let sent = PageRecord {
            moving: access.opens().then(|| moving.clone()),
            ..closed
        };
        self.world.ledger.save_page(account, &sent).await?;
        let call = ChangePageReachRequest {
            request_id: request_id(request, "reach"),
            revision,
            to,
        };
        let holds = |now: &Page| access.is_of(now, username);
        let changed = match self
            .answered(again, session.pages.change_page_reach(page, &call))
            .await
        {
            Ok(Ok(page)) if !again => Ok(page),
            Ok(Ok(_)) => self.as_it_is(session, page, revision, true, holds).await,
            Ok(Err(refused)) => {
                self.changed_already(session, page, revision, refused, holds)
                    .await
            }
            Err(problem) => Err(problem),
        };
        let page = changed?;
        let record = sent.moved_to(access);
        self.world
            .ledger
            .save_page(account, &record)
            .await
            .map_err(|_| PageProblem::Unconfirmed)?;
        Ok(Mine { page, record })
    }

    pub(super) async fn new_reach(
        &self,
        (caller, session): (&Caller, &Session),
        page: &str,
        access: &Access,
        revision: u64,
    ) -> Result<NewPageReach, PageProblem> {
        Ok(match access {
            Access::Public { name } => NewPageReach::Public { name: name.clone() },
            Access::Private => NewPageReach::Private,
            Access::Link => {
                let (keys, account) = (&self.world.keys, &session.account.id);
                let made = keys.key_for_link(caller, account, page, revision).await?;
                NewPageReach::Link {
                    key: Some(made.key),
                }
            }
        })
    }

    pub(super) async fn fit(
        &self,
        (caller, session): (&Caller, &Session),
        request: &str,
        mut mine: Mine,
        first: &PublishFirst,
        again: bool,
    ) -> Result<Mine, PageProblem> {
        let username = session.account.username.as_deref();
        let fits = first.access.is_of(&mine.page, username);
        let chosen = mine.record.clone().moved_to(&first.access);
        if mine.record.chosen_by != request && !(fits && chosen == mine.record) {
            return Err(PageProblem::Unconfirmed);
        }
        if !fits {
            let is_open = mine.page.reach != PageReach::Private;
            for access in [
                is_open.then_some(Access::Private),
                first.access.opens().then(|| first.access.clone()),
            ]
            .into_iter()
            .flatten()
            {
                let revision = mine.page.revision;
                let step = format!("{request}:{revision}");
                let moving = Moving { access, revision };
                mine = self
                    .move_page((caller, session), &step, mine.record, moving, again)
                    .await?;
            }
        }
        let chosen = mine.record.clone().moved_to(&first.access);
        if chosen != mine.record {
            self.world
                .ledger
                .save_page(&session.account.id, &chosen)
                .await?;
            mine.record = chosen;
        }
        if mine.page.options != first.options {
            let revision = mine.page.revision;
            let request = format!("{request}:{revision}");
            let page = self
                .change_options(
                    session,
                    &request,
                    &mine.page.page,
                    revision,
                    &first.options,
                    again,
                )
                .await?;
            mine.page = match again {
                true => self.read_page(session, &page.page).await?,
                false => page,
            };
        }
        let page = &mine.page.page;
        let live = self.read(session.pages.live_page(page)).await?;
        if live.together != first.together || live.anyone != first.anyone {
            let call = LiveSettingsRequest {
                request_id: request_id(request, &format!("live:{}", live.revision)),
                revision: live.revision,
                together: first.together,
                anyone: first.anyone,
            };
            let answered = self
                .answered(again, session.pages.change_live_settings(page, &call))
                .await;
            self.world.shared.live_changed(page);
            answered?.map_err(Refused::unseen)?;
        } else if again {
            self.world.shared.live_changed(page);
        }
        Ok(mine)
    }

    pub(super) async fn change_options(
        &self,
        session: &Session,
        request: &str,
        page: &str,
        revision: u64,
        options: &PageOptions,
        again: bool,
    ) -> Result<Page, PageProblem> {
        let call = ChangePageOptionsRequest {
            request_id: request_id(request, "options"),
            revision,
            options: options.clone(),
        };
        match self
            .answered(again, session.pages.change_page_options(page, &call))
            .await?
        {
            Ok(page) => Ok(page),
            Err(refused) => {
                self.changed_already(session, page, revision, refused, |now| {
                    now.options == *options
                })
                .await
            }
        }
    }
}

pub(super) fn first_is_allowed(kind: PageKind, first: &PublishFirst) -> bool {
    let anyone_may = match first.anyone {
        None => true,
        Some(AnyoneMay::View) => first.access.opens(),
        Some(AnyoneMay::Edit | AnyoneMay::Comment) => first.access.opens() && kind == PageKind::App,
    };
    let options = &first.options;
    let options_fit = match first.access.reach() {
        PageReach::Public => true,
        PageReach::Link => !options.searchable && !options.copies,
        PageReach::Private => !options.searchable,
    };
    anyone_may && options_fit
}
