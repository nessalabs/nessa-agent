use super::super::{ConversationCaller, ConversationError, ConversationService};
use crate::application::{
    ConversationFuture, SavedStart, SavedStartProblem, SettingsAuditRecord, SettingsChange,
    SettingsOutcome,
};
use crate::domain::{
    Channel, ChannelId, ReplyStyle, ReplyStyleSettings, RoleStyles, SettingsScope, StyleRole,
};
use nessa_agent_domain::model_metadata::value_objects::EffortLevel;
use nessa_auth_ports::domain::{OrganizationId, PrincipalId};
use nessa_conversation_core::ConversationId;

pub trait ReplyStyleStore: Send + Sync {
    fn styles(
        &self,
        organization: &OrganizationId,
        owner: &PrincipalId,
        channel: Option<&ChannelId>,
    ) -> ConversationFuture<'_, RoleStyles>;
    fn set_style(
        &self,
        organization: &OrganizationId,
        owner: &PrincipalId,
        channel: Option<&ChannelId>,
        role: StyleRole,
        choice: Option<ReplyStyle>,
    ) -> ConversationFuture<'_, ()>;
    fn pin(&self, conversation: &ConversationId, start: PinnedStart) -> ConversationFuture<'_, ()>;
    fn pinned(&self, conversation: &ConversationId) -> ConversationFuture<'_, Option<PinnedStart>>;
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PinnedStart {
    pub role: StyleRole,
    pub style: ReplyStyle,
    pub job: Option<String>,
    pub steps: Option<String>,
    pub effort: Option<EffortLevel>,
    pub saved: Option<SavedStart>,
}

#[derive(Default)]
pub struct ReplyStyleBinding {
    store: Option<std::sync::Arc<dyn ReplyStyleStore>>,
    changes: tokio::sync::Mutex<()>,
}

impl ReplyStyleBinding {
    pub(super) fn new(store: Option<std::sync::Arc<dyn ReplyStyleStore>>) -> Self {
        Self {
            store,
            changes: tokio::sync::Mutex::new(()),
        }
    }
}

impl ConversationService {
    fn reply_style_store(&self) -> Option<&std::sync::Arc<dyn ReplyStyleStore>> {
        self.inner.creating.reply_styles.store.as_ref()
    }

    pub(in crate::application::service) async fn settings_scope(
        &self,
        caller: &ConversationCaller,
        channel: Option<ChannelId>,
    ) -> Result<SettingsScope, ConversationError> {
        match channel {
            None => Ok(SettingsScope::Global),
            Some(channel) => {
                self.authorize_channel_settings(caller, &channel).await?;
                Ok(SettingsScope::Channel(channel))
            }
        }
    }

    async fn read_styles(
        &self,
        organization: &OrganizationId,
        owner: &PrincipalId,
        scope: SettingsScope,
    ) -> Result<ReplyStyleSettings, ConversationError> {
        let Some(store) = self.reply_style_store() else {
            return Ok(ReplyStyleSettings::new(
                scope,
                RoleStyles::default(),
                RoleStyles::default(),
            ));
        };
        let nessa = store.styles(organization, owner, None).await?;
        let channel = match scope.channel() {
            Some(channel) => store.styles(organization, owner, Some(channel)).await?,
            None => RoleStyles::default(),
        };
        Ok(ReplyStyleSettings::new(scope, nessa, channel))
    }

    pub async fn reply_styles(
        &self,
        caller: &ConversationCaller,
        channel: Option<ChannelId>,
    ) -> Result<ReplyStyleSettings, ConversationError> {
        let scope = self.settings_scope(caller, channel).await?;
        self.read_styles(&caller.organization_id, &caller.principal_id, scope)
            .await
    }

    pub async fn set_reply_style(
        &self,
        caller: &ConversationCaller,
        channel: Option<ChannelId>,
        role: StyleRole,
        choice: Option<ReplyStyle>,
    ) -> Result<ReplyStyleSettings, ConversationError> {
        let scope = self.settings_scope(caller, channel).await?;
        let store = self
            .reply_style_store()
            .ok_or(ConversationError::Unavailable)?
            .clone();
        let (organization, owner) = (&caller.organization_id, &caller.principal_id);
        let _change = self.inner.creating.reply_styles.changes.lock().await;
        let before = store
            .styles(organization, owner, scope.channel())
            .await?
            .get(role)
            .cloned();
        if before == choice {
            return self.read_styles(organization, owner, scope).await;
        }
        let operation = uuid::Uuid::new_v4().to_string();
        let record = |outcome| SettingsAuditRecord {
            operation_id: operation.clone(),
            caller: caller.clone(),
            change: SettingsChange::ReplyStyle {
                channel: scope.channel().cloned(),
                role,
                before: before.clone(),
                requested: choice.clone(),
            },
            outcome,
        };
        self.record_setting(record(SettingsOutcome::Requested))
            .await?;
        if let Err(error) = store
            .set_style(organization, owner, scope.channel(), role, choice.clone())
            .await
        {
            if self
                .record_setting(record(SettingsOutcome::Failed))
                .await
                .is_err()
            {
                tracing::warn!(
                    role = role.as_str(),
                    "a failed reply style change was not recorded"
                );
            }
            return Err(error);
        }
        self.record_setting(record(SettingsOutcome::Applied {
            changed: true,
            coordinator: None,
        }))
        .await?;
        self.read_styles(organization, owner, scope).await
    }

    pub(in crate::application::service) async fn pin_reply_style(
        &self,
        id: &ConversationId,
        caller: &ConversationCaller,
        channel: Option<&Channel>,
        effort: Option<EffortLevel>,
        saved: Option<SavedStart>,
    ) -> Result<(), ConversationError> {
        let Some(store) = self.reply_style_store() else {
            return match saved {
                Some(_) => Err(ConversationError::SavedStart(
                    SavedStartProblem::Unavailable,
                )),
                None => Ok(()),
            };
        };
        let role = match channel {
            Some(channel) if *id == channel.coordinator_id() => StyleRole::Coordinator,
            Some(_) => StyleRole::Thread,
            None => StyleRole::Thread,
        };
        let scope = channel.map_or(SettingsScope::Global, |channel| {
            SettingsScope::Channel(channel.id().clone())
        });
        let style = self
            .read_styles(&caller.organization_id, &caller.principal_id, scope)
            .await?
            .effective(role);
        let job = role.job().map(str::to_owned);
        let steps = match channel {
            Some(channel) if role == StyleRole::Coordinator => self.told_steps(channel).await,
            _ => None,
        };
        let start = PinnedStart {
            role,
            style,
            job,
            steps,
            effort,
            saved,
        };
        store.pin(id, start).await
    }

    pub(in crate::application::service) async fn shows_only_posts(
        &self,
        id: &ConversationId,
    ) -> Result<bool, ConversationError> {
        Ok(self.pinned_start(id).await?.is_some_and(|start| {
            start.role == StyleRole::Coordinator && start.job.as_deref() == start.role.job()
        }))
    }

    pub(in crate::application::service) async fn pinned_steps(
        &self,
        id: &ConversationId,
    ) -> Result<Option<String>, ConversationError> {
        Ok(self.pinned_start(id).await?.and_then(|start| start.steps))
    }

    pub(in crate::application::service) async fn pinned_start(
        &self,
        id: &ConversationId,
    ) -> Result<Option<PinnedStart>, ConversationError> {
        match self.reply_style_store() {
            Some(store) => store.pinned(id).await,
            None => Ok(None),
        }
    }
}
