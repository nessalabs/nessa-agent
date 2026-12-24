use nessa_builders::domain::{BuildersProblem, PagesProblem};
use nessa_cloud_contract::{LimitedUse, ReachedLimit};
use nessa_contract_cloud::shapes::{
    CloudLimitDetails, CloudLimitName, PageChangedDetails, PageErrorCode, PublishingPausedDetails,
};
use nessa_product_values::SharedRefusal;
use nessa_publish::domain::{Elsewhere, PageProblem};

use super::shown::shown_name;
use crate::methods::asked::carried;
use crate::methods::refusal::Refusal;

pub(super) fn own(code: PageErrorCode) -> Refusal {
    Refusal::own(code.as_str())
}

pub(super) fn refused(problem: PageProblem) -> Refusal {
    match &problem {
        PageProblem::InvalidRequest => Refusal::INVALID,
        PageProblem::TurnEnded => Refusal::shared(SharedRefusal::Unavailable),
        PageProblem::LimitReached(limit) => limit_reached(*limit),
        PageProblem::Paused { for_everyone } => paused(*for_everyone),
        PageProblem::Stale(now) | PageProblem::AlreadyPublished(now) if now.seen > 0 => {
            Refusal::own(problem.cause()).with(Some(elsewhere(now)))
        }
        PageProblem::Unconfirmed => Refusal::own(problem.cause()).perhaps_done(),
        _ => Refusal::own(problem.cause()),
    }
}

pub(super) fn not_built(problem: BuildersProblem) -> Refusal {
    let refusal = match &problem {
        BuildersProblem::Pages(PagesProblem::Paused { for_everyone }) => paused(*for_everyone),
        BuildersProblem::Pages(PagesProblem::LimitReached(limit)) => limit_reached(*limit),
        problem => code_of(problem).map_or(Refusal::INVALID, own),
    };
    if may_be_done(&problem) {
        refusal.perhaps_done()
    } else {
        refusal
    }
}

fn may_be_done(problem: &BuildersProblem) -> bool {
    matches!(
        problem,
        BuildersProblem::Pages(PagesProblem::Unconfirmed | PagesProblem::Malformed)
            | BuildersProblem::AuditUnfinished
            | BuildersProblem::StorageUnavailable
    )
}

fn limit_reached(limit: Option<ReachedLimit>) -> Refusal {
    own(PageErrorCode::PageLimitReached).with(limit.and_then(limit_details))
}

fn paused(for_everyone: Option<bool>) -> Refusal {
    let details = for_everyone.map(|for_everyone| PublishingPausedDetails { for_everyone });
    own(PageErrorCode::PublishingPaused).with(details)
}

fn elsewhere(now: &Elsewhere) -> PageChangedDetails {
    PageChangedDetails {
        seen: now.seen,
        change: now.change,
        release: now.release.clone(),
        person_id: now.person.clone(),
        by: shown_name(now.by.as_deref()),
        at: now.at_ms,
    }
}

fn limit_details(reached: ReachedLimit) -> Option<CloudLimitDetails> {
    Some(CloudLimitDetails {
        limit: limit_name(reached.limit),
        allowed: carried(reached.allowed)?,
        used: carried(reached.used)?,
        tier_helps: reached.tier_helps,
        while_new: reached.while_new,
        resets_at: reached.resets_at_ms.and_then(carried),
    })
}

fn limit_name(limit: LimitedUse) -> CloudLimitName {
    match limit {
        LimitedUse::StoredBytes => CloudLimitName::StoredBytes,
        LimitedUse::Pages => CloudLimitName::Pages,
        LimitedUse::LiveBytes => CloudLimitName::LiveBytes,
        LimitedUse::PeopleAtOnce => CloudLimitName::PeopleAtOnce,
        LimitedUse::PublishesPerDay => CloudLimitName::PublishesPerDay,
        LimitedUse::PageOpensPerDay => CloudLimitName::PageOpensPerDay,
        LimitedUse::LiveSecondsPerMonth => CloudLimitName::LiveSecondsPerMonth,
        LimitedUse::Devices => CloudLimitName::Devices,
        LimitedUse::WebhookAddresses => CloudLimitName::WebhookAddresses,
    }
}

fn code_of(problem: &BuildersProblem) -> Option<PageErrorCode> {
    Some(match problem {
        BuildersProblem::Pages(problem) => return cloud_code(problem),
        BuildersProblem::InvalidLink => return None,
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
    })
}

fn cloud_code(problem: &PagesProblem) -> Option<PageErrorCode> {
    Some(match problem {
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
        PagesProblem::CursorExpired | PagesProblem::Refused => return None,
    })
}

#[cfg(test)]
#[path = "../../../tests/methods/refusals/pages.rs"]
mod tests;
