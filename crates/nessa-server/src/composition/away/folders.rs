use crate::conversation::application::ConversationService;
use async_trait::async_trait;
use nessa_away::application::{FolderCall, FoldersHere};
use nessa_conversation::application::{FolderAsk, FolderUser};
use nessa_session_view::domain::ConversationId;

pub(super) struct GatewayFolders(pub(super) ConversationService);

#[async_trait]
impl FoldersHere for GatewayFolders {
    fn asks(&self, chat: &str) -> Option<FolderAsk> {
        self.0.folder_ask(chat)
    }

    async fn use_folder(
        &self,
        call: &FolderCall,
        machine: &str,
        who: &str,
    ) -> Result<String, String> {
        let by = FolderUser {
            conversation: ConversationId::new(&call.chat)
                .map_err(|_| "unavailable: this chat isn't known here".to_owned())?,
            machine: machine.to_owned(),
            person: who.to_owned(),
            call: call.id.clone(),
        };
        self.0.use_linked_folder(by, call.request.clone()).await
    }
}
