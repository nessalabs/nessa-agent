use nessa_builders::application::{DraftAsk, Taken};
use nessa_builders::domain::Published;
use nessa_cloud_contract::Save;
use nessa_contract_cloud::shapes::{
    Page, PageArtifactResult, PageChangeResult, PageCheckOutParams, PageCloseDraftParams,
    PageCopyParams, PageErrorCode, PageLiveRelease, PagePublishDraftParams, PageRestoreSaveParams,
    PageRestoreSaveResult, PageSave, PageSavesParams, PageSavesResult, PageStandingParams,
    PageStandingResult,
};
use nessa_gateway_frame::Caller;

use super::asked::{cursor, ids_fit, place, reach, request, version};
use super::building::PageBuilderRoutes;
use super::people::builder;
use super::refusals::{not_built, own};
use super::shown::shown_name;
use super::PagesArea;
use crate::methods::refusal::Refusal;

async fn after_change(
    routes: &PageBuilderRoutes,
    caller: &Caller,
    page: &str,
) -> Result<Page, Refusal> {
    let seen = routes.views.view(&builder(caller.session()), page).await;
    seen.map_err(|_| own(PageErrorCode::PublishUnconfirmed).perhaps_done())
}

fn shown(save: Save) -> PageSave {
    PageSave {
        by: shown_name(Some(&save.by_name)).filter(|name| save.replaced && !name.is_empty()),
        save_id: save.save,
        at: save.at_ms,
    }
}

fn live(published: Published) -> PageLiveRelease {
    PageLiveRelease {
        release: published.release,
        person_id: published.person,
        by: shown_name(published.by.as_deref()),
        at: published.at_ms,
    }
}

fn artifact_answer(request_id: String, taken: Taken) -> PageArtifactResult {
    PageArtifactResult {
        request_id,
        artifact_id: taken.filed.artifact,
        version: u64::from(taken.filed.version),
        release: taken.release,
    }
}

pub(super) async fn standing(
    area: &PagesArea,
    caller: &Caller,
    asked: PageStandingParams,
) -> Result<PageStandingResult, Refusal> {
    let building = area.building()?;
    ids_fit(&[&asked.page_id])?;
    let routes = building.for_one_sign_in().await;
    let by = builder(caller.session());
    let page = routes.views.view(&by, &asked.page_id).await;
    let page = page.map_err(not_built)?;
    let here = routes.builders.standing(&by, &asked.page_id).await;
    let here = here.map_err(not_built)?;
    Ok(PageStandingResult {
        page_id: asked.page_id,
        seen: page.summary.seen,
        artifact_id: here.artifact,
        newest: here.newest.map(u64::from),
        has_live: here.has_live,
        published: here.published,
        merging: here.merging.map(u64::from),
        live: here.live.map(live),
        you: here.you,
    })
}

pub(super) async fn check_out(
    area: &PagesArea,
    caller: &Caller,
    asked: PageCheckOutParams,
) -> Result<PageArtifactResult, Refusal> {
    let building = area.building()?;
    let request = request(asked.request_id)?;
    ids_fit(&[&asked.page_id])?;
    let over = asked.over.map(version).transpose()?;
    let builders = building.for_one_sign_in().await.builders;
    let by = builder(caller.session());
    let taken = builders.take_in(&by, &request, &asked.page_id, reach(asked.access), over);
    let taken = taken.await.map_err(not_built)?;
    Ok(artifact_answer(request, taken))
}

pub(super) async fn copy(
    area: &PagesArea,
    caller: &Caller,
    asked: PageCopyParams,
) -> Result<PageArtifactResult, Refusal> {
    let building = area.building()?;
    let request = request(asked.request_id)?;
    let place = place(asked.place)?;
    let builders = building.for_one_sign_in().await.builders;
    let by = builder(caller.session());
    let taken = builders.copy(&by, &request, &asked.url, &place).await;
    Ok(artifact_answer(request, taken.map_err(not_built)?))
}

pub(super) async fn publish_draft(
    area: &PagesArea,
    caller: &Caller,
    asked: PagePublishDraftParams,
) -> Result<PageChangeResult, Refusal> {
    let building = area.building()?;
    let request = request(asked.request_id)?;
    ids_fit(&[&asked.page_id, &asked.artifact_id])?;
    if let Some(replaces) = &asked.replaces {
        ids_fit(&[replaces])?;
    }
    let ask = DraftAsk {
        page: asked.page_id,
        artifact: asked.artifact_id,
        version: version(asked.version)?,
        replaces: asked.replaces,
    };
    let routes = building.for_one_sign_in().await;
    let by = builder(caller.session());
    let published = routes.builders.publish_draft(&by, &request, &ask).await;
    published.map_err(not_built)?;
    let page = after_change(&routes, caller, &ask.page).await?;
    Ok(PageChangeResult {
        request_id: request,
        page,
    })
}

pub(super) async fn close_draft(
    area: &PagesArea,
    caller: &Caller,
    asked: PageCloseDraftParams,
) -> Result<PageChangeResult, Refusal> {
    let building = area.building()?;
    let request = request(asked.request_id)?;
    ids_fit(&[&asked.page_id, &asked.release])?;
    let routes = building.for_one_sign_in().await;
    let by = builder(caller.session());
    let closed = routes
        .builders
        .close_draft(&by, &request, &asked.page_id, &asked.release);
    closed.await.map_err(not_built)?;
    let page = after_change(&routes, caller, &asked.page_id).await?;
    Ok(PageChangeResult {
        request_id: request,
        page,
    })
}

pub(super) async fn saves(
    area: &PagesArea,
    _: &Caller,
    asked: PageSavesParams,
) -> Result<PageSavesResult, Refusal> {
    let building = area.building()?;
    ids_fit(&[&asked.page_id])?;
    let after = cursor(&asked.cursor)?;
    let builders = building.for_one_sign_in().await.builders;
    let listed = builders.saves(&asked.page_id, after).await;
    let listed = listed.map_err(not_built)?;
    Ok(PageSavesResult {
        saves: listed.items.into_iter().map(shown).collect(),
        next: listed.next,
    })
}

pub(super) async fn restore_save(
    area: &PagesArea,
    caller: &Caller,
    asked: PageRestoreSaveParams,
) -> Result<PageRestoreSaveResult, Refusal> {
    let building = area.building()?;
    let request = request(asked.request_id)?;
    ids_fit(&[&asked.page_id, &asked.save_id])?;
    let routes = building.for_one_sign_in().await;
    let by = builder(caller.session());
    let put = routes.builders.restore_save(
        &by,
        &request,
        &asked.page_id,
        &asked.save_id,
        asked.expected_live_change,
    );
    let put = put.await.map_err(not_built)?;
    let page = after_change(&routes, caller, &asked.page_id).await?;
    Ok(PageRestoreSaveResult {
        request_id: request,
        replaced: put.replaced.map(shown),
        page,
    })
}
