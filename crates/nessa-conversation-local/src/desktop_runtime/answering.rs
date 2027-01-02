use super::{ConversationDirectory, RetirementFiles};
use nessa_conversation::{
    application::ConversationService,
    desktop_runtime::{
        application::{retire, BackgroundWork},
        domain::RunningRuntime,
    },
};
use std::sync::Arc;
use tokio::{signal::unix::Signal, sync::Mutex};

pub struct Retirements<Background> {
    pub requests: Mutex<Signal>,
    pub files: RetirementFiles,
    pub running: RunningRuntime,
    pub conversations: Option<Arc<ConversationService>>,
    pub conversation_data: ConversationDirectory,
    pub background: Background,
}

impl<Background: BackgroundWork> Retirements<Background> {
    pub async fn answer(self: Arc<Self>) {
        let mut requests = self.requests.lock().await;
        while requests.recv().await.is_some() {
            let request = match self.files.request() {
                Ok(request) => request,
                Err(error) => {
                    tracing::error!(%error, "invalid desktop retirement request");
                    continue;
                }
            };
            let result = retire(
                request,
                self.running.clone(),
                self.conversations.as_deref(),
                &self.conversation_data,
                &self.background,
                &self.files,
            )
            .await;
            if let Err(error) = self.files.result(&result) {
                tracing::error!(%error, "could not acknowledge desktop retirement");
            }
        }
    }
}
