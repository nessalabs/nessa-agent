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
    settings_audit: OnceLock<Arc<dyn crate::application::SettingsAudit>>,
    channels: channels::ChannelBinding,
    channel_switches: tokio::sync::Mutex<()>,
    group_closure:
        OnceLock<Arc<dyn nessa_auth_ports::application::group_admin::GroupClosureReader>>,
    app_reaches: OnceLock<Arc<dyn nessa_auth_ports::application::app_credential::AppReaches>>,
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
