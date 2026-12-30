use nessa_cloud_contract::{
    AnyoneMay, PageKind as Kind, PageReach, PageRole as Role, PageStanding,
};
use nessa_contract_cloud::shapes::{
    Page, PageAccessFixed, PageAnyoneRole, PageDraft, PageFollows, PageLive, PageOptions,
    PageRelease, PageRole, PageState, PageSummary, PageVisitDay,
};
use nessa_product_values::shapes::{PageAccess, PageKind};
use nessa_publish::{
    application::{Follows, PageView, ReleaseView, VisitDay},
    domain::PageProblem,
};
use time::OffsetDateTime;

const MOST_NAME_BYTES: usize = 200;

pub(super) fn shown_name(name: Option<&str>) -> Option<String> {
    name.map(|name| cut(name, MOST_NAME_BYTES).to_owned())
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

fn to_wire_anyone(anyone: AnyoneMay) -> PageAnyoneRole {
    match anyone {
        AnyoneMay::Edit => PageAnyoneRole::Edit,
        AnyoneMay::Comment => PageAnyoneRole::Comment,
        AnyoneMay::View => PageAnyoneRole::View,
    }
}

const fn to_wire_follows(follows: Follows) -> PageFollows {
    match follows {
        Follows::Following => PageFollows::Following,
        Follows::Waiting => PageFollows::Waiting,
        Follows::Stopped => PageFollows::Stopped,
    }
}

pub(super) fn to_wire_role(role: Role) -> PageRole {
    match role {
        Role::Owner => PageRole::Owner,
        Role::Build => PageRole::Build,
        Role::Edit => PageRole::Edit,
        Role::Comment => PageRole::Comment,
        Role::View => PageRole::View,
    }
}

pub(super) fn summary(view: &PageView) -> PageSummary {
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
        published_at_ms: published_at.filter(|_| state == PageState::Live),
        revision: view.page.revision,
        seen: view.seen,
    }
}

pub(super) fn page(view: &PageView) -> Result<Page, PageProblem> {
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
            follows: view.follows.map(to_wire_follows),
            revision: live.revision,
        },
        badge: view.badge,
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
            by: shown_name(draft.by.as_deref()),
            at_ms: draft.at_ms,
            has_live: draft.has_live,
        }),
    })
}

pub(super) fn release(release: ReleaseView) -> PageRelease {
    PageRelease {
        release: release.release,
        artifact_version: release.artifact_version.map(u64::from),
        note: release.note,
        by: shown_name(release.by.as_deref()),
        at_ms: release.at_ms,
        last_live_at_ms: release.last_live_at_ms,
        live: release.live,
    }
}

pub(super) fn visits(day: VisitDay) -> Option<PageVisitDay> {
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
