use std::sync::Arc;

use async_trait::async_trait;
use nessa_auth::application::session::AuthenticatedSession;
use nessa_auth::domain::Owner;
use nessa_chat_artifacts::CommentReader;
use nessa_contract_work::methods::names;
use nessa_contract_work::shapes::{
    IssueErrorCode, IssueProvidersCheckParams, IssueProvidersCloseIssueParams, IssueSlotName,
    IssueStartLead, IssueSyncStatus, IssuesCallSlotParams, IssuesCallSlotResult,
    IssuesOpenSlotResult, IssuesSyncSourceParams, ProviderCloseOutcome,
};
use nessa_conversation::application::ConversationCaller;
use nessa_gateway::product::{
    ArtifactAccess, BoardAccess, FileAccess, IssueAccess, IssueBoard, ProductRouteState,
    TrackerAccess, WhoseLibrary,
};
use nessa_gateway_definitions::DefinitionsArea;
use nessa_gateway_frame::{Caller, Routes};
use nessa_gateway_work::artifacts::{
    AppSaves, ArtifactDoor, Artifacts, ArtifactsArea, AskedRange, Closed, Contents, ContentsArea,
    FilesArea, HeldBy, HeldFiles, KeptPagesArea, NoRange, SavedArea, ServiceAppSaves,
    ServiceArtifacts, ServiceContents,
};
use nessa_gateway_work::folders::{FoldersArea, Library, LibraryDoor, ServiceLibrary};
use nessa_gateway_work::following::{
    ArtifactFollowDoor, IssueBoardAccess, IssueFollowUnavailable, IssuesFollowDoor,
    ProviderNotKnown, RecordsFollowDoor, WorkFollows, WorkflowsView,
};
use nessa_gateway_work::github::{Github, GithubArea, GithubVaultAccess};
use nessa_gateway_work::installed_apps::{
    AppChats, HeldTransfers, InstalledAppsArea, ProjectDefaults, ServiceAppConversations,
    ServiceProjects, ServiceTrustedApps, StartsWith, TrustedApps, TrustedAppsArea,
};
use nessa_gateway_work::issues::{
    Board, Held, IssueDoor, IssuesArea, LeadRefused as NoLead, Selected, Standstill, Trackers,
};
use nessa_gateway_work::mcp_apps::{AppCalls, McpAppsArea, ServiceAppCalls};
use nessa_gateway_work::mcp_servers::{McpServersArea, SignIns, StoredServers};
use nessa_gateway_work::records::RecordsArea;
use nessa_gateway_work::workflows::{ShownWorkflows, WorkflowsArea};
use nessa_issues::application::{IssuesService, SourceView};
use nessa_issues::domain::{Issue, IssueId, ProjectId, ThreadId};
use nessa_issues_wire::{ProbeRefused, TrackerRefused};
use nessa_product_values::shapes::WorkOwner;
use nessa_product_values::SharedRefusal;
use nessa_session_view::domain::{ConversationId, ConversationModelId};
use nessa_types::agents::AgentId;
use nessa_workflows::application::Workflows;

pub(super) struct Work {
    pub(super) routes: Routes,
    pub(super) transfers: Arc<HeldTransfers>,
    pub(super) follows: Arc<WorkFollows>,
}

pub(super) fn work(
    product: &ProductRouteState,
    vault: Arc<nessa_vault::application::Vault>,
    github: Option<Github>,
    workflows: Option<Arc<Workflows>>,
    definitions: Arc<DefinitionsArea>,
) -> Work {
    let door = Arc::new(OwnLibrary(WhoseLibrary::new(product.clone())));
    let artifacts = ArtifactsArea {
        door: door.clone(),
        artifacts: product
            .conversation
            .artifacts
            .clone()
            .map(|artifacts| Arc::new(ServiceArtifacts(artifacts)) as Arc<dyn Artifacts>),
    };
    let artifact_door = Arc::new(ToArtifacts(ArtifactAccess::over(product.clone())));
    let contents = ContentsArea {
        door: artifact_door.clone(),
        contents: product
            .conversation
            .artifacts
            .clone()
            .zip(product.conversation.service.clone())
            .map(|(artifacts, conversations)| {
                Arc::new(ServiceContents {
                    artifacts,
                    conversations,
                }) as Arc<dyn Contents>
            }),
        people: product.accounts.people.clone(),
    };
    let files = FilesArea {
        files: Arc::new(ToFiles(FileAccess::over(product.clone()))),
    };
    let kept_pages = KeptPagesArea {
        door: door.clone(),
        artifacts: product.conversation.artifacts.clone(),
    };
    let folders = FoldersArea {
        door,
        library: product
            .conversation
            .artifacts
            .clone()
            .map(|artifacts| Arc::new(ServiceLibrary(artifacts)) as Arc<dyn Library>),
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
        vault: Some(Arc::new(GithubVaultAccess(vault))),
        clock: product.clock.clone(),
    };
    let records = RecordsArea {
        apps: product.accounts.apps.clone(),
    };
    let issues_door = Arc::new(ToIssues(IssueAccess::over(product.clone())));
    let issues = IssuesArea {
        door: issues_door.clone(),
        trackers: Arc::new(ToTrackers(TrackerAccess::over(product.clone()))),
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
    let follows = Arc::new(WorkFollows {
        artifacts: product.conversation.artifacts.clone(),
        artifact_door,
        issues: product.issues.clone(),
        issues_door,
        records: product
            .accounts
            .apps
            .clone()
            .map(|apps| apps as Arc<dyn RecordsFollowDoor>),
        workflows: workflows
            .clone()
            .map(|workflows| Arc::new(ShownWorkflows(workflows)) as Arc<dyn WorkflowsView>),
    });
    let routes = folders
        .routes()
        .join(artifacts.routes())
        .join(kept_pages.routes())
        .join(contents.routes())
        .join(files.routes())
        .join(saved.routes())
        .join(app_calls.routes())
        .join(servers.routes())
        .join(github.routes())
        .join(records.routes())
        .join(issues.routes())
        .join(apps.routes())
        .join(trusted.routes())
        .join(WorkflowsArea { workflows }.routes())
        .join(definitions.routes());
    Work {
        routes,
        transfers: Arc::new(transfers),
        follows,
    }
}

struct DefaultAgent(ProductRouteState);

impl ProjectDefaults for DefaultAgent {
    fn now(&self) -> Option<StartsWith> {
        let listing = self.0.agents.listed().ok()?;
        let listed = listing
            .items
            .iter()
            .find(|entry| entry.agent == listing.default_agent)?;
        let model = std::iter::once(&listed.default_model)
            .chain(listed.models.iter().map(|model| &model.model_id))
            .find(|id| listed.models.iter().any(|model| &model.model_id == *id))?;
        let agent = AgentId::parse(&listed.agent)?;
        if !self.0.agents.knows(agent) {
            return None;
        }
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

struct ToFiles(FileAccess);

#[async_trait]
impl HeldFiles for ToFiles {
    async fn range(&self, caller: &Caller, asked: AskedRange) -> Result<Vec<u8>, NoRange> {
        let AskedRange {
            held_by,
            file,
            offset,
            max_bytes,
        } = asked;
        match held_by {
            HeldBy::Chat(chat) => {
                self.0
                    .of_a_chat(caller, &chat, &file, offset, max_bytes)
                    .await
            }
            HeldBy::Artifact(id) => {
                self.0
                    .of_an_artifact(caller, id, &file, offset, max_bytes)
                    .await
            }
        }
        .map_err(NoRange::told)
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
        issue: Option<&IssueId>,
    ) -> Result<ThreadId, NoLead> {
        let started = self.0.start_lead(caller, project, start, issue).await;
        started.map_err(|refused| NoLead {
            code: refused.code,
            may_have_started: refused.may_have_started,
        })
    }

    async fn abandon(&self, caller: &Caller, started: ThreadId) -> bool {
        self.0.abandon(caller, started).await
    }

    async fn unstopped(&self, caller: &Caller) -> Result<Held, IssueErrorCode> {
        self.0.unstopped(caller).await
    }

    async fn may_use_github(&self, caller: &Caller) -> bool {
        self.0.may_use_github(caller).await
    }
}

#[async_trait]
impl IssuesFollowDoor for ToIssues {
    fn requested_owner(
        &self,
        session: &AuthenticatedSession,
        named: Option<&(String, String)>,
    ) -> Option<Owner> {
        self.0.requested_owner(session, named)
    }

    fn board_access(
        &self,
        service: &IssuesService,
        session: &AuthenticatedSession,
        owner: &Owner,
        method: &'static str,
    ) -> Result<Option<IssueBoardAccess>, IssueFollowUnavailable> {
        self.0
            .board_access(service, session, owner, method)
            .map(|access| {
                access.map(|access| match access {
                    BoardAccess::Owner => IssueBoardAccess::Owner,
                    BoardAccess::Shared(action) => IssueBoardAccess::Shared(action),
                })
            })
            .map_err(|_| IssueFollowUnavailable)
    }

    async fn plugin_reads(&self, owner: &Owner, project: &ProjectId) -> Result<(), IssueErrorCode> {
        self.0.plugin_reads(owner, project).await
    }

    async fn project_allowed(
        &self,
        session: &AuthenticatedSession,
        follow_id: &str,
        owner: &Owner,
        access: IssueBoardAccess,
        project: &ProjectId,
    ) -> Result<bool, IssueErrorCode> {
        let access = match access {
            IssueBoardAccess::Owner => BoardAccess::Owner,
            IssueBoardAccess::Shared(action) => BoardAccess::Shared(action),
        };
        self.0
            .project_allowed(session, follow_id, owner, access, project)
            .await
    }

    async fn available_provider(
        &self,
        session: &AuthenticatedSession,
        follow_id: &str,
        project: &ProjectId,
        view: &SourceView,
    ) -> Result<Option<String>, ProviderNotKnown> {
        self.0
            .available_provider(session, follow_id, project, view)
            .await
            .map_err(|_| ProviderNotKnown)
    }

    async fn admit_method(
        &self,
        session: &AuthenticatedSession,
        method: &'static str,
    ) -> Result<bool, IssueFollowUnavailable> {
        self.0
            .admit_method(session, method)
            .await
            .map_err(|_| IssueFollowUnavailable)
    }
}

struct ToTrackers(TrackerAccess);

#[async_trait]
impl Trackers for ToTrackers {
    async fn on_offer(
        &self,
        caller: &Caller,
        project: &ProjectId,
        view: &SourceView,
    ) -> Option<String> {
        self.0.on_offer(caller, project, view).await
    }

    async fn select(
        &self,
        caller: &Caller,
        project: &str,
        provider: &str,
        version: u64,
    ) -> Result<Selected, TrackerRefused> {
        let selected = self.0.select(caller, project, provider, version).await?;
        Ok(Selected {
            project: selected.project,
            registration: selected.registration,
            standstill: Standstill {
                access: Box::new(selected.access),
                steady: selected.steady,
            },
        })
    }

    async fn release(
        &self,
        caller: &Caller,
        project: &ProjectId,
        version: u64,
    ) -> Result<Standstill, TrackerRefused> {
        let (access, steady) = self.0.release(caller, project, version).await?;
        Ok(Standstill {
            access: Box::new(access),
            steady,
        })
    }

    async fn sync(
        &self,
        caller: &Caller,
        params: &IssuesSyncSourceParams,
    ) -> Result<IssueSyncStatus, TrackerRefused> {
        self.0.sync(caller, params).await
    }

    async fn open_page(
        &self,
        caller: &Caller,
        board: &Board,
        issue: &Issue,
        slot: IssueSlotName,
    ) -> Result<IssuesOpenSlotResult, TrackerRefused> {
        let method = names::ISSUES_OPEN_SLOT;
        self.0
            .open_page(method, caller, &at(board), issue, slot)
            .await
    }

    async fn call_page(
        &self,
        caller: &Caller,
        board: &Board,
        params: IssuesCallSlotParams,
    ) -> Result<IssuesCallSlotResult, TrackerRefused> {
        let method = names::ISSUES_CALL_SLOT;
        self.0.call_page(method, caller, &at(board), params).await
    }

    fn end_page(&self, caller: &Caller, page: &str) {
        self.0.end_page(caller, page);
    }

    async fn probe(
        &self,
        caller: &Caller,
        params: IssueProvidersCheckParams,
    ) -> Result<(), ProbeRefused> {
        self.0.probe(caller, params).await
    }

    async fn close_issue(
        &self,
        caller: &Caller,
        params: IssueProvidersCloseIssueParams,
    ) -> Result<ProviderCloseOutcome, TrackerRefused> {
        self.0.close_issue(caller, params).await
    }
}
