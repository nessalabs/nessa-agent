use nessa_contract_cloud::shapes::{
    PageChangeResult, PageErrorCode, PagesDeleteParams, PagesDeleteResult, PagesPublishParams,
    PagesReplaceLinkParams, PagesRestoreReleaseParams, PagesSetAccessParams, PagesSetLiveParams,
    PagesSetOptionsParams, PagesUnpublishParams,
};
use nessa_gateway_frame::Caller;
use nessa_publish::{
    application::{LiveSettings, PageView, Restore, SetAccess},
    domain::PageProblem,
};

use super::asked::{access, anyone, ask, options, publish as publish_of, release_id};
use super::refusals::{own, refused, refused_before};
use super::shown::page;
use super::{person, PagesArea};
use crate::methods::refusal::Refusal;

type Changed = Result<PageChangeResult, Refusal>;

fn changed(request_id: String, view: &PageView) -> Changed {
    let page = page(view).map_err(|problem| refused(problem).perhaps_done())?;
    Ok(PageChangeResult { request_id, page })
}

async fn may_open_up(area: &PagesArea, caller: &Caller, page: &str) -> Result<(), Refusal> {
    let pages = area.pages()?;
    match pages.may_open(&person(caller.session()), page).await {
        Ok(()) => Ok(()),
        Err(PageProblem::ArtifactNotFound) => Err(own(PageErrorCode::PageRoleTooLow)),
        Err(problem) => Err(refused_before(problem)),
    }
}

pub(super) async fn publish(
    area: &PagesArea,
    caller: &Caller,
    asked: PagesPublishParams,
) -> Changed {
    let pages = area.pages()?;
    let publish = publish_of(asked)?;
    let done = pages.publish(&person(caller.session()), &publish).await;
    changed(publish.request, &done.map_err(refused)?)
}

pub(super) async fn restore(
    area: &PagesArea,
    caller: &Caller,
    asked: PagesRestoreReleaseParams,
) -> Changed {
    let pages = area.pages()?;
    let ask = ask(asked.request_id, asked.page_id, asked.if_revision)?;
    let back = Restore {
        release: release_id(&asked.release)?.to_owned(),
        from_draft: asked.from_draft.unwrap_or(false),
    };
    let done = pages.restore(&person(caller.session()), &ask, &back).await;
    changed(ask.request, &done.map_err(refused)?)
}

pub(super) async fn set_access(
    area: &PagesArea,
    caller: &Caller,
    asked: PagesSetAccessParams,
) -> Changed {
    let pages = area.pages()?;
    let set = SetAccess {
        ask: ask(asked.request_id, asked.page_id, asked.if_revision)?,
        access: access(asked.access, asked.name)?,
    };
    let done = pages.set_access(&person(caller.session()), &set).await;
    changed(set.ask.request, &done.map_err(refused)?)
}

pub(super) async fn replace_link(
    area: &PagesArea,
    caller: &Caller,
    asked: PagesReplaceLinkParams,
) -> Changed {
    let pages = area.pages()?;
    let ask = ask(asked.request_id, asked.page_id, asked.if_revision)?;
    may_open_up(area, caller, &ask.page).await?;
    let done = pages.replace_link(&person(caller.session()), &ask).await;
    changed(ask.request, &done.map_err(refused)?)
}

pub(super) async fn set_options(
    area: &PagesArea,
    caller: &Caller,
    asked: PagesSetOptionsParams,
) -> Changed {
    let pages = area.pages()?;
    let ask = ask(asked.request_id, asked.page_id, asked.if_revision)?;
    let wanted = options(&asked.options);
    if wanted.copies || wanted.searchable {
        may_open_up(area, caller, &ask.page).await?;
    }
    let by = person(caller.session());
    let done = pages.set_options(&by, &ask, &wanted).await;
    changed(ask.request, &done.map_err(refused)?)
}

pub(super) async fn set_live(
    area: &PagesArea,
    caller: &Caller,
    asked: PagesSetLiveParams,
) -> Changed {
    let pages = area.pages()?;
    let ask = ask(asked.request_id, asked.page_id, asked.if_live_revision)?;
    let settings = LiveSettings {
        together: asked.together,
        anyone: asked.anyone.map(anyone),
    };
    let done = pages
        .set_live(&person(caller.session()), &ask, settings)
        .await;
    changed(ask.request, &done.map_err(refused)?)
}

pub(super) async fn take_down(
    area: &PagesArea,
    caller: &Caller,
    asked: PagesUnpublishParams,
) -> Changed {
    let pages = area.pages()?;
    let ask = ask(asked.request_id, asked.page_id, asked.if_revision)?;
    let done = pages.take_down(&person(caller.session()), &ask).await;
    changed(ask.request, &done.map_err(refused)?)
}

pub(super) async fn delete(
    area: &PagesArea,
    caller: &Caller,
    asked: PagesDeleteParams,
) -> Result<PagesDeleteResult, Refusal> {
    let pages = area.pages()?;
    let ask = ask(asked.request_id, asked.page_id, asked.if_revision)?;
    may_open_up(area, caller, &ask.page).await?;
    let deleted = pages.delete(&person(caller.session()), &ask).await;
    deleted.map_err(refused)?;
    Ok(PagesDeleteResult {
        request_id: ask.request,
        page_id: ask.page,
    })
}
