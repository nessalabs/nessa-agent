use std::sync::Arc;

use async_trait::async_trait;
use nessa_auth::application::session::AuthenticatedSession;
use nessa_gateway_frame::{Caller, FollowOpeners};
use nessa_gateway_work::artifacts::{
    ArtifactDoor, Artifacts, ArtifactsArea, Closed, Contents, ContentsArea, ServiceArtifacts,
    ServiceContents,
};
use nessa_gateway_work::folders::{FoldersArea, Library, LibraryDoor, ServiceLibrary};
use nessa_gateway_work::following::{
    ArtifactFollowDoor, RecordsFollowDoor, WorkFollows, WorkflowsView,
};
use nessa_product_values::SharedRefusal;
use nessa_session_view::domain::ConversationId;

use super::{shared, WhoseLibrary};
use crate::conversation::application::ConversationCaller;
use crate::product::{state::ProductRouteState, ArtifactAccess};
use nessa_chat_artifacts::CommentReader;

struct Door(WhoseLibrary);

#[async_trait]
impl LibraryDoor for Door {
    async fn open(&self, caller: &Caller) -> Result<(), SharedRefusal> {
        self.0.open(caller.session()).await
    }
}

struct ToArtifacts(ArtifactAccess);

#[async_trait]
impl ArtifactDoor for ToArtifacts {
    async fn without_a_chat(&self, caller: &Caller) -> Result<(), Closed> {
        self.0.without_a_chat(caller).await.map_err(Closed::told)
    }

    async fn to_read(
        &self,
        caller: &Caller,
        chat: &ConversationId,
    ) -> Result<CommentReader, Closed> {
        self.0.to_read(caller, chat).await.map_err(Closed::told)
    }

    async fn to_change(
        &self,
        method: &'static str,
        caller: &Caller,
        chat: &ConversationId,
    ) -> Result<(), Closed> {
        self.0
            .to_change(method, caller, chat)
            .await
            .map_err(Closed::told)
    }

    async fn opens(
        &self,
        method: &'static str,
        caller: &Caller,
        chat: &ConversationId,
        themselves: ConversationCaller,
    ) -> Result<ConversationCaller, Closed> {
        self.0
            .opens(method, caller, chat, themselves)
            .await
            .map_err(Closed::told)
    }
}

#[async_trait]
impl ArtifactFollowDoor for ToArtifacts {
    async fn without_a_chat(&self, session: &AuthenticatedSession) -> Result<(), Closed> {
        self.0
            .session_without_a_chat(session)
            .await
            .map_err(Closed::told)
    }

    async fn to_read(
        &self,
        session: &AuthenticatedSession,
        chat: &ConversationId,
    ) -> Result<CommentReader, Closed> {
        self.0
            .session_to_read(session, chat)
            .await
            .map_err(Closed::told)
    }
}

pub(crate) fn work_follows(
    state: &ProductRouteState,
    workflows: Option<Arc<dyn WorkflowsView>>,
) -> Arc<WorkFollows> {
    Arc::new(WorkFollows {
        artifacts: state.conversation.artifacts.clone(),
        artifact_door: Arc::new(ToArtifacts(ArtifactAccess::over(state.clone()))),
        records: state
            .accounts
            .apps
            .clone()
            .map(|apps| apps as Arc<dyn RecordsFollowDoor>),
        workflows,
    })
}

pub(crate) fn with_work_follows(
    state: ProductRouteState,
    workflows: Option<Arc<dyn WorkflowsView>>,
) -> ProductRouteState {
    let opener = work_follows(&state, workflows);
    state.with_follow_openers(FollowOpeners::new().and(opener))
}

pub(crate) fn with_library_areas(state: ProductRouteState) -> ProductRouteState {
    let door = Arc::new(Door(WhoseLibrary::new(state.clone())));
    let artifacts = ArtifactsArea {
        door: door.clone(),
        artifacts: state
            .conversation
            .artifacts
            .clone()
            .map(|artifacts| Arc::new(ServiceArtifacts(artifacts)) as Arc<dyn Artifacts>),
    };
    let contents = ContentsArea {
        door: Arc::new(ToArtifacts(ArtifactAccess::over(state.clone()))),
        contents: state
            .conversation
            .artifacts
            .clone()
            .zip(state.conversation.service.clone())
            .map(|(artifacts, conversations)| {
                Arc::new(ServiceContents {
                    artifacts,
                    conversations,
                }) as Arc<dyn Contents>
            }),
        people: state.accounts.people.clone(),
    };
    let folders = FoldersArea {
        door,
        library: state
            .conversation
            .artifacts
            .clone()
            .map(|artifacts| Arc::new(ServiceLibrary(artifacts)) as Arc<dyn Library>),
    };
    state.with_areas(
        folders
            .routes()
            .join(artifacts.routes())
            .join(contents.routes()),
    )
}

#[test]
fn an_answer_the_door_does_not_know_is_not_a_yes() {
    for (code, refusal) in [
        ("not_allowed", SharedRefusal::NotAllowed),
        ("not_signed_in", SharedRefusal::NotSignedIn),
        ("busy", SharedRefusal::Unavailable),
        ("session_not_found", SharedRefusal::Unavailable),
    ] {
        assert_eq!(shared(code), refusal, "{code}");
    }
}
