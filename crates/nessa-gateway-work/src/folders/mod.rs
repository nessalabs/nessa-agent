mod changes;
mod reads;
mod refusals;
mod service;

use std::sync::Arc;

use async_trait::async_trait;
use nessa_artifacts::application::Arranged;
use nessa_contract_work::methods::{
    FoldersCreate, FoldersDelete, FoldersList, FoldersMove, FoldersRename,
};
use nessa_chat_artifacts::{FoldersPage, LibraryChange};
use nessa_conversation::application::ConversationCaller;
use nessa_conversation::domain::ChannelId;
use nessa_gateway_frame::{Caller, Refused, Routes};
use nessa_product_values::SharedRefusal;

pub use service::ServiceLibrary;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LibraryRule {
    FolderNotFound,
    ProjectNotFound,
    NameMoved,
    Cycle,
    OtherOwner,
    KindChanged,
    Full,
    RequestReused,
    Malformed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotArranged {
    Refused(LibraryRule),
    Lost,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Unread;

#[async_trait]
pub trait Library: Send + Sync {
    async fn folders(
        &self,
        reader: ConversationCaller,
        project: Option<ChannelId>,
        after: u64,
        limit: usize,
    ) -> Result<FoldersPage, Unread>;

    async fn arrange(
        &self,
        by: ConversationCaller,
        change: LibraryChange,
    ) -> Result<Arranged, NotArranged>;
}

#[async_trait]
pub trait LibraryDoor: Send + Sync {
    async fn open(&self, caller: &Caller) -> Result<(), SharedRefusal>;
}

pub struct FoldersArea {
    pub door: Arc<dyn LibraryDoor>,
    pub library: Option<Arc<dyn Library>>,
}

impl FoldersArea {
    pub fn routes(self) -> Routes {
        let area = Arc::new(self);
        Routes::new()
            .on::<FoldersList, _>(&area)
            .on::<FoldersCreate, _>(&area)
            .on::<FoldersRename, _>(&area)
            .on::<FoldersMove, _>(&area)
            .on::<FoldersDelete, _>(&area)
    }
}

impl FoldersArea {
    async fn acting<E>(
        &self,
        caller: &Caller,
        request_id: &str,
    ) -> Result<(ConversationCaller, &dyn Library), Refused<E>> {
        self.door.open(caller).await.map_err(Refused::Shared)?;
        let library = self
            .library
            .as_deref()
            .ok_or(Refused::Shared(SharedRefusal::NotSupported))?;
        let caller = ConversationCaller {
            organization_id: caller.organization().clone(),
            principal_id: caller.principal().clone(),
            surface_id: caller.credential().as_str().to_owned(),
            action_id: request_id.to_owned(),
            person: None,
        };
        Ok((caller, library))
    }
}

fn malformed<E>() -> Refused<E> {
    Refused::Shared(SharedRefusal::InvalidRequest)
}
