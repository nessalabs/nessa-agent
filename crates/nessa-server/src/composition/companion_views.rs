use crate::conversation::application::{
    CompanionViews, ConversationError, ConversationFuture, ConversationService,
};
use nessa_installed_apps::application::InstalledApps;
use nessa_types::app_identity::ExtensionAppId;
use std::sync::Arc;
use tokio::sync::watch;

pub(super) struct DeclaredViews {
    pub(super) apps: Arc<InstalledApps>,
}

impl CompanionViews for DeclaredViews {
    fn declared<'a>(
        &'a self,
        views: &'a [(ExtensionAppId, String)],
    ) -> ConversationFuture<'a, Vec<bool>> {
        Box::pin(async move {
            self.apps
                .stand_beside_chats(views)
                .await
                .map_err(|_| ConversationError::Unavailable)
        })
    }
}

pub(super) async fn keep_told(mut changes: watch::Receiver<u64>, service: ConversationService) {
    while changes.changed().await.is_ok() {
        service.companion_views_changed();
    }
}
