use nessa_protocol::nessa_cloud::devices::{DeviceKind, DeviceRecord, RecordProblem};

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
    Listed { seq: u64, at_ms: u64 },
    NotListed(NotListedReason),
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct DirectoryRecord {
    pub seq: u64,
    pub digest: [u8; 32],
    pub listed_at_ms: u64,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ListingContent {
    pub user_id: String,
    pub account_key: [u8; 32],
    pub native_key: [u8; 32],
    pub name: String,
    pub platform: String,
    pub relay: String,
}

impl ListingContent {
    pub fn record(&self, seq: u64, issued_at_ms: u64) -> DeviceRecord {
        DeviceRecord {
            kind: DeviceKind::Gateway,
            user_id: self.user_id.clone(),
            account_key: self.account_key,
            native_key: Some(self.native_key),
            seq,
            issued_at_ms,
            name: self.name.clone(),
            platform: self.platform.clone(),
            relay: Some(self.relay.clone()),
        }
    }

    pub fn digest(&self) -> Result<[u8; 32], RecordProblem> {
        self.record(0, 0).digest()
    }
}

pub fn next_seq(now_ms: u64, last: Option<&DirectoryRecord>) -> u64 {
    last.map_or(now_ms, |last| now_ms.max(last.seq + 1))
}

pub fn needs_put(last: Option<&DirectoryRecord>, digest: &[u8; 32], now_ms: u64) -> bool {
    last.is_none_or(|last| {
        &last.digest != digest || now_ms.saturating_sub(last.listed_at_ms) >= LISTING_REFRESH_MS
    })
}

pub fn retry_due(failed_at_ms: Option<u64>, now_ms: u64) -> bool {
    failed_at_ms.is_none_or(|at| now_ms.saturating_sub(at) >= FAILED_RETRY_MS)
}
