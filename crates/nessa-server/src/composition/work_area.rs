use std::sync::Arc;

use async_trait::async_trait;
use nessa_conversation::application::{CommentReader, ConversationCaller};
use nessa_gateway::product::{ArtifactAccess, ProductRouteState, WhoseLibrary};
use nessa_gateway_frame::{Caller, Routes};
use nessa_gateway_work::artifacts::{
    ArtifactDoor, Artifacts, ArtifactsArea, Closed, Contents, ContentsArea, ServiceArtifacts,
    ServiceContents,
};
use nessa_gateway_work::folders::{FoldersArea, Library, LibraryDoor, ServiceLibrary};
use nessa_gateway_work::github::{Github, GithubArea, GithubVaultAccess};
use nessa_gateway_work::mcp_servers::{McpServersArea, SignIns, StoredServers};
use nessa_gateway_work::records::RecordsArea;
use nessa_github_access::GithubAccess;
use nessa_product_values::SharedRefusal;
use nessa_session_view::domain::ConversationId;

pub(super) fn work(product: &ProductRouteState, github: Option<Github>) -> Routes {
    let door = Arc::new(OwnLibrary(WhoseLibrary::new(product.clone())));
    let artifacts = ArtifactsArea {
        door: door.clone(),
        artifacts: product
            .conversation
            .service
            .clone()
            .map(|service| Arc::new(ServiceArtifacts(service)) as Arc<dyn Artifacts>),
    };
    let contents = ContentsArea {
        door: Arc::new(ToArtifacts(ArtifactAccess::over(product.clone()))),
        contents: product
            .conversation
            .service
            .clone()
            .map(|service| Arc::new(ServiceContents(service)) as Arc<dyn Contents>),
        people: product.accounts.people.clone(),
    };
    let folders = FoldersArea {
        door,
        library: product
            .conversation
            .service
            .clone()
            .map(|service| Arc::new(ServiceLibrary(service)) as Arc<dyn Library>),
    };
    let servers = McpServersArea {
        servers: product
            .mcp
            .settings
            .clone()
            .map(|settings| settings as Arc<dyn StoredServers>),
        sign_ins: product
            .mcp
            .authorization
            .clone()
            .map(|owner| Arc::new(owner) as Arc<dyn SignIns>),
    };
    let github = GithubArea {
        github,
        vault: product.accounts.vault.as_ref().map(|routes| {
            Arc::new(GithubVaultAccess(routes.vault.clone())) as Arc<dyn GithubAccess>
        }),
        clock: product.clock.clone(),
    };
    let records = RecordsArea {
        apps: product.accounts.apps.clone(),
    };
    folders
        .routes()
        .join(artifacts.routes())
        .join(contents.routes())
        .join(servers.routes())
        .join(github.routes())
        .join(records.routes())
}

struct OwnLibrary(WhoseLibrary);

#[async_trait]
impl LibraryDoor for OwnLibrary {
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
