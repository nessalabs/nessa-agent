use super::super::{ConversationCaller, ConversationError, ConversationService};
use crate::application::{
    AccessAction, ChannelError, SettingsAuditRecord, SettingsChange, SettingsOutcome,
};
use crate::domain::{Channel, ChannelId, ChannelSwitch};

impl ConversationService {
    pub async fn set_channel_switch(
        &self,
        caller: &ConversationCaller,
        id: &ChannelId,
        switch: ChannelSwitch,
        on: bool,
    ) -> Result<Channel, ChannelError> {
        let _admission = self.admit().await.map_err(|_| ChannelError::Unavailable)?;
        if id.is_default() {
            return Err(ChannelError::Forbidden);
        }
        let store = self.channel_store().ok_or(ChannelError::Forbidden)?;
        let _switch = self.inner.moving.channel_switches.lock().await;
        let current = match self
            .channel_for_action(caller, id, AccessAction::ChannelSettings)
            .await
        {
            Ok(found) => found,
            Err(ConversationError::Unavailable) => return Err(ChannelError::Unavailable),
            Err(ConversationError::ChannelNotFound) => return Err(ChannelError::Forbidden),
            Err(error) => return Err(error.into()),
        };
        if switch == ChannelSwitch::OwnBranches && !current.may_have_own_branches() {
            return Err(ChannelError::Forbidden);
        }
        let before = current.switched(switch);
        if before == on {
            return Ok(current);
        }
        let operation = uuid::Uuid::new_v4().to_string();
        let record = |outcome| SettingsAuditRecord {
            operation_id: operation.clone(),
            caller: caller.clone(),
            change: match switch {
                ChannelSwitch::Coordinator => SettingsChange::ChannelCoordinator {
                    channel: id.clone(),
                    before,
                    after: on,
                    coordinator: current.coordinator_id(),
                },
                ChannelSwitch::OwnBranches => SettingsChange::OwnBranches {
                    channel: id.clone(),
                    before,
                    after: on,
                },
            },
            outcome,
        };
        self.record_setting(record(SettingsOutcome::Requested))
            .await
            .map_err(|_| ChannelError::Unavailable)?;
        let changed = match store.set_switch(id, switch, on).await {
            Ok(Some(changed)) => changed,
            failed => {
                if self
                    .record_setting(record(SettingsOutcome::Failed))
                    .await
                    .is_err()
                {
                    tracing::warn!(channel_id = %id, "a failed project switch was not recorded");
                }
                return Err(failed.map_or_else(ChannelError::from, |_| ChannelError::Forbidden));
            }
        };
        self.record_setting(record(SettingsOutcome::Applied {
            changed: true,
            coordinator: (switch == ChannelSwitch::Coordinator).then(|| changed.coordinator_id()),
        }))
        .await
        .map_err(|_| ChannelError::Unavailable)?;
        tracing::info!(channel_id = %id, ?switch, on, "project switched");
        Ok(changed)
    }
}
