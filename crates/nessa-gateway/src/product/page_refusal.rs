use nessa_cloud_contract::{LimitedUse, ReachedLimit};
use nessa_contract_cloud::shapes::PageErrorCode;
use nessa_contract_cloud::shapes::{CloudLimitDetails, CloudLimitName, PublishingPausedDetails};
use nessa_protocol::protocol::OutgoingMessage;

use super::socket::{failure, failure_with_details};

pub(super) const MAX_WIRE_INTEGER: u64 = 9_007_199_254_740_991;
pub(super) const MAX_CURSOR_BYTES: usize = 512;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PageRefusal {
    Code(PageErrorCode),
    LimitReached(Option<ReachedLimit>),
    Paused { for_everyone: Option<bool> },
}

impl From<PageErrorCode> for PageRefusal {
    fn from(code: PageErrorCode) -> Self {
        Self::Code(code)
    }
}

impl PageRefusal {
    pub fn answer(self, id: &str) -> OutgoingMessage {
        let (code, details) = match self {
            Self::Code(code) => (code, None),
            Self::LimitReached(limit) => (
                PageErrorCode::PageLimitReached,
                limit
                    .and_then(limit_details)
                    .and_then(|details| serde_json::to_value(details).ok()),
            ),
            Self::Paused { for_everyone } => (
                PageErrorCode::PublishingPaused,
                for_everyone.and_then(|for_everyone| {
                    serde_json::to_value(PublishingPausedDetails { for_everyone }).ok()
                }),
            ),
        };
        match details {
            Some(details) => failure_with_details(id, code.as_str(), details),
            None => failure(id, code.as_str()),
        }
    }
}

fn limit_details(reached: ReachedLimit) -> Option<CloudLimitDetails> {
    let carried = |number: u64| (number <= MAX_WIRE_INTEGER).then_some(number);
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
