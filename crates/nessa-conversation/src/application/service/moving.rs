pub(super) mod arriving;
mod channel_switches;
pub(super) mod channels;
pub(super) mod folder_copies;
pub(super) mod group_owners;
pub(super) mod handoffs;
pub(super) mod leaving;
pub(super) mod model_changes;
pub(super) mod selection;
pub(super) mod side_chats;

use super::wiring::ChannelsWiring;
use std::sync::Arc;

pub(super) struct MovingState {
    settings_audit: Option<Arc<dyn crate::application::SettingsAudit>>,
    channels: channels::ChannelBinding,
    channel_switches: tokio::sync::Mutex<()>,
    group_closure: Option<Arc<dyn nessa_auth_ports::application::group_admin::GroupClosureReader>>,
    app_reaches: Option<Arc<dyn nessa_auth_ports::application::app_credential::AppReaches>>,
    channel_work: Option<group_owners::ChannelWorkStores>,
}

impl MovingState {
    pub(super) fn new(
        settings_audit: Option<Arc<dyn crate::application::SettingsAudit>>,
        channels: Option<ChannelsWiring>,
        home_boxes: Option<Arc<dyn channels::HomeBoxes>>,
        group_closure: Option<
            Arc<dyn nessa_auth_ports::application::group_admin::GroupClosureReader>,
        >,
        app_reaches: Option<Arc<dyn nessa_auth_ports::application::app_credential::AppReaches>>,
        channel_work: Option<group_owners::ChannelWorkStores>,
    ) -> Self {
        Self {
            settings_audit,
            channels: channels::ChannelBinding::new(channels, home_boxes),
            channel_switches: tokio::sync::Mutex::new(()),
            group_closure,
            app_reaches,
            channel_work,
        }
    }
}
