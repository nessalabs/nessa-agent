pub(super) mod arriving;
pub(super) mod channels;
pub(super) mod folder_copies;
pub(super) mod group_owners;
pub(super) mod handoffs;
pub(super) mod leaving;
pub(super) mod model_changes;
pub(super) mod selection;

use std::sync::{Arc, OnceLock};

pub(super) struct MovingState {
    /// Records each change made from Settings before it is reported.
    /// Unbound refuses those changes.
    settings_audit: OnceLock<Arc<dyn crate::application::SettingsAudit>>,
    /// Where channels, and which conversation is in which, are kept.
    channels: channels::ChannelBinding,
    /// Held across a channel coordinator switch's read, audit and write.
    channel_switches: tokio::sync::Mutex<()>,
    /// The one read of group membership, for lists of work a group owns.
    /// Unbound, a person reaches only their own.
    group_closure: OnceLock<Arc<dyn nessa_auth::application::group_admin::GroupClosureReader>>,
    app_reaches: OnceLock<Arc<dyn nessa_auth::application::app_credential::AppReaches>>,
    /// Stores that keep work under a channel's project for its owner.
    channel_work: OnceLock<group_owners::ChannelWorkStores>,
}

impl MovingState {
    pub(super) fn new() -> Self {
        Self {
            settings_audit: OnceLock::new(),
            channels: Default::default(),
            channel_switches: tokio::sync::Mutex::new(()),
            group_closure: OnceLock::new(),
            app_reaches: OnceLock::new(),
            channel_work: OnceLock::new(),
        }
    }
}
