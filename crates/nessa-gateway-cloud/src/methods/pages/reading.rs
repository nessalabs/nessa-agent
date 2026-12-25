use nessa_contract_cloud::shapes::{
    PagesFindByArtifactParams, PagesFindByArtifactResult, PagesGetParams, PagesGetResult,
    PagesListParams, PagesListReleasesParams, PagesListReleasesResult, PagesListResult,
    PagesListVisitsParams, PagesListVisitsResult,
};
use nessa_gateway_frame::Caller;

use super::asked::{artifact, cursor, page_id};
use super::refusals::refused;
use super::shown::{page, release, summary, visits as visits_of};
use super::{person, PagesArea};
use crate::methods::refusal::Refusal;

pub(super) async fn list(
    area: &PagesArea,
    caller: &Caller,
    asked: PagesListParams,
) -> Result<PagesListResult, Refusal> {
    let pages = area.pages()?;
    let after = cursor(&asked.after)?;
    let listed = pages.list(&person(caller.session()), after).await;
    let listed = listed.map_err(refused)?;
    Ok(PagesListResult {
        items: listed.pages.iter().map(summary).collect(),
        next: listed.next,
    })
}

pub(super) async fn find(
    area: &PagesArea,
    caller: &Caller,
    asked: PagesFindByArtifactParams,
) -> Result<PagesFindByArtifactResult, Refusal> {
    let pages = area.pages()?;
    let wanted = artifact(&asked.artifact_id)?;
    let found = pages.find(&person(caller.session()), wanted).await;
    let found = found.map_err(refused)?;
    Ok(PagesFindByArtifactResult {
        page: found.as_ref().map(page).transpose().map_err(refused)?,
        artifact_id: asked.artifact_id,
    })
}

pub(super) async fn read(
    area: &PagesArea,
    caller: &Caller,
    asked: PagesGetParams,
) -> Result<PagesGetResult, Refusal> {
    let pages = area.pages()?;
    let wanted = page_id(&asked.page_id)?;
    let read = pages.page(&person(caller.session()), wanted).await;
    let page = read.and_then(|view| page(&view)).map_err(refused)?;
    Ok(PagesGetResult { page })
}

pub(super) async fn releases(
    area: &PagesArea,
    _: &Caller,
    asked: PagesListReleasesParams,
) -> Result<PagesListReleasesResult, Refusal> {
    let pages = area.pages()?;
    let listed = pages.releases(page_id(&asked.page_id)?, cursor(&asked.after)?);
    let listed = listed.await.map_err(refused)?;
    Ok(PagesListReleasesResult {
        items: listed.releases.into_iter().map(release).collect(),
        next: listed.next,
    })
}

pub(super) async fn visits(
    area: &PagesArea,
    _: &Caller,
    asked: PagesListVisitsParams,
) -> Result<PagesListVisitsResult, Refusal> {
    let pages = area.pages()?;
    if asked.after.is_some() {
        return Err(Refusal::INVALID);
    }
    let days = pages.visits(page_id(&asked.page_id)?).await;
    let days = days.map_err(refused)?;
    Ok(PagesListVisitsResult {
        items: days.into_iter().filter_map(visits_of).collect(),
        next: None,
    })
}
