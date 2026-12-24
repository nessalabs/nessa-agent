use nessa_cloud_contract::Device;

pub const LISTING_REFRESH_MS: u64 = 24 * 60 * 60 * 1000;
pub const FAILED_RETRY_MS: u64 = 10 * 60 * 1000;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum NotListedReason {
    LinkingOff,
    NoRelay,
    Failed,
    Pending,
}

impl NotListedReason {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::LinkingOff => "linkingOff",
            Self::NoRelay => "noRelay",
            Self::Failed => "failed",
            Self::Pending => "pending",
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DirectoryState {
    Listed { at_ms: u64 },
    NotListed(NotListedReason),
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Reached {
    pub relay: String,
    pub native_key: [u8; 32],
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Description {
    pub name: String,
    pub reach: Result<Reached, NotListedReason>,
}

impl Description {
    pub fn is_said_by(&self, listed: &Device, is_signed: bool, native_key: &str) -> bool {
        let same_reach = match (&self.reach, &listed.reach) {
            (Ok(wanted), Some(listed)) => {
                is_signed && wanted.relay == listed.relay && listed.native_key == native_key
            }
            (Err(_), None) => true,
            _ => false,
        };
        same_reach && listed.name == self.name
    }

    pub fn state(&self, at_ms: u64) -> DirectoryState {
        match self.reach {
            Ok(_) => DirectoryState::Listed { at_ms },
            Err(reason) => DirectoryState::NotListed(reason),
        }
    }
}

pub fn next_sequence(now_ms: u64, listed: &Device) -> u64 {
    let last = listed.reach.as_ref().map_or(0, |reach| reach.sequence);
    now_ms.max(last + 1)
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Told {
    pub sign_in: u64,
    pub description: Description,
    pub at_ms: u64,
    pub worked: bool,
}

pub fn is_due(told: Option<&Told>, sign_in: u64, wanted: &Description, now_ms: u64) -> bool {
    told.is_none_or(|told| {
        let again_after = if told.worked {
            LISTING_REFRESH_MS
        } else {
            FAILED_RETRY_MS
        };
        told.sign_in != sign_in
            || &told.description != wanted
            || now_ms.saturating_sub(told.at_ms) >= again_after
    })
}
