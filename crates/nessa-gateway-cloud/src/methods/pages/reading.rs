use nessa_contract_cloud::shapes::{
    PageFindParams, PageFindResult, PageListParams, PageListResult, PageReadParams,
    PageReleasesParams, PageReleasesResult, PageResult, PageVisitsParams, PageVisitsResult,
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
    asked: PageListParams,
) -> Result<PageListResult, Refusal> {
    let pages = area.pages()?;
    let after = cursor(&asked.cursor)?;
    let listed = pages.list(&person(caller.session()), after).await;
    let listed = listed.map_err(refused)?;
    Ok(PageListResult {
        pages: listed.pages.iter().map(summary).collect(),
        next: listed.next,
    })
}

pub(super) async fn find(
    area: &PagesArea,
    caller: &Caller,
    asked: PageFindParams,
) -> Result<PageFindResult, Refusal> {
    let pages = area.pages()?;
    let wanted = artifact(&asked.artifact_id)?;
    let found = pages.find(&person(caller.session()), wanted).await;
    let found = found.map_err(refused)?;
    Ok(PageFindResult {
        page: found.as_ref().map(page).transpose().map_err(refused)?,
        artifact_id: asked.artifact_id,
    })
}

pub(super) async fn read(
    area: &PagesArea,
    caller: &Caller,
    asked: PageReadParams,
) -> Result<PageResult, Refusal> {
    let pages = area.pages()?;
    let wanted = page_id(&asked.page_id)?;
    let read = pages.page(&person(caller.session()), wanted).await;
    let page = read.and_then(|view| page(&view)).map_err(refused)?;
    Ok(PageResult { page })
}

pub(super) async fn releases(
    area: &PagesArea,
    _: &Caller,
    asked: PageReleasesParams,
) -> Result<PageReleasesResult, Refusal> {
    let pages = area.pages()?;
    let listed = pages.releases(page_id(&asked.page_id)?, cursor(&asked.cursor)?);
    let listed = listed.await.map_err(refused)?;
    Ok(PageReleasesResult {
        releases: listed.releases.into_iter().map(release).collect(),
        next: listed.next,
    })
}

pub(super) async fn visits(
    area: &PagesArea,
    _: &Caller,
    asked: PageVisitsParams,
) -> Result<PageVisitsResult, Refusal> {
    let pages = area.pages()?;
    if asked.cursor.is_some() {
        return Err(Refusal::INVALID);
    }
    let days = pages.visits(page_id(&asked.page_id)?).await;
    let days = days.map_err(refused)?;
    Ok(PageVisitsResult {
        days: days.into_iter().filter_map(visits_of).collect(),
        next: None,
    })
}
