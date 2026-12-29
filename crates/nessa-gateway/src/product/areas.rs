use std::sync::Arc;

use async_trait::async_trait;
use futures_util::future::BoxFuture;
use nessa_agent_domain::agent_execution::executions::{Initiation, Initiator};
use nessa_auth::application::ports::AccessError;
use nessa_auth::application::session::AuthenticatedSession;
use nessa_gateway_frame::{
    AdmittedAs, Allowed, AskAgain, Connected, End, Ends, Gate, How, NotAdmitted, Refusal, Routes,
    WayIn, Wire,
};
use nessa_product_values::{ErrorCode, SharedRefusal};

use nessa_protocol::protocol::{OutgoingMessage, RequestFrame};
use nessa_telemetry::Run;
use serde_json::Value;
use tracing::Instrument;

use super::admission::Admitted;
use super::app_session::AppCall;
use super::refusals::{nothing_done, on_the_wire};
use super::request_runs;
use super::session_journal::SocketJournal;
use super::socket::{
    admission_code, calling_identity, failure, failure_with_details, fits, success,
    valid_product_request,
};
use super::state::{note_limit, ProductRouteState};

mod methods {
    pub use nessa_contract_cloud::methods::*;
    pub use nessa_contract_desk::methods::*;
    pub use nessa_contract_machines::methods::*;
    pub use nessa_contract_people::methods::*;
    pub use nessa_contract_sessions::methods::*;
    pub use nessa_contract_work::methods::*;
}

macro_rules! answered_by_areas {
    ($($method:ident)*) => {
        macro_rules! answered_by_an_area {
            () => {
                $(crate::product::method_list::ProductMethod::$method)|*
            };
        }

        pub(super) fn none_set_up() -> Areas {
            WayIn::new(Routes::new()$(.not_set_up::<methods::$method>())*, SocketWire)
        }
    };
}

answered_by_areas! {
    GroupsList
    GroupsListMembers
    GroupsCreate
    GroupsRename
    GroupsMove
    GroupsDelete
    GroupsAddMember
    GroupsRemoveMember
    SessionsGet
    SessionsGetEarlier
    SessionsGetActiveTurn
    SessionsList
    SessionsListAll
    SessionsGetIdentity
    SessionsGetTranscript
    SessionsSearchTranscript
    AttachmentsRead
    SessionsCreate
    SessionsFork
    SessionsSetProfile
    SessionsSend
    SessionsSteer
    TurnsStop
    SessionsGetReceipt
    SessionsAddNote
    SessionsGetNote
    ReviewsAnswer
    QuestionsAnswer
    ReviewsCancel
    ReviewsRead
    QuestionsRead
    SessionsGetWebhookCursor
    SessionsResetWebhookCursor
    SessionsRemoveCompanion
    SessionsRename
    SessionsSetCompanion
    SessionsArchive
    SessionsUnarchive
    SessionsDelete
    GrantsSet
    GrantsRevoke
    GrantsList
    AgentProfilesList
    AgentProfilesSave
    AgentProfilesDelete
    AgentProfilesAddConnector
    AgentProfilesRemoveConnector
    ConnectorsList
    ConnectorsCreate
    ConnectorsDelete
    ConnectorsAuthorize
    ConnectorsRevoke
    GithubAppGet
    GithubAppRegister
    PermissionRulesList
    PermissionRulesRevoke
    SessionsSetApprovalMode
    SessionsSetModel
    SessionsSetAgent
    SessionsStartFresh
    SessionsResetSandbox
    SessionsReorderTurns
    TurnsRemove
    SessionsClose
    SessionsListDecisions
    DecisionsSetAutoPick
    DecisionsExplain
    DecisionsListSettled
    DecisionsGetOverview
    DecisionsGetHelper
    DecisionsSetHelper
    DecisionsGetHelperQueue
    DecisionsShowAnyway
    DecisionsDeleteHelperNote
    ProjectsListRules
    ProjectsChangeRule
    ProjectsCreate
    ProjectsList
    ProjectsGetIcon
    ProjectsSetCoordinator
    ProjectsSetDefaults
    ProjectsSetHome
    ProjectsPackFolder
    ProjectsReadFolderPack
    ProjectsWriteFolderPack
    ChangesList
    ChangesReadFile
    ProjectFilesList
    ProjectFilesSearch
    ProjectFilesRead
    ProjectFilesGetBranch
    ProjectsListBranches
    ChangesGetGuide
    PullGuidesGet
    ChangesSetGuide
    AttachmentsBeginUpload
    AttachmentsWriteUpload
    ReplyStylesGet
    ReplyStylesSet
    StepAgentsGet
    StepAgentsSet
    VoiceGetStatus
    VoiceSetKey
    VoiceDeleteKey
    VoiceStartCall
    VoiceCallTool
    VoiceRenewCall
    VoiceEndCall
    FoldersList
    FoldersCreate
    FoldersRename
    FoldersMove
    FoldersDelete
    GithubGetStatus
    GithubSetLiveEvents
    GithubConnect
    GithubCancelConnect
    GithubDisconnect
    GithubListRepositories
    GithubGetFeed
    GithubListIssues
    GithubGetDescription
    GithubGetPull
    GithubListPullFiles
    GithubMergePull
    GithubCreateIssue
    GithubListComments
    GithubAddComment
    GithubAddReaction
    GithubRemoveReaction
    McpServersList
    McpServersSave
    McpServersDelete
    McpServersCheck
    McpServersAuthorize
    McpServersRevoke
    OwnersList
    OwnersListPeople
    OwnersSet
    PeopleRename
    OrganizationGetMembershipSource
    InvitesCreate
    InvitesList
    InvitesRevoke
    PeopleRemove
    PeopleRestore
    PeopleSetRole
    GatewaySetAutoContinue
    PreviewsOpen
    LocalPagesRequest
    LocalPagesRead
    WindowPublishBrowserPages
    BrowserPagesList
    GatewayGetHealth
    WindowShow
    BookmarksList
    BookmarksChange
    WindowPublish
    WindowAnswer
    WindowArrange
    WindowClosePane
    WindowGet
    GatewayGetReach
    GatewayGetActivity
    GatewayDrain
    GatewayReopen
    TerminalsOpen
    TerminalsList
    TerminalsAttach
    TerminalsFocus
    TerminalsFit
    TerminalsDetach
    TerminalsWrite
    TerminalsGetHistory
    TerminalsGetText
    TerminalsClose
    TerminalsRename
    TerminalsGetResumeSettings
    TerminalsSetResumeSettings
    TerminalsDeleteSaved
    EnterpriseGet
    EnterpriseLeave
    EnterpriseGetInvite
    EnterpriseGetWaitingInvite
    EnterpriseJoin
    EnterpriseRenewLink
    EnterpriseListInvites
    EnterpriseListAdmins
    EnterprisePrepareChange
    EnterpriseCreateInvite
    EnterpriseRevokeInvite
    EnterpriseRemoveOrganization
    EnterpriseSetPolicy
    EnterpriseSetIdentity
    EnterpriseSetAdmins
    EnterpriseRenamePerson
    EnterpriseSuspendPerson
    EnterpriseRemovePerson
    EnterpriseRestorePerson
    EnterpriseListPeople
    EnterpriseSearchPeople
    EnterpriseListTeams
    OrganizationGetPolicy
    OrganizationSetPolicy
    OrganizationListKeys
    OrganizationAttestGateway
    OrganizationAttestGuest
    ShareOffersCreate
    ShareOffersRevoke
    ShareOffersList
    OrganizationLink
    OrganizationUnlink
    OrganizationGetLink
    OrganizationProveGateway
    GuestsGetKey
    GuestsDial
    GuestsHangUp
    GuestsRefresh
    VisitorsAttest
    VisitorsListOffers
    CredentialsIssue
    CredentialsIssueForWindow
    CredentialsList
    CredentialsRevoke
    CredentialsCreateLoginCode
    SharesSet
    SharesRevoke
    SharesList
    SharesListReceived
    SharesListSessions
    SharesGetCandidates
    LinkedFoldersAdd
    LinkedFoldersRemove
    LinkedFoldersList
    FolderAsksAnswer
    FolderGrantsSet
    FolderGrantsRevoke
    FolderGrantsList
    BoatGetStatus
    BoatConnect
    BoatSignIn
    BoatCancelSignIn
    BoatDisconnect
    Agent37GetStatus
    Agent37Connect
    Agent37Disconnect
    BoxesGetProvider
    BoxesSetProvider
    AwsSetupListProfiles
    AwsSetupBegin
    AwsSetupGet
    AwsSetupPlan
    AwsSetupGoBack
    AwsSetupApprove
    AwsSetupDelete
    AwsSetupRetry
    AwsSetupClose
    AwsSetupGetGateway
    AwsSetupGetTemplate
    AwsSignInBegin
    AwsSignInRenew
    AwsSignInGet
    AwsSignInAnswer
    AwsSignInCancel
    ComputeAccountsList
    ComputeAccountsConnect
    ComputeAccountsDisconnect
    ComputeOffersList
    ComputePricesList
    ComputeGroupsList
    ComputeGroupsGet
    ComputeGroupsListAddresses
    ComputeGroupsStart
    ComputeGroupsStop
    ComputeGroupsRunScript
    ComputeJobsStart
    ComputeJobsGet
    ComputeJobsStop
    SimulatorsList
    SimulatorsGetScreen
    SimulatorsGetPicture
    SimulatorsWatch
    SimulatorsStart
    SimulatorsStop
    SimulatorsTap
    SimulatorsDrag
    SimulatorsType
    SimulatorsPress
    SimulatorsInstall
    SimulatorsCancelInstall
    RecordsList
    RecordsGet
    RecordsSet
    RecordsDelete
    WorkflowsList
    WorkflowsGet
    WorkflowsSave
    WorkflowsDelete
    WorkflowsRunScript
    WorkflowRunsList
    WorkflowRunsGet
    WorkflowRunsGetStep
    WorkflowRunsStart
    WorkflowRunsAnswer
    WorkflowRunsStop
    WorkflowRunsRetry
    ArtifactsCreate
    McpAppsCallTool
    McpAppsGetResource
    McpAppsSendMessage
    McpAppsSetModelContext
    McpAppsRelease
    ArtifactsRead
    ArtifactsGet
    ArtifactsListVersions
    ArtifactsListComments
    ArtifactsListReplies
    ArtifactsAddComment
    ArtifactsAddReply
    ArtifactsResolveComment
    ArtifactsAddVersion
    ArtifactsList
    ArtifactsMarkOpened
    ArtifactsListSessions
    ArtifactsCreateBlank
    ArtifactsRename
    ArtifactsMove
    ArtifactsDelete
    ArtifactsLinkSession
    ArtifactsUnlinkSession
    IssuesCreate
    IssuesList
    IssuesGet
    IssuesGetText
    IssuesListChildren
    IssuesGetGithub
    IssuesUpdate
    IssuesSetStatus
    IssuesSetLead
    IssuesSetHelper
    IssuesAddComment
    IssuesSetExternalLink
    IssuesGetSource
    IssuesSetSource
    IssuesSyncSource
    IssuesOpenSlot
    IssuesCallSlot
    IssuesCloseSlot
    IssueProvidersCheck
    IssueProvidersCloseIssue
    PluginsListTrusted
    PluginsRevokeTrust
    PluginsCreateStarter
    PluginsReview
    PluginsInstall
    PluginsUpdate
    PluginsList
    PluginsGetPackage
    PluginsListCatalog
    PluginsGetCatalogPackage
    PluginsUninstall
    PluginsSetVersionApproved
    PluginsSetSourceBlocked
    PluginsSetPinned
    PluginsGetPermissions
    PluginsSetPermission
    PluginsIssueCredential
    PluginsRevokeCredentials
    PluginsStopSessions
    PluginsBeginTransfer
    PluginsWriteTransfer
    PluginsReadTransfer
    MachinesGetOverview
    MachineFoldersListPlaces MachineFoldersList MachineFoldersSearch MachineFoldersCreate
    RemoteGatewaysList
    RemoteGatewaysAdd
    RemoteGatewaysRemove
    RemoteGatewaysGetCredential
    BoxesList
    BoxesCreate
    BoxesEnsure
    BoxesWake
    BoxesSleep
    BoxesRename
    BoxesDelete
    BoxesRemove
    PhoneAlertsSet
    PhoneAlertsRemove
    PairingsCreate
    PairingsList
    PairingsGet
    PairingsApprove
    PairingsDeny
    PairingsCancel
    PairingsSetLinking
    PairingsSetTunnel
    PairingsGetTunnel
    PairingsGetAccountDevices
    PairingsSetAccountDevices
    PhonesGetEndpoint
    PhonesAuthorize
    PhonesGetAuthorization
    PeerGatewaysAdd
    PeerGatewaysList
    PeerGatewaysRemove
    PeerGatewaysSetRelay
    PeerGatewaysSetCopied
    VaultGetStatus
    VaultCreate
    VaultUnlock
    VaultSetPassphrase
    VaultCreateRecoveryCode
    VaultConfirmRecoveryCode
    VaultUnlockWithRecoveryCode
    VaultLock
    SecretsList
    SecretsSet
    SecretsLend
    SecretsDelete
    BudgetsList
    BudgetsSet
    BudgetsDelete
    UsageListModelRequests
    UsageGetSummary
    ModelKeysList
    ModelKeysSet
    ModelKeysDelete
    AgentsList
    AgentsListDetails
    AgentsListRuntimes
    AgentsCheckRuntimes
    AgentsUpdateRuntimes
    AgentsSetExecutablePath
    AgentsSetEnabled
    AgentsSetNativeHooks
    AgentsSetLaunchSource
    AgentsApplyLaunchSources
    AgentAccountsList
    AgentAccountsAdd
    AgentAccountsRename
    AgentAccountsSetDefault
    AgentAccountsSetKey
    AgentAccountsDelete
    AgentAccountsGetSignInCommand
    AwayKeysList
    AwayKeysSet
    AwayKeysDelete
    AwayKeysLend
    CloudGetStatus
    CloudSignIn
    CloudCancelSignIn
    CloudDisconnect
    WebhooksList
    WebhooksCreate
    WebhooksSetSigningSecret
    WebhooksRevoke
    WebhooksListDeadLetters
    WebhooksRemoveDeadLetter
    DocsJoin
    DocsKeep
    DocsGetPersonKey
    DocsGetPart
    DocsChange
    DocsSetPresence
    DocsSaveVersion
    DocsLeave
    PagesList
    PagesFindByArtifact
    PagesGet
    PagesListReleases
    PagesListSaves
    PagesListVisits
    PagesPublish
    PagesRestoreRelease
    PagesRestoreSave
    PagesSetAccess
    PagesReplaceLink
    PagesSetOptions
    PagesSetLive
    PagesSetServerUnlock
    PagesUnpublish
    PagesDelete
    PagesInvite
    PagesSetRole
    PagesRemovePerson
    PagesPublishDraft
    PagesCloseDraft
    PagesListPeople
    PagesCopy
    PagesCreateArtifact
    PagesGetStanding
    CopiesGetStatus
    CopiesSet
    CopiesSetArtifact
    CopiesListComputers
    CopiesList
    CopiesFind
    CopiesRead
    AccountKeyGetStatus
    AccountKeyCreate
    AccountKeyRequestApproval
    AccountKeyConfirmRequest
    AccountKeyCancelRequest
    AccountKeyListApprovals
    AccountKeyApprove
    AccountKeyDeny
    AccountKeyRecover
    AccountKeyRecoverWithNessa
    AccountKeyStartOver
    AccountKeyListDevices
    AccountKeyRemoveDevice
    AccountKeySignOutDevice
    AccountKeyReplaceCode
    AccountKeyAcceptReplaced
    AccountKeySetServerAccess
    AccountKeySetNessaHelp
    AccountKeyListUnlocks
    CloudGetUsage
    SessionCopiesGet
    SessionCopiesAdd
    SessionCopiesOpen
    SessionCopiesClose
    SessionCopiesPack
    SessionCopiesDelete
    FolderCallsTake
    FolderCallsAnswer
    SessionPlacesList
    SessionPlacesMove
    HandoversList
    HandoversListAsks
    HandoversStart
    HandoversAccept
    HandoversDecline
    HandoversEnd
}

pub(super) use answered_by_an_area;

pub(super) type Areas = WayIn<SocketWire>;

#[cfg(test)]
pub(super) fn only(routes: Routes) -> Areas {
    WayIn::new(routes, SocketWire)
}

pub(super) fn set_up(areas: &Areas, routes: Routes) -> Areas {
    WayIn::new(areas.routes().clone().set_up(routes), SocketWire)
}

pub(super) async fn answer(
    state: &ProductRouteState,
    connected: Connected,
    admitted: Admitted,
    journal: Option<Arc<SocketJournal>>,
    run: Run,
) -> OutgoingMessage {
    let (request, place) = admitted.into_parts();
    let frame = request.into_frame();
    let gate = SocketGate::of(state, &frame);
    let ends = Arc::new(RunEnds {
        run: run.clone(),
        journaled: journal.map_or(Journaled::Nowhere, Journaled::Socket),
    });
    let RequestFrame {
        id, method, params, ..
    } = frame;
    let areas = &state.areas;
    let Some(request) = areas.request(&method, id.clone(), params, connected, ends) else {
        return nothing_done(&id, "not_supported");
    };
    request_runs::carried(&run, areas.answer(request.holding(place), &gate)).await
}

pub(super) async fn answer_in_a_lane(
    state: &ProductRouteState,
    connected: AuthenticatedSession,
    frame: RequestFrame,
    gate: &dyn Gate,
    client: Option<&str>,
    asks: Arc<dyn AskAgain>,
    journaled: Journaled,
) -> OutgoingMessage {
    let run = request_runs::begin(&state.runs, &frame);
    let ends = Arc::new(RunEnds {
        run: run.clone(),
        journaled,
    });
    let RequestFrame {
        id, method, params, ..
    } = frame;
    let connected = state
        .connection_work
        .connected(&connected, None, client, asks);
    let areas = &state.areas;
    let Some(request) = areas.request(&method, id.clone(), params, connected, ends) else {
        return nothing_done(&id, "not_supported");
    };
    match areas.admit(state.admission.lanes(), request) {
        Ok(admitted) => request_runs::carried(&run, areas.answer(admitted, gate)).await,
        Err(busy) => busy,
    }
}

pub(super) fn frame_of(method: &str, id: &str, params: &Value) -> RequestFrame {
    RequestFrame {
        kind: "req".to_owned(),
        id: id.to_owned(),
        method: method.to_owned(),
        params: params.clone(),
    }
}

pub(super) enum Journaled {
    Nowhere,
    Socket(Arc<SocketJournal>),
    App(Arc<AppCall>),
}

impl Journaled {
    fn refused(&self, end: &End, code: &str) {
        match self {
            Self::Nowhere => {}
            Self::Socket(journal) if code == "not_allowed" => {
                journal.denied(&end.session, end.method, None);
            }
            Self::Socket(_) => {}
            Self::App(call) => call.refused(end.method, code),
        }
    }
}

pub(super) struct SocketWire;

impl Wire for SocketWire {
    type Message = OutgoingMessage;

    fn answer(&self, frame: &str, answer: &Value) -> Option<OutgoingMessage> {
        let message = success(frame, answer);
        if !fits(&message) {
            note_limit("product.max_payload_bytes");
            return None;
        }
        Some(message)
    }

    fn refusal(&self, frame: &str, refusal: Refusal) -> OutgoingMessage {
        let refused = match refusal.details {
            Some(details) => failure_with_details(frame, refusal.code, details),
            None => failure(frame, refusal.code),
        };
        match refused {
            OutgoingMessage::Response(refused) => {
                OutgoingMessage::Response(refused.applied(on_the_wire(refusal.happened)))
            }
            other => other,
        }
    }
}

struct AsTheyStandNow(ProductRouteState);

#[async_trait]
impl AskAgain for AsTheyStandNow {
    async fn may_call(
        &self,
        session: &AuthenticatedSession,
        method: &'static str,
    ) -> Result<bool, AccessError> {
        match super::socket::admit_now(&self.0, session, method).await {
            Ok(_) => Ok(true),
            Err("busy") => Err(AccessError::Unavailable),
            Err(_) => Ok(false),
        }
    }

    async fn may_reach(&self, _: &'static str, _: &str) -> Result<bool, AccessError> {
        Err(AccessError::Denied)
    }
}

pub(super) fn standing_of(state: &ProductRouteState) -> Arc<dyn AskAgain> {
    Arc::new(AsTheyStandNow(state.clone()))
}

pub(super) struct SocketGate<'a> {
    state: &'a ProductRouteState,
    well_formed: bool,
}

impl<'a> SocketGate<'a> {
    pub(super) fn of(state: &'a ProductRouteState, frame: &RequestFrame) -> Self {
        Self {
            state,
            well_formed: valid_product_request(frame),
        }
    }
}

#[async_trait]
impl Gate for SocketGate<'_> {
    async fn admit(
        &self,
        connected: &AuthenticatedSession,
        method: &'static str,
        frame: &str,
        params: &Value,
    ) -> Result<Allowed, NotAdmitted> {
        let refused = |code| NotAdmitted { code };
        let (session, _) = calling_identity(self.state, connected, method)
            .await
            .map_err(|error| refused(admission_code(error)))?;
        if !self.well_formed {
            return Err(refused("invalid_request"));
        }
        let asked = frame_of(method, frame, params);
        let initiation = super::read_access::admit_request(self.state, &session, &asked)
            .await
            .map_err(refused)?;
        super::second_right::admit(self.state, &session, method, params)
            .await
            .map_err(refused)?;
        let admitted_as = match admitted_as(&initiation) {
            Some(AdmittedAs::Owner) if super::socket::is_visitor(&session) => AdmittedAs::Visitor {
                person: session.context().principal_id().clone(),
            },
            admitted_as => admitted_as.ok_or(refused("not_allowed"))?,
        };
        Ok(Allowed {
            admitted_as,
            session,
        })
    }
}

pub(super) fn admitted_as(initiation: &Initiation) -> Option<AdmittedAs> {
    match initiation.initiator() {
        Initiator::Owner => Some(AdmittedAs::Owner),
        Initiator::Grant(grant) => Some(AdmittedAs::Grant {
            receiver: grant.grant().to_owned(),
            policy_revision: grant.policy_revision(),
        }),
        Initiator::Shared(shared) => Some(AdmittedAs::Share {
            person: shared.person().to_owned(),
        }),
        Initiator::Agent(_) => None,
    }
}

struct RunEnds {
    run: Run,
    journaled: Journaled,
}

impl Ends for RunEnds {
    fn ended(&self, end: &End) {
        self.record(end, "a request ended");
        match &end.how {
            How::Answered | How::CallerLeft => {}
            How::Refused(code) => self.refused(end, code),
            How::LaneFull { limit_id } => {
                note_limit(limit_id);
                self.refused(end, SharedRefusal::Busy.code());
            }
            How::Broke => request_runs::broke(&self.run, end.method, "broke"),
            How::DeadlinePassed => {
                request_runs::broke(&self.run, end.method, "deadline_passed");
            }
        }
    }

    fn ended_late(&self, end: &End) {
        self.record(end, "a request's work ended after its answer");
    }

    fn carry(&self, work: BoxFuture<'static, ()>) -> BoxFuture<'static, ()> {
        Box::pin(self.run.carry(work.in_current_span()))
    }
}

impl RunEnds {
    fn record(&self, end: &End, message: &'static str) {
        macro_rules! record_at {
            ($level:ident) => {
                tracing::$level!(
                    run = %self.run.id(),
                    method = end.method,
                    principal = end.session.context().principal_id().as_str(),
                    how = ?end.how,
                    happened = ?end.happened,
                    took_ms = end.took.as_millis() as u64,
                    "{message}"
                )
            };
        }
        match end.how {
            How::Answered => record_at!(debug),
            _ => record_at!(info),
        }
    }

    fn refused(&self, end: &End, code: &str) {
        super::conversation::trace_refused(end.method, code);
        request_runs::told(&self.run, end.method, code);
        self.journaled.refused(end, code);
    }
}

#[cfg(test)]
#[path = "../../tests/product/areas.rs"]
pub(super) mod tests;
