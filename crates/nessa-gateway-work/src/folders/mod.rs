mod changes;
mod reads;
mod refusals;
mod service;

use std::sync::Arc;

use async_trait::async_trait;
use nessa_artifacts::application::Arranged;
use nessa_conversation::application::{ConversationCaller, FoldersPage, LibraryChange};
use nessa_conversation::domain::ChannelId;
use nessa_gateway_frame::{AdmittedAs, Caller, Refused, Routes};
use nessa_product_values::SharedRefusal;
use nessa_protocol::product::methods::{
    FolderCreate, FolderDelete, FolderList, FolderMove, FolderRename,
};

pub use service::ServiceLibrary;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LibraryRule {
    FolderNotFound,
    ProjectNotFound,
    NameMoved,
    Cycle,
    OtherOwner,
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

pub struct FoldersArea {
    pub library: Arc<dyn Library>,
}

impl FoldersArea {
    pub fn routes(self) -> Routes {
        let area = Arc::new(self);
        Routes::new()
            .on::<FolderList, _>(&area)
            .on::<FolderCreate, _>(&area)
            .on::<FolderRename, _>(&area)
            .on::<FolderMove, _>(&area)
            .on::<FolderDelete, _>(&area)
    }
}

fn acting<E>(caller: &Caller, request_id: &str) -> Result<ConversationCaller, Refused<E>> {
    match caller.admitted_as() {
        AdmittedAs::Owner => Ok(ConversationCaller {
            organization_id: caller.organization().clone(),
            principal_id: caller.principal().clone(),
            surface_id: caller.credential().as_str().to_owned(),
            action_id: request_id.to_owned(),
            person: None,
        }),
        AdmittedAs::Grant { .. } | AdmittedAs::Share { .. } => {
            Err(Refused::Shared(SharedRefusal::NotAllowed))
        }
    }
}

fn malformed<E>() -> Refused<E> {
    Refused::Shared(SharedRefusal::InvalidRequest)
}
