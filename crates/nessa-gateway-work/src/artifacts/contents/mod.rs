mod comments;
mod reads;
mod refusals;
mod revise;
mod service;

use std::collections::BTreeMap;
use std::sync::Arc;

use async_trait::async_trait;
use nessa_agent_ports::agent_execution::sessions::ArtifactId;
use nessa_artifacts::application::Written;
use nessa_artifacts::domain::CommentId;
use nessa_auth::application::people_admin::PersonAdmin;
use nessa_auth::domain::{PersonName, PrincipalId};
use nessa_conversation::application::{
    ArtifactCommentsView, ArtifactListing, ArtifactReach, ArtifactRepliesView,
    ArtifactRevise as Revision, CommentAnswer, CommentAsk, CommentReader, ConversationCaller,
};
use nessa_gateway_frame::{AdmittedAs, Caller, Refused, Routes};
use nessa_product_values::{ErrorCode, Method, SharedRefusal};
use nessa_protocol::product::methods::{
    ArtifactComment, ArtifactComments, ArtifactGet, ArtifactReplies, ArtifactReply,
    ArtifactResolve, ArtifactRevise, ArtifactVersions,
};
use nessa_session_view::domain::ConversationId;

use self::refusals::Told;
use super::{chat, malformed};

pub use service::ServiceContents;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ContentRule {
    ArtifactNotFound,
    ChatNotFound,
    OthersChat,
    CommentGone,
    Full,
    TooOften,
    RequestReused,
    Stale,
    ReplaceRequired,
    NotADocument,
    VersionCap,
    UploadNotHeld,
    NoneKept,
    Malformed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Failed {
    Refused(ContentRule),
    NotStarted,
    Lost,
}

#[async_trait]
pub trait Contents: Send + Sync {
    async fn versions(
        &self,
        reader: ConversationCaller,
        reach: ArtifactReach,
        artifact: ArtifactId,
    ) -> Result<ArtifactListing, Failed>;

    async fn comments(
        &self,
        reader: ConversationCaller,
        reach: ArtifactReach,
        artifact: ArtifactId,
        after: Option<u64>,
    ) -> Result<ArtifactCommentsView, Failed>;

    async fn replies(
        &self,
        reader: ConversationCaller,
        reach: ArtifactReach,
        artifact: ArtifactId,
        thread: CommentId,
        before: u64,
    ) -> Result<ArtifactRepliesView, Failed>;

    async fn write(
        &self,
        by: Commenting,
        reach: ArtifactReach,
        artifact: ArtifactId,
        ask: CommentAsk,
    ) -> Result<CommentAnswer, Failed>;

    async fn revise(
        &self,
        by: ConversationCaller,
        chat: ConversationId,
        ask: Revision,
    ) -> Result<Written, Failed>;
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Commenting {
    pub opens: ConversationCaller,
    pub signs: ConversationCaller,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Closed {
    Shared(SharedRefusal),
    NoChat,
    OthersChat,
}

impl Closed {
    pub fn told(code: &str) -> Self {
        match code {
            "conversation_not_found" | "conversation_deleted" => Self::NoChat,
            "capabilities_refused" => Self::OthersChat,
            "conversations_not_configured" => Self::Shared(SharedRefusal::NotSupported),
            code => Self::Shared(
                [
                    SharedRefusal::InvalidRequest,
                    SharedRefusal::NotAllowed,
                    SharedRefusal::NotSignedIn,
                ]
                .into_iter()
                .find(|shared| shared.code() == code)
                .unwrap_or(SharedRefusal::Unavailable),
            ),
        }
    }
}

#[async_trait]
pub trait ArtifactDoor: Send + Sync {
    async fn without_a_chat(&self, caller: &Caller) -> Result<(), Closed>;

    async fn to_read(
        &self,
        caller: &Caller,
        chat: &ConversationId,
    ) -> Result<CommentReader, Closed>;

    async fn to_change(
        &self,
        method: &'static str,
        caller: &Caller,
        chat: &ConversationId,
    ) -> Result<(), Closed>;

    async fn opens(
        &self,
        method: &'static str,
        caller: &Caller,
        chat: &ConversationId,
        themselves: ConversationCaller,
    ) -> Result<ConversationCaller, Closed>;
}

pub struct ContentsArea {
    pub door: Arc<dyn ArtifactDoor>,
    pub contents: Option<Arc<dyn Contents>>,
    pub people: Option<Arc<dyn PersonAdmin>>,
}

struct Way {
    reach: ArtifactReach,
    opens: ConversationCaller,
    signs: ConversationCaller,
}

impl ContentsArea {
    pub fn routes(self) -> Routes {
        let area = Arc::new(self);
        Routes::new()
            .on::<ArtifactGet, _>(&area)
            .on::<ArtifactVersions, _>(&area)
            .on::<ArtifactComments, _>(&area)
            .on::<ArtifactReplies, _>(&area)
            .on::<ArtifactComment, _>(&area)
            .on::<ArtifactReply, _>(&area)
            .on::<ArtifactResolve, _>(&area)
            .on::<ArtifactRevise, _>(&area)
    }

    fn contents<E>(&self) -> Result<&dyn Contents, Refused<E>> {
        self.contents
            .as_deref()
            .ok_or(Refused::Shared(SharedRefusal::NotSupported))
    }

    async fn reading<M: Method<Error: Told>>(
        &self,
        caller: &Caller,
        named: Option<&str>,
    ) -> Result<Way, Refused<M::Error>> {
        let signs = themselves(caller, caller.frame());
        let Some(named) = named else {
            return self.without_a_chat::<M>(caller, signs).await;
        };
        let chat = chat(named)?;
        let reader = self
            .door
            .to_read(caller, &chat)
            .await
            .map_err(M::Error::closed)?;
        self.through::<M>(caller, chat, reader, signs).await
    }

    async fn commenting<M: Method<Error: Told>>(
        &self,
        caller: &Caller,
        named: Option<&str>,
        request_id: &str,
    ) -> Result<Way, Refused<M::Error>> {
        let signs = themselves(caller, request_id);
        let Some(named) = named else {
            return self.without_a_chat::<M>(caller, signs).await;
        };
        let chat = chat(named)?;
        self.door
            .to_change(M::NAME, caller, &chat)
            .await
            .map_err(M::Error::closed)?;
        self.through::<M>(caller, chat, CommentReader::Checked, signs)
            .await
    }

    async fn through<M: Method<Error: Told>>(
        &self,
        caller: &Caller,
        chat: ConversationId,
        reader: CommentReader,
        signs: ConversationCaller,
    ) -> Result<Way, Refused<M::Error>> {
        let opens = self
            .door
            .opens(M::NAME, caller, &chat, signs.clone())
            .await
            .map_err(M::Error::closed)?;
        Ok(Way {
            reach: ArtifactReach::Chat(chat, reader),
            opens,
            signs,
        })
    }

    async fn without_a_chat<M: Method<Error: Told>>(
        &self,
        caller: &Caller,
        signs: ConversationCaller,
    ) -> Result<Way, Refused<M::Error>> {
        match caller.admitted_as() {
            AdmittedAs::Owner => {}
            AdmittedAs::Grant { .. }
            | AdmittedAs::App { .. }
            | AdmittedAs::Share { .. }
            | AdmittedAs::Visitor { .. } => {
                return Err(malformed());
            }
        }
        self.door
            .without_a_chat(caller)
            .await
            .map_err(M::Error::closed)?;
        Ok(Way {
            reach: ArtifactReach::Artifact,
            opens: signs.clone(),
            signs,
        })
    }

    async fn names(
        &self,
        caller: &Caller,
        people: Vec<PrincipalId>,
    ) -> BTreeMap<PrincipalId, PersonName> {
        match (people.is_empty(), self.people.as_deref()) {
            (false, Some(registry)) => registry
                .names(caller.session().context().organization_id(), &people)
                .await
                .unwrap_or_default(),
            _ => BTreeMap::new(),
        }
    }
}

fn themselves(caller: &Caller, action_id: &str) -> ConversationCaller {
    ConversationCaller::signed_in(caller.session(), action_id.to_owned())
}
