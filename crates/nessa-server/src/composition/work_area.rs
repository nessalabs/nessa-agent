use std::sync::Arc;

use async_trait::async_trait;
use nessa_contract_work::shapes::{IssueErrorCode, IssueStartLead};
use nessa_conversation::application::{CommentReader, ConversationCaller};
use nessa_gateway::product::{
    ArtifactAccess, IssueAccess, IssueBoard, ProductRouteState, WhoseLibrary,
};
use nessa_gateway_frame::{Caller, Routes};
use nessa_gateway_work::artifacts::{
    AppSaves, ArtifactDoor, Artifacts, ArtifactsArea, Closed, Contents, ContentsArea, SavedArea,
    ServiceAppSaves, ServiceArtifacts, ServiceContents,
};
use nessa_gateway_work::folders::{FoldersArea, Library, LibraryDoor, ServiceLibrary};
use nessa_gateway_work::github::{Github, GithubArea, GithubVaultAccess};
use nessa_gateway_work::installed_apps::{
    AppChats, HeldTransfers, InstalledAppsArea, ProjectDefaults, ServiceAppConversations,
    ServiceProjects, ServiceTrustedApps, StartsWith, TrustedApps, TrustedAppsArea,
};
use nessa_gateway_work::issues::{Board, Held, IssueDoor, IssuesArea, LeadRefused as NoLead};
use nessa_gateway_work::mcp_apps::{AppCalls, McpAppsArea, ServiceAppCalls};
use nessa_gateway_work::mcp_servers::{McpServersArea, SignIns, StoredServers};
use nessa_gateway_work::records::RecordsArea;
use nessa_github_access::GithubAccess;
use nessa_issues::domain::{Issue, ProjectId, ThreadId};
use nessa_product_values::shapes::WorkOwner;
use nessa_product_values::SharedRefusal;
use nessa_session_view::domain::{ConversationId, ConversationModelId};
use nessa_types::agents::AgentId;

pub(super) struct Work {
    pub(super) routes: Routes,
    pub(super) transfers: Arc<HeldTransfers>,
}

pub(super) fn work(product: &ProductRouteState, github: Option<Github>) -> Work {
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
    let saved = SavedArea {
        saves: product
            .conversation
            .service
            .clone()
            .map(|service| Arc::new(ServiceAppSaves(service)) as Arc<dyn AppSaves>),
    };
    let app_calls = McpAppsArea {
        calls: product
            .conversation
            .service
            .clone()
            .map(|service| Arc::new(ServiceAppCalls(service)) as Arc<dyn AppCalls>),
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
    let issues = IssuesArea {
        door: Arc::new(ToIssues(IssueAccess::over(product.clone()))),
        issues: product.issues.clone(),
        moves: product.owner_moves(),
    };
    let transfers = HeldTransfers::new(
        product.accounts.apps.clone(),
        product.accounts.held_transfers.clone(),
    );
    let apps = InstalledAppsArea {
        apps: product.accounts.apps.clone(),
        chats: product
            .conversation
            .service
            .clone()
            .map(|service| AppChats {
                conversations: Arc::new(ServiceAppConversations(service.clone())),
                projects: Arc::new(ServiceProjects {
                    service,
                    defaults: Arc::new(DefaultAgent(product.clone())),
                }),
            }),
        transfers: transfers.clone(),
    };
    let trusted = TrustedAppsArea {
        trusted: product
            .conversation
            .service
            .clone()
            .map(|service| Arc::new(ServiceTrustedApps(service)) as Arc<dyn TrustedApps>),
    };
    let routes = folders
        .routes()
        .join(artifacts.routes())
        .join(contents.routes())
        .join(saved.routes())
        .join(app_calls.routes())
        .join(servers.routes())
        .join(github.routes())
        .join(records.routes())
        .join(issues.routes())
        .join(apps.routes())
        .join(trusted.routes());
    Work {
        routes,
        transfers: Arc::new(transfers),
    }
}

struct DefaultAgent(ProductRouteState);

impl ProjectDefaults for DefaultAgent {
    fn now(&self) -> Option<StartsWith> {
        let listing = self.0.agents_listing()?;
        let listed = listing
            .agents
            .iter()
            .find(|entry| entry.agent == listing.default_agent)?;
        let model = std::iter::once(&listed.default_model)
            .chain(listed.models.iter().map(|model| &model.model_id))
            .find(|id| listed.models.iter().any(|model| &model.model_id == *id))?;
        let agent = AgentId::parse(&listed.agent)?;
        self.0
            .agents
            .gateway_catalog
            .current()
            .agents()
            .get(agent)?;
        Some(StartsWith {
            agent,
            model: ConversationModelId::new(model.clone()).ok()?,
        })
    }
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

struct ToIssues(IssueAccess);

fn at(board: &Board) -> IssueBoard {
    IssueBoard {
        owner: board.owner.clone(),
        shared: board.shared,
    }
}

#[async_trait]
impl IssueDoor for ToIssues {
    async fn open(
        &self,
        method: &'static str,
        caller: &Caller,
        owner: Option<&WorkOwner>,
    ) -> Result<(Board, Held), IssueErrorCode> {
        let (IssueBoard { owner, shared }, held) = self.0.open(method, caller, owner).await?;
        Ok((Board { owner, shared }, held))
    }

    async fn issue(
        &self,
        method: &'static str,
        caller: &Caller,
        board: &Board,
        issue: &str,
    ) -> Result<Issue, IssueErrorCode> {
        self.0.issue(method, caller, &at(board), issue).await
    }

    async fn project(
        &self,
        method: &'static str,
        caller: &Caller,
        board: &Board,
        project: &ProjectId,
    ) -> Result<(), IssueErrorCode> {
        self.0.project(method, caller, &at(board), project).await
    }

    async fn thread(&self, caller: &Caller, thread: &str) -> Result<ThreadId, IssueErrorCode> {
        self.0.thread(caller, thread).await
    }

    async fn start_lead(
        &self,
        caller: &Caller,
        project: &ProjectId,
        start: &IssueStartLead,
    ) -> Result<ThreadId, NoLead> {
        let started = self.0.start_lead(caller, project, start).await;
        started.map_err(|refused| NoLead {
            code: refused.code,
            may_have_started: refused.may_have_started,
        })
    }

    async fn abandon(&self, caller: &Caller, started: ThreadId) {
        self.0.abandon(caller, started).await;
    }

    async fn may_use_github(&self, caller: &Caller) -> bool {
        self.0.may_use_github(caller).await
    }
}
