use super::session::subscription_refusal;
use crate::read_only_sync::application::GatewayError;
use nessa_contract_desk::shapes::{FollowsChanged, FollowsEnded};
use nessa_contract_people::shapes::GrantFollowed;
use std::collections::BTreeMap;

pub(super) const GRANT_FOLLOW_ID: &str = "grants";
const WAITING_GRANT_BYTES: usize = 512 * 1024;

pub(crate) struct GrantChanges {
    pub start: bool,
    pub grants: Vec<GrantFollowed>,
    pub place: String,
}

pub(crate) enum GrantDelivery {
    Changed(GrantChanges),
    Again,
    Refused(GatewayError),
}

#[derive(Default)]
pub(super) struct GrantFollow {
    start: bool,
    grants: BTreeMap<String, (usize, GrantFollowed)>,
    bytes: usize,
    place: Option<String>,
    complete: bool,
    ended: Option<FollowsEnded>,
}

impl GrantFollow {
    pub fn changed(&mut self, told: FollowsChanged) -> Result<(), GatewayError> {
        if self.ended.is_some() {
            return Err(GatewayError::Protocol);
        }
        if told.whole == Some(true) {
            *self = Self {
                start: true,
                ..Self::default()
            };
        }
        if let Some(change) = told.change {
            self.keep(change)?;
        }
        if told.place.is_some() {
            self.place = told.place;
        }
        self.complete = told.more != Some(true);
        if self.complete && self.place.is_none() {
            return Err(GatewayError::Protocol);
        }
        Ok(())
    }

    fn keep(&mut self, change: serde_json::Value) -> Result<(), GatewayError> {
        let bytes = change.to_string().len();
        let grant: GrantFollowed =
            serde_json::from_value(change).map_err(|_| GatewayError::Protocol)?;
        let id = grant.conversation_id.clone();
        let replaced = self.grants.insert(id, (bytes, grant));
        self.bytes = self.bytes + bytes - replaced.map_or(0, |(bytes, _)| bytes);
        if self.bytes > WAITING_GRANT_BYTES {
            tracing::warn!(
                limit = "client.grant_bytes",
                "product session hit an operational limit"
            );
            return Err(GatewayError::Protocol);
        }
        Ok(())
    }

    pub fn ended(&mut self, ended: FollowsEnded) {
        self.ended.get_or_insert(ended);
    }

    pub fn take(&mut self) -> Option<GrantDelivery> {
        if self.complete {
            let taken = std::mem::take(self);
            self.ended = taken.ended;
            return Some(GrantDelivery::Changed(GrantChanges {
                start: taken.start,
                grants: taken.grants.into_values().map(|(_, grant)| grant).collect(),
                place: taken.place?,
            }));
        }
        self.ended.take().map(|ended| match ended.refusal {
            Some(refusal) if !ended.again => {
                GrantDelivery::Refused(subscription_refusal(refusal.code))
            }
            _ => GrantDelivery::Again,
        })
    }
}

#[cfg(test)]
#[path = "../../../../tests/read_only_sync/gateway/grant_follow.rs"]
mod tests;
