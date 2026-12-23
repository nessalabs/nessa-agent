use nessa_cloud_contract::{
    AnyoneMay, ChangePageModeRequest, ChangePageOptionsRequest, CreatePageRequest,
    LiveSettingsRequest, Mode, Page, PageAccess, PageKind, PageOptions, PageRole, PageStanding,
};

use super::{Caller, Opened, Pages, Publish, Session, Want};
use crate::domain::{
    has_access, mode_of, name_of, request_id, Making, Moving, PageProblem, PageRecord, PageSlot,
    Refused,
};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PublishFirst {
    pub access: PageAccess,
    pub options: PageOptions,
    pub together: bool,
    pub anyone: Option<AnyoneMay>,
}

impl PublishFirst {
    pub fn opened(&self) -> Opened {
        Opened {
            name: name_of(&self.access),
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
        let call = CreatePageRequest {
            request_id: request_id(&making.request, "create"),
            kind: making.kind,
            access: making.access.clone(),
        };
        let page = match self
            .answered(tried_before, || session.pages.create_page(&call))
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
        let mode = mode_of(&making.access);
        let record = PageRecord {
            page: page.page.clone(),
            artifact: artifact.to_owned(),
            owner: caller.principal.clone(),
            kind: making.kind,
            mode,
            name: name_of(&making.access),
            was_public: mode == Mode::Public,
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
        if record.mode != page.mode {
            return Err(PageProblem::AccessChanged);
        }
        Ok(Mine { page, record })
    }

    pub(super) async fn move_page(
        &self,
        session: &Session,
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
        let sent = match access {
            PageAccess::Private => record.clone().moved_to(access),
            PageAccess::Public { .. } => PageRecord {
                moving: Some(moving.clone()),
                ..record.clone()
            },
        };
        self.world.ledger.save_page(account, &sent).await?;
        let call = ChangePageModeRequest {
            request_id: request_id(request, "mode"),
            revision,
            access: access.clone(),
        };
        let holds = |now: &Page| has_access(now, access, username);
        let changed = match self
            .answered(again, || session.pages.change_page_mode(page, &call))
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

    pub(super) async fn fit(
        &self,
        session: &Session,
        request: &str,
        mut mine: Mine,
        first: &PublishFirst,
        again: bool,
    ) -> Result<Mine, PageProblem> {
        let username = session.account.username.as_deref();
        let fits = has_access(&mine.page, &first.access, username);
        let chosen = mine.record.clone().moved_to(&first.access);
        if mine.record.chosen_by != request && !(fits && chosen == mine.record) {
            return Err(PageProblem::Unconfirmed);
        }
        if !fits {
            let public = mine.page.mode == Mode::Public;
            for access in [
                public.then_some(PageAccess::Private),
                (first.access != PageAccess::Private).then(|| first.access.clone()),
            ]
            .into_iter()
            .flatten()
            {
                let revision = mine.page.revision;
                let step = format!("{request}:{revision}");
                let moving = Moving { access, revision };
                mine = self
                    .move_page(session, &step, mine.record, moving, again)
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
        let live = self.read(|| session.pages.live_page(page)).await?;
        if live.together != first.together || live.anyone != first.anyone {
            let call = LiveSettingsRequest {
                request_id: request_id(request, &format!("live:{}", live.revision)),
                revision: live.revision,
                together: first.together,
                anyone: first.anyone,
            };
            let answered = self
                .answered(again, || session.pages.change_live_settings(page, &call))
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
            .answered(again, || session.pages.change_page_options(page, &call))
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
    match mode_of(&first.access) {
        Mode::Private => !first.options.searchable && first.anyone.is_none(),
        Mode::Public => {
            kind == PageKind::App
                || !matches!(first.anyone, Some(AnyoneMay::Edit | AnyoneMay::Comment))
        }
    }
}
