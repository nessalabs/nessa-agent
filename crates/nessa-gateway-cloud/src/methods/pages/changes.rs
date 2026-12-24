use nessa_contract_cloud::shapes::{
    PageChangeResult, PageDeleteParams, PageDeleteResult, PagePublishParams, PageReplaceLinkParams,
    PageRestoreParams, PageSetAccessParams, PageSetLiveParams, PageSetOptionsParams,
    PageTakeDownParams,
};
use nessa_gateway_frame::Caller;
use nessa_publish::application::{LiveSettings, PageView, Restore, SetAccess};

use super::asked::{access, anyone, ask, options, publish as publish_of, release_id};
use super::refusals::refused;
use super::shown::page;
use super::{person, PagesArea};
use crate::methods::refusal::Refusal;

type Changed = Result<PageChangeResult, Refusal>;

fn changed(request_id: String, view: &PageView) -> Changed {
    let page = page(view).map_err(|problem| refused(problem).perhaps_done())?;
    Ok(PageChangeResult { request_id, page })
}

pub(super) async fn publish(
    area: &PagesArea,
    caller: &Caller,
    asked: PagePublishParams,
) -> Changed {
    let pages = area.pages()?;
    let publish = publish_of(asked)?;
    let done = pages.publish(&person(caller.session()), &publish).await;
    changed(publish.request, &done.map_err(refused)?)
}

pub(super) async fn restore(
    area: &PagesArea,
    caller: &Caller,
    asked: PageRestoreParams,
) -> Changed {
    let pages = area.pages()?;
    let ask = ask(asked.request_id, asked.page_id, asked.expected_change)?;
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
    asked: PageSetAccessParams,
) -> Changed {
    let pages = area.pages()?;
    let set = SetAccess {
        ask: ask(asked.request_id, asked.page_id, asked.expected_change)?,
        access: access(asked.access, asked.name)?,
    };
    let done = pages.set_access(&person(caller.session()), &set).await;
    changed(set.ask.request, &done.map_err(refused)?)
}

pub(super) async fn replace_link(
    area: &PagesArea,
    caller: &Caller,
    asked: PageReplaceLinkParams,
) -> Changed {
    let pages = area.pages()?;
    let ask = ask(asked.request_id, asked.page_id, asked.expected_change)?;
    let done = pages.replace_link(&person(caller.session()), &ask).await;
    changed(ask.request, &done.map_err(refused)?)
}

pub(super) async fn set_options(
    area: &PagesArea,
    caller: &Caller,
    asked: PageSetOptionsParams,
) -> Changed {
    let pages = area.pages()?;
    let ask = ask(asked.request_id, asked.page_id, asked.expected_change)?;
    let wanted = options(&asked.options);
    let by = person(caller.session());
    let done = pages.set_options(&by, &ask, &wanted).await;
    changed(ask.request, &done.map_err(refused)?)
}

pub(super) async fn set_live(
    area: &PagesArea,
    caller: &Caller,
    asked: PageSetLiveParams,
) -> Changed {
    let pages = area.pages()?;
    let ask = ask(asked.request_id, asked.page_id, asked.expected_live_change)?;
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
    asked: PageTakeDownParams,
) -> Changed {
    let pages = area.pages()?;
    let ask = ask(asked.request_id, asked.page_id, asked.expected_change)?;
    let done = pages.take_down(&person(caller.session()), &ask).await;
    changed(ask.request, &done.map_err(refused)?)
}

pub(super) async fn delete(
    area: &PagesArea,
    caller: &Caller,
    asked: PageDeleteParams,
) -> Result<PageDeleteResult, Refusal> {
    let pages = area.pages()?;
    let ask = ask(asked.request_id, asked.page_id, asked.expected_change)?;
    let deleted = pages.delete(&person(caller.session()), &ask).await;
    deleted.map_err(refused)?;
    Ok(PageDeleteResult {
        request_id: ask.request,
        page_id: ask.page,
    })
}
