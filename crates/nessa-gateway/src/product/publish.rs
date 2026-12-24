use nessa_product_values::wire_bounds::{MAX_CURSOR_BYTES, MAX_WIRE_INTEGER};
use std::sync::Arc;

use async_trait::async_trait;
use nessa_agent_ports::agent_execution::sessions::ArtifactId;
use nessa_auth::application::session::AuthenticatedSession;
use nessa_builders::application::Caller as BuildersCaller;
use nessa_cloud_contract::{
    AnyoneMay, PageKind as Kind, PageOptions as Options, PageReach, PageRole as Role, PageStanding,
};
use nessa_contract_cloud::shapes::{
    Page, PageAccessFixed, PageAnyoneRole, PageChangeResult, PageChangedDetails, PageDeleteResult,
    PageDraft, PageErrorCode, PageFindResult, PageFirst, PageListResult, PageLive, PageOptions,
    PagePublishParams, PageRelease, PageReleasesResult, PageResult, PageRole,
    PageSetServerUnlockParams, PageState, PageSummary, PageVisitDay, PageVisitsResult,
};
use nessa_product_values::shapes::{PageAccess, PageKind};
use nessa_protocol::protocol::{OutgoingMessage, RequestFrame};
use nessa_publish::{
    application::{
        Caller, ChangeAsk, LiveSettings, PageView, Pages, Publish, PublishFirst, ReleaseView,
        Restore, SetAccess, VisitDay, Want,
    },
    domain::{is_name, is_note, Access, Elsewhere, PageProblem},
};
use serde::Serialize;
use time::OffsetDateTime;

use crate::nessa_cloud::builders::{not_done, person};

use super::{
    cloud_params::cloud_params,
    page_builds::{cut, refusal_of, PageViews, MOST_NAME_BYTES},
    page_refusal::PageRefusal,
    socket::{failure, failure_with_details, success},
    state::ProductRouteState,
};

pub struct PublishedViews {
    pages: Arc<Pages>,
}

impl PublishedViews {
    pub fn new(pages: Arc<Pages>) -> Self {
        Self { pages }
    }
}

#[async_trait]
impl PageViews for PublishedViews {
    async fn view(&self, caller: &BuildersCaller, wanted: &str) -> Result<Page, PageRefusal> {
        let seen = self.pages.page(&person(caller), wanted).await;
        match seen.map_err(Refused::from).and_then(|view| page(&view)) {
            Ok(page) => Ok(page),
            Err(Refused::Code(code)) => Err(code.into()),
            Err(Refused::Page(problem)) => Err(refusal_of(not_done(problem))),
        }
    }
}

const MOST_REQUEST_BYTES: usize = 256;
const MOST_VERSIONS: u64 = ArtifactId::MAX_VERSIONS as u64;
const ID_DIGITS: usize = 32;

enum Refused {
    Code(PageErrorCode),
    Page(PageProblem),
}

const INVALID: Refused = Refused::Code(PageErrorCode::InvalidRequest);

impl From<PageProblem> for Refused {
    fn from(problem: PageProblem) -> Self {
        Self::Page(problem)
    }
}

cloud_params! {
    PageParams:
    List = PageList,
    Find = PageFind,
    Read = PageRead,
    Releases = PageReleases,
    Visits = PageVisits,
    Publish = PagePublish,
    Restore = PageRestore,
    SetLive = PageSetLive,
    SetServerUnlock = PageSetServerUnlock,
    SetAccess = PageSetAccess,
    ReplaceLink = PageReplaceLink,
    SetOptions = PageSetOptions,
    TakeDown = PageTakeDown,
    Delete = PageDelete,
}

type Answer = Result<OutgoingMessage, Refused>;

pub(super) async fn dispatch(
    state: &ProductRouteState,
    session: &AuthenticatedSession,
    frame: RequestFrame,
) -> OutgoingMessage {
    let id = frame.id;
    let params = PageParams::read(&frame.method, frame.params);
    let answer = match (params, state.accounts.pages.as_deref()) {
        (None, _) => Err(INVALID),
        (Some(PageParams::SetServerUnlock(PageSetServerUnlockParams { .. })), _) => {
            Err(Refused::Code(PageErrorCode::NotAvailableYet))
        }
        (Some(_), None) => Err(Refused::Code(PageErrorCode::NessaCloudNotConfigured)),
        (Some(params), Some(pages)) => answer(pages, &caller(session), &id, params).await,
    };
    answer.unwrap_or_else(|refused| refusal(&id, refused))
}

fn caller(session: &AuthenticatedSession) -> Caller {
    let context = session.context();
    Caller {
        organization: context.organization_id().as_str().to_owned(),
        principal: context.principal_id().as_str().to_owned(),
        credential: context.credential_id().as_str().to_owned(),
        agent: None,
    }
}

async fn answer(pages: &Pages, caller: &Caller, id: &str, params: PageParams) -> Answer {
    match params {
        PageParams::List(params) => {
            let listed = pages.list(caller, cursor(&params.cursor)?).await?;
            told(
                id,
                &PageListResult {
                    pages: listed.pages.iter().map(summary).collect(),
                    next: listed.next,
                },
            )
        }
        PageParams::Find(params) => {
            let found = pages.find(caller, artifact(&params.artifact_id)?).await?;
            told(
                id,
                &PageFindResult {
                    page: found.as_ref().map(page).transpose()?,
                    artifact_id: params.artifact_id,
                },
            )
        }
        PageParams::Read(params) => {
            let read = pages.page(caller, page_id(&params.page_id)?).await?;
            told(id, &PageResult { page: page(&read)? })
        }
        PageParams::Releases(params) => {
            let listed = pages
                .releases(page_id(&params.page_id)?, cursor(&params.cursor)?)
                .await?;
            told(
                id,
                &PageReleasesResult {
                    releases: listed.releases.into_iter().map(release).collect(),
                    next: listed.next,
                },
            )
        }
        PageParams::Visits(params) => {
            if params.cursor.is_some() {
                return Err(INVALID);
            }
            let days = pages.visits(page_id(&params.page_id)?).await?;
            told(
                id,
                &PageVisitsResult {
                    days: days.into_iter().filter_map(visits).collect(),
                    next: None,
                },
            )
        }
        PageParams::Publish(params) => {
            let publish = publish(params)?;
            let done = pages.publish(caller, &publish).await?;
            changed(id, publish.request, &done)
        }
        PageParams::Restore(params) => {
            let ask = ask(params.request_id, params.page_id, params.expected_change)?;
            let back = Restore {
                release: release_id(&params.release)?.to_owned(),
                from_draft: params.from_draft.unwrap_or(false),
            };
            let done = pages.restore(caller, &ask, &back).await?;
            changed(id, ask.request, &done)
        }
        PageParams::SetAccess(params) => {
            let set = SetAccess {
                ask: ask(params.request_id, params.page_id, params.expected_change)?,
                access: access(params.access, params.name)?,
            };
            let done = pages.set_access(caller, &set).await?;
            changed(id, set.ask.request, &done)
        }
        PageParams::ReplaceLink(params) => {
            let ask = ask(params.request_id, params.page_id, params.expected_change)?;
            let done = pages.replace_link(caller, &ask).await?;
            changed(id, ask.request, &done)
        }
        PageParams::SetOptions(params) => {
            let ask = ask(params.request_id, params.page_id, params.expected_change)?;
            let done = pages
                .set_options(caller, &ask, &options(&params.options))
                .await?;
            changed(id, ask.request, &done)
        }
        PageParams::SetLive(params) => {
            let ask = ask(
                params.request_id,
                params.page_id,
                params.expected_live_change,
            )?;
            let settings = LiveSettings {
                together: params.together,
                anyone: params.anyone.map(anyone),
            };
            let done = pages.set_live(caller, &ask, settings).await?;
            changed(id, ask.request, &done)
        }
        PageParams::TakeDown(params) => {
            let ask = ask(params.request_id, params.page_id, params.expected_change)?;
            let done = pages.take_down(caller, &ask).await?;
            changed(id, ask.request, &done)
        }
        PageParams::Delete(params) => {
            let ask = ask(params.request_id, params.page_id, params.expected_change)?;
            pages.delete(caller, &ask).await?;
            told(
                id,
                &PageDeleteResult {
                    request_id: ask.request,
                    page_id: ask.page,
                },
            )
        }
        PageParams::SetServerUnlock(_) => Err(Refused::Code(PageErrorCode::NotAvailableYet)),
    }
}

fn told<Told: Serialize>(id: &str, answer: &Told) -> Answer {
    Ok(success(id, answer))
}

fn changed(id: &str, request_id: String, view: &PageView) -> Answer {
    told(
        id,
        &PageChangeResult {
            request_id,
            page: page(view)?,
        },
    )
}

fn refusal(id: &str, refused: Refused) -> OutgoingMessage {
    let problem = match refused {
        Refused::Code(code) => return failure(id, code.as_str()),
        Refused::Page(problem) => problem,
    };
    match &problem {
        PageProblem::LimitReached(limit) => PageRefusal::LimitReached(*limit).answer(id),
        PageProblem::Paused { for_everyone } => PageRefusal::Paused {
            for_everyone: *for_everyone,
        }
        .answer(id),
        PageProblem::Stale(now) | PageProblem::AlreadyPublished(now) if now.seen > 0 => {
            match serde_json::to_value(elsewhere(now)) {
                Ok(details) => failure_with_details(id, problem.cause(), details),
                Err(_) => failure(id, problem.cause()),
            }
        }
        _ => failure(id, problem.cause()),
    }
}

fn shown(name: Option<&str>) -> Option<String> {
    name.map(|name| cut(name, MOST_NAME_BYTES).to_owned())
}

fn elsewhere(now: &Elsewhere) -> PageChangedDetails {
    PageChangedDetails {
        seen: now.seen,
        change: now.change,
        release: now.release.clone(),
        person_id: now.person.clone(),
        by: shown(now.by.as_deref()),
        at: now.at_ms,
    }
}

fn valid<Value>(is_valid: bool, value: Value) -> Result<Value, Refused> {
    if is_valid {
        Ok(value)
    } else {
        Err(INVALID)
    }
}

fn is_id(text: &str, prefix: &str) -> bool {
    text.strip_prefix(prefix).is_some_and(|digits| {
        digits.len() == ID_DIGITS
            && digits
                .bytes()
                .all(|digit| matches!(digit, b'0'..=b'9' | b'a'..=b'f'))
    })
}

fn page_id(page: &str) -> Result<&str, Refused> {
    valid(is_id(page, "page_"), page)
}

fn release_id(release: &str) -> Result<&str, Refused> {
    valid(is_id(release, "release_"), release)
}

fn artifact(artifact: &str) -> Result<&str, Refused> {
    valid(ArtifactId::read(artifact).is_some(), artifact)
}

fn cursor(cursor: &Option<String>) -> Result<Option<&str>, Refused> {
    let allowed = |byte: u8| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_');
    match cursor.as_deref() {
        None => Ok(None),
        Some(cursor) => valid(
            (1..=MAX_CURSOR_BYTES).contains(&cursor.len()) && cursor.bytes().all(allowed),
            Some(cursor),
        ),
    }
}

fn request(request: String) -> Result<String, Refused> {
    valid((1..=MOST_REQUEST_BYTES).contains(&request.len()), request)
}

fn change(change: u64) -> Result<u64, Refused> {
    valid((1..=MAX_WIRE_INTEGER).contains(&change), change)
}

fn ask(request_id: String, page: String, expected: u64) -> Result<ChangeAsk, Refused> {
    page_id(&page)?;
    Ok(ChangeAsk {
        request: request(request_id)?,
        page,
        change: change(expected)?,
    })
}

fn access(wanted: PageAccess, name: Option<String>) -> Result<Access, Refused> {
    match (wanted, name) {
        (PageAccess::Private, None) => Ok(Access::Private),
        (PageAccess::Link, None) => Ok(Access::Link),
        (PageAccess::Public, Some(name)) => valid(is_name(&name), Access::Public { name }),
        _ => Err(INVALID),
    }
}

fn first(first: PageFirst) -> Result<PublishFirst, Refused> {
    Ok(PublishFirst {
        access: access(first.access, first.name)?,
        options: options(&first.options),
        together: first.together,
        anyone: first.anyone.map(anyone),
    })
}

fn publish(params: PagePublishParams) -> Result<Publish, Refused> {
    let want = match (params.first, params.page_id, params.expected_change) {
        (Some(wanted), None, None) => Want::First(first(wanted)?),
        (None, Some(page), Some(expected)) => {
            page_id(&page)?;
            Want::Again {
                page,
                change: change(expected)?,
            }
        }
        _ => return Err(INVALID),
    };
    artifact(&params.artifact_id)?;
    let version = valid(
        (1..=MOST_VERSIONS).contains(&params.version),
        params.version,
    )?;
    Ok(Publish {
        request: request(params.request_id)?,
        artifact: params.artifact_id,
        version: u32::try_from(version).map_err(|_| INVALID)?,
        note: valid(params.note.as_deref().is_none_or(is_note), params.note)?,
        want,
        shown: None,
    })
}

fn options(options: &PageOptions) -> Options {
    Options {
        copies: options.copies,
        searchable: options.searchable,
    }
}

fn anyone(anyone: PageAnyoneRole) -> AnyoneMay {
    match anyone {
        PageAnyoneRole::Edit => AnyoneMay::Edit,
        PageAnyoneRole::Comment => AnyoneMay::Comment,
        PageAnyoneRole::View => AnyoneMay::View,
    }
}

fn to_wire_anyone(anyone: AnyoneMay) -> PageAnyoneRole {
    match anyone {
        AnyoneMay::Edit => PageAnyoneRole::Edit,
        AnyoneMay::Comment => PageAnyoneRole::Comment,
        AnyoneMay::View => PageAnyoneRole::View,
    }
}

fn to_wire_role(role: Role) -> PageRole {
    match role {
        Role::Owner => PageRole::Owner,
        Role::Build => PageRole::Build,
        Role::Edit => PageRole::Edit,
        Role::Comment => PageRole::Comment,
        Role::View => PageRole::View,
    }
}

fn summary(view: &PageView) -> PageSummary {
    let (release, published_at) = match &view.page.standing {
        PageStanding::Live { release, since_ms } => (Some(release.clone()), Some(*since_ms)),
        PageStanding::Unpublished | PageStanding::TakenDown { .. } => (None, None),
    };
    let state = match &view.page.standing {
        _ if view.page.stopped_by_nessa => PageState::Stopped,
        PageStanding::Unpublished => PageState::Unpublished,
        PageStanding::Live { .. } => PageState::Live,
        PageStanding::TakenDown { .. } => PageState::Down,
    };
    PageSummary {
        page_id: view.page.page.clone(),
        artifact_id: view.record.as_ref().map(|record| record.artifact.clone()),
        kind: match view.page.kind {
            Kind::App => PageKind::App,
            Kind::Doc => PageKind::Doc,
        },
        title: view
            .title
            .clone()
            .unwrap_or_else(|| view.page.address.clone()),
        url: view.url.clone(),
        link: view.link.clone(),
        state,
        access: match view.page.reach {
            PageReach::Public => PageAccess::Public,
            PageReach::Link => PageAccess::Link,
            PageReach::Private => PageAccess::Private,
        },
        role: to_wire_role(view.role),
        artifact_version: release
            .is_some()
            .then_some(view.artifact_version)
            .flatten()
            .map(u64::from),
        release: release.filter(|_| state == PageState::Live),
        published_at: published_at.filter(|_| state == PageState::Live),
        change: view.page.revision,
        seen: view.seen,
    }
}

fn page(view: &PageView) -> Result<Page, Refused> {
    let live = view.live.as_ref().ok_or(PageProblem::Unavailable)?;
    Ok(Page {
        summary: summary(view),
        options: PageOptions {
            copies: view.page.options.copies,
            searchable: view.page.options.searchable,
        },
        live: PageLive {
            together: live.together,
            anyone: live.anyone.map(to_wire_anyone),
            change: live.revision,
        },
        badge: view.badge,
        server_unlock: (view.page.reach == PageReach::Private).then_some(false),
        access_fixed: view.access_fixed.then_some(PageAccessFixed::SharedContent),
        draft: view.draft.as_ref().map(|draft| PageDraft {
            release: draft.release.clone(),
            url: draft.url.clone(),
            artifact_id: draft
                .made_here
                .as_ref()
                .map(|(artifact, _)| artifact.clone()),
            artifact_version: draft
                .made_here
                .as_ref()
                .map(|(_, version)| u64::from(*version)),
            by: shown(draft.by.as_deref()),
            at: draft.at_ms,
            has_live: draft.has_live,
        }),
    })
}

fn release(release: ReleaseView) -> PageRelease {
    PageRelease {
        release: release.release,
        artifact_version: release.artifact_version.map(u64::from),
        note: release.note,
        by: shown(release.by.as_deref()),
        at: release.at_ms,
        last_live_at: release.last_live_at_ms,
        live: release.live,
    }
}

fn visits(day: VisitDay) -> Option<PageVisitDay> {
    let seconds = i64::try_from(day.start_ms / 1_000).ok()?;
    let date = OffsetDateTime::from_unix_timestamp(seconds).ok()?.date();
    Some(PageVisitDay {
        day: format!(
            "{:04}-{:02}-{:02}",
            date.year(),
            u8::from(date.month()),
            date.day()
        ),
        visits: day.opens,
    })
}
