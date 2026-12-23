use async_trait::async_trait;
use nessa_auth::application::session::AuthenticatedSession;
use nessa_builders::application::{Caller, DraftAsk, Place, Taken};
use nessa_builders::domain::{BuildersProblem, PagesProblem, Published};
use nessa_cloud_contract::{PageReach, Save};
use nessa_contract_cloud::shapes::{
    Page, PageArtifactResult, PageChangeResult, PageCheckOutParams, PageCloseDraftParams,
    PageCopyParams, PageErrorCode, PageLiveRelease, PagePublishDraftParams, PageRestoreSaveParams,
    PageRestoreSaveResult, PageSave, PageSavesParams, PageSavesResult, PageStandingParams,
    PageStandingResult,
};
use nessa_product_values::shapes::{ArtifactPlace, PageAccess};
use nessa_protocol::protocol::{OutgoingMessage, RequestFrame};
use serde::de::DeserializeOwned;
use serde_json::Value;

use super::not_available::refuse;
use super::page_building::PageBuilderRoutes;
use super::page_refusal::PageRefusal;
use super::socket::{admit_grant, failure, success};
use super::state::ProductRouteState;

#[async_trait]
pub trait PageViews: Send + Sync {
    async fn view(&self, caller: &Caller, page: &str) -> Result<Page, PageRefusal>;
}

pub(super) fn caller(session: &AuthenticatedSession) -> Caller {
    let context = session.context();
    Caller {
        organization_id: context.organization_id().as_str().to_owned(),
        principal_id: context.principal_id().as_str().to_owned(),
        credential_id: context.credential_id().as_str().to_owned(),
    }
}

fn reach(access: PageAccess) -> PageReach {
    match access {
        PageAccess::Public => PageReach::Public,
        PageAccess::Link => PageReach::Link,
        PageAccess::Private => PageReach::Private,
    }
}

pub(super) const MOST_NAME_BYTES: usize = 200;

fn known(fits: bool) -> Result<(), PageErrorCode> {
    fits.then_some(()).ok_or(PageErrorCode::InvalidRequest)
}

pub(super) fn request_fits(request: &str) -> Result<(), PageErrorCode> {
    known((1..=256).contains(&request.len()))
}

pub(super) fn ids_fit(ids: &[&str]) -> Result<(), PageErrorCode> {
    known(ids.iter().all(|id| {
        (1..=64).contains(&id.len())
            && id
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'-'))
    }))
}

pub(super) fn cursor_fits(cursor: Option<&str>) -> Result<(), PageErrorCode> {
    known(cursor.is_none_or(|cursor| {
        (1..=512).contains(&cursor.len())
            && cursor
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'-'))
    }))
}

pub(super) fn cut(name: &str, most_bytes: usize) -> &str {
    if name.len() <= most_bytes {
        return name;
    }
    let end = (0..=most_bytes)
        .rev()
        .find(|at| name.is_char_boundary(*at))
        .unwrap_or(0);
    &name[..end]
}

pub(super) async fn asked<Params: DeserializeOwned>(
    params: Value,
    work: impl AsyncFnOnce(Params) -> Result<OutgoingMessage, PageRefusal>,
) -> Result<OutgoingMessage, PageRefusal> {
    let params = serde_json::from_value(params).map_err(|_| PageErrorCode::InvalidRequest)?;
    work(params).await
}

pub(super) fn refusal_of(problem: BuildersProblem) -> PageRefusal {
    match problem {
        BuildersProblem::Pages(PagesProblem::Paused { for_everyone }) => {
            PageRefusal::Paused { for_everyone }
        }
        BuildersProblem::Pages(PagesProblem::LimitReached(limit)) => {
            PageRefusal::LimitReached(limit)
        }
        problem => code_of(&problem).into(),
    }
}

fn code_of(problem: &BuildersProblem) -> PageErrorCode {
    match problem {
        BuildersProblem::Pages(problem) => cloud_code(problem),
        BuildersProblem::InvalidLink => PageErrorCode::InvalidRequest,
        BuildersProblem::PageNotFound => PageErrorCode::PageNotFound,
        BuildersProblem::PersonNotFound => PageErrorCode::PersonNotFound,
        BuildersProblem::SaveNotFound => PageErrorCode::SaveNotFound,
        BuildersProblem::ReleaseNotFound => PageErrorCode::ReleaseNotFound,
        BuildersProblem::DraftNotFound => PageErrorCode::DraftNotFound,
        BuildersProblem::ArtifactNotFound => PageErrorCode::ArtifactNotFound,
        BuildersProblem::PlaceNotFound { project: true } => PageErrorCode::ProjectNotFound,
        BuildersProblem::PlaceNotFound { project: false } => PageErrorCode::FolderNotFound,
        BuildersProblem::LibraryFull => PageErrorCode::LibraryLimitReached,
        BuildersProblem::VersionCap => PageErrorCode::VersionCap,
        BuildersProblem::UnpublishedVersions => PageErrorCode::UnpublishedVersions,
        BuildersProblem::NewerVersion { .. }
        | BuildersProblem::Behind(_)
        | BuildersProblem::AnotherDraft => PageErrorCode::StaleChange,
        BuildersProblem::NotOneFile | BuildersProblem::NotPublishable => {
            PageErrorCode::NotPublishable
        }
        BuildersProblem::TooLarge => PageErrorCode::PageTooLarge,
        BuildersProblem::RequestReused => PageErrorCode::RequestConflict,
        BuildersProblem::KeyMissing => PageErrorCode::AccountKeyMissing,
        BuildersProblem::VaultLocked => PageErrorCode::VaultLocked,
        BuildersProblem::StorageUnavailable => PageErrorCode::PageStorageUnavailable,
        BuildersProblem::AuditUnavailable => PageErrorCode::PageAuditUnavailable,
        BuildersProblem::AuditUnfinished => PageErrorCode::PublishUnconfirmed,
    }
}

fn cloud_code(problem: &PagesProblem) -> PageErrorCode {
    match problem {
        PagesProblem::NotConnected => PageErrorCode::NessaCloudNotConnected,
        PagesProblem::Locked => PageErrorCode::VaultLocked,
        PagesProblem::Unavailable | PagesProblem::Malformed => {
            PageErrorCode::NessaCloudUpstreamUnavailable
        }
        PagesProblem::Unconfirmed => PageErrorCode::PublishUnconfirmed,
        PagesProblem::Changed | PagesProblem::DraftChanged { .. } => PageErrorCode::StaleChange,
        PagesProblem::AlreadyInvited => PageErrorCode::AlreadyInvited,
        PagesProblem::NotFound => PageErrorCode::PageNotFound,
        PagesProblem::ReleaseGone => PageErrorCode::ReleaseNotFound,
        PagesProblem::Forbidden => PageErrorCode::NotAllowed,
        PagesProblem::RequestReused => PageErrorCode::RequestConflict,
        PagesProblem::CopiesOff => PageErrorCode::CopiesOff,
        PagesProblem::PageStopped => PageErrorCode::PageStopped,
        PagesProblem::Paused { .. } => PageErrorCode::PublishingPaused,
        PagesProblem::LimitReached(_) => PageErrorCode::PageLimitReached,
        PagesProblem::CursorExpired | PagesProblem::Refused => PageErrorCode::InvalidRequest,
    }
}

fn shown(save: Save) -> PageSave {
    PageSave {
        by: Some(cut(&save.by_name, MOST_NAME_BYTES).to_owned())
            .filter(|name| save.replaced && !name.is_empty()),
        save_id: save.save,
        at: save.at_ms,
    }
}

fn live(published: Published) -> PageLiveRelease {
    PageLiveRelease {
        release: published.release,
        person_id: published.person,
        by: published
            .by
            .map(|name| cut(&name, MOST_NAME_BYTES).to_owned()),
        at: published.at_ms,
    }
}

fn version(number: u64) -> Result<u32, PageErrorCode> {
    u32::try_from(number)
        .ok()
        .filter(|number| *number > 0)
        .ok_or(PageErrorCode::InvalidRequest)
}

fn place(place: ArtifactPlace) -> Result<Place, PageErrorCode> {
    known(place.folder_id.is_none() || place.channel_id.is_none())?;
    for id in [&place.folder_id, &place.channel_id].into_iter().flatten() {
        ids_fit(&[id])?;
    }
    Ok(Place {
        folder: place.folder_id,
        project: place.channel_id,
    })
}

fn artifact_answer(id: &str, request_id: String, taken: Taken) -> OutgoingMessage {
    success(
        id,
        &PageArtifactResult {
            request_id,
            artifact_id: taken.filed.artifact,
            version: u64::from(taken.filed.version),
            release: taken.release,
        },
    )
}

pub(super) async fn dispatch(
    state: &ProductRouteState,
    session: &AuthenticatedSession,
    frame: RequestFrame,
) -> OutgoingMessage {
    let Some(building) = state.accounts.page_builders.clone() else {
        return refuse(
            frame,
            PageErrorCode::InvalidRequest.as_str(),
            PageErrorCode::NotAvailableYet.as_str(),
        );
    };
    let id = frame.id.clone();
    let makes_an_artifact = matches!(frame.method.as_str(), "page.copy" | "page.checkOut");
    if makes_an_artifact {
        if let Err(code) = admit_grant(state, session, "artifacts.change").await {
            return failure(&id, code);
        }
    }
    let caller = caller(session);
    let PageBuilderRoutes { builders, views } = building.for_one_sign_in().await;
    let after_change = async |page: &str| {
        views
            .view(&caller, page)
            .await
            .map_err(|_| PageErrorCode::PublishUnconfirmed)
    };
    let answered = match frame.method.as_str() {
        "page.standing" => {
            asked::<PageStandingParams>(frame.params, async |params| {
                ids_fit(&[&params.page_id])?;
                let seen = views.view(&caller, &params.page_id).await?.summary.seen;
                let here = builders
                    .standing(&caller, &params.page_id)
                    .await
                    .map_err(refusal_of)?;
                Ok(success(
                    &id,
                    &PageStandingResult {
                        page_id: params.page_id,
                        seen,
                        artifact_id: here.artifact,
                        newest: here.newest.map(u64::from),
                        has_live: here.has_live,
                        published: here.published,
                        merging: here.merging.map(u64::from),
                        live: here.live.map(live),
                        you: here.you,
                    },
                ))
            })
            .await
        }
        "page.checkOut" => {
            asked::<PageCheckOutParams>(frame.params, async |params| {
                request_fits(&params.request_id)?;
                ids_fit(&[&params.page_id])?;
                let over = params.over.map(version).transpose()?;
                let taken = builders
                    .take_in(
                        &caller,
                        &params.request_id,
                        &params.page_id,
                        reach(params.access),
                        over,
                    )
                    .await
                    .map_err(refusal_of)?;
                Ok(artifact_answer(&id, params.request_id, taken))
            })
            .await
        }
        "page.copy" => {
            asked::<PageCopyParams>(frame.params, async |params| {
                request_fits(&params.request_id)?;
                let taken = builders
                    .copy(
                        &caller,
                        &params.request_id,
                        &params.url,
                        &place(params.place)?,
                    )
                    .await
                    .map_err(refusal_of)?;
                Ok(artifact_answer(&id, params.request_id, taken))
            })
            .await
        }
        "page.publishDraft" => {
            asked::<PagePublishDraftParams>(frame.params, async |params| {
                request_fits(&params.request_id)?;
                ids_fit(&[&params.page_id, &params.artifact_id])?;
                if let Some(replaces) = &params.replaces {
                    ids_fit(&[replaces])?;
                }
                let ask = DraftAsk {
                    page: params.page_id,
                    artifact: params.artifact_id,
                    version: version(params.version)?,
                    replaces: params.replaces,
                };
                builders
                    .publish_draft(&caller, &params.request_id, &ask)
                    .await
                    .map_err(refusal_of)?;
                let page = after_change(&ask.page).await?;
                Ok(success(
                    &id,
                    &PageChangeResult {
                        request_id: params.request_id,
                        page,
                    },
                ))
            })
            .await
        }
        "page.closeDraft" => {
            asked::<PageCloseDraftParams>(frame.params, async |params| {
                request_fits(&params.request_id)?;
                ids_fit(&[&params.page_id, &params.release])?;
                builders
                    .close_draft(
                        &caller,
                        &params.request_id,
                        &params.page_id,
                        &params.release,
                    )
                    .await
                    .map_err(refusal_of)?;
                let page = after_change(&params.page_id).await?;
                Ok(success(
                    &id,
                    &PageChangeResult {
                        request_id: params.request_id,
                        page,
                    },
                ))
            })
            .await
        }
        "page.saves" => {
            asked::<PageSavesParams>(frame.params, async |params| {
                ids_fit(&[&params.page_id])?;
                cursor_fits(params.cursor.as_deref())?;
                let listed = builders
                    .saves(&params.page_id, params.cursor.as_deref())
                    .await
                    .map_err(refusal_of)?;
                Ok(success(
                    &id,
                    &PageSavesResult {
                        saves: listed.items.into_iter().map(shown).collect(),
                        next: listed.next,
                    },
                ))
            })
            .await
        }
        "page.restoreSave" => {
            asked::<PageRestoreSaveParams>(frame.params, async |params| {
                request_fits(&params.request_id)?;
                ids_fit(&[&params.page_id, &params.save_id])?;
                let put = builders
                    .restore_save(
                        &caller,
                        &params.request_id,
                        &params.page_id,
                        &params.save_id,
                        params.expected_live_change,
                    )
                    .await
                    .map_err(refusal_of)?;
                let page = after_change(&params.page_id).await?;
                Ok(success(
                    &id,
                    &PageRestoreSaveResult {
                        request_id: params.request_id,
                        replaced: put.replaced.map(shown),
                        page,
                    },
                ))
            })
            .await
        }
        _ => return failure(&id, "unknown_method"),
    };
    answered.unwrap_or_else(|refusal| refusal.answer(&id))
}
