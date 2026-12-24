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
    admission_code, current_identity, failure, failure_with_details, fits, success,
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
    GroupList
    GroupMembers
    GroupCreate
    GroupRename
    GroupMove
    GroupDelete
    GroupAddMember
    GroupRemoveMember
    ConversationRead
    ConversationReadEarlier
    ConversationPeek
    ConversationList
    ConversationObserve
    ConversationWhoami
    ConversationReadTranscript
    ConversationSearchTranscript
    ConversationReadAttachment
    ConversationCreate
    ConversationFork
    ConversationSetProfile
    ConversationSend
    ConversationSteer
    ConversationStop
    ConversationReceipt
    ConversationMessage
    ConversationMessageStatus
    ConversationAnswer
    ConversationAnswerQuestion
    ConversationCancel
    ConversationPermissionReview
    ConversationQuestionReview
    ConversationWebhookCursor
    ConversationWebhookReset
    ConversationRename
    ConversationArchive
    ConversationUnarchive
    ConversationDelete
    ConversationShare
    ConversationUnshare
    ConversationShares
    ProfileList
    ProfileSave
    ProfileRemove
    ProfileAttachConnector
    ProfileDetachConnector
    ConnectorList
    ConnectorCreate
    ConnectorRemove
    ConnectorAuthorize
    ConnectorRevoke
    GithubAppRead
    GithubAppRegister
    ConversationPermissionRules
    ConversationRevokePermissionRule
    ConversationSetApprovalMode
    ConversationSetModel
    ConversationSwitchAgent
    ConversationStartFresh
    ConversationResetSandbox
    ConversationReorder
    ConversationRemove
    ConversationClose
    ConversationDecisions
    ConversationPauseAutoPick
    DecisionExplain
    DecisionLog
    DecisionOverview
    DecisionHelperSettings
    DecisionSetHelper
    DecisionHelperQueue
    DecisionShowAnyway
    DecisionForgetNote
    ProjectRules
    RuleChange
    ChannelCreate
    ChannelList
    ChannelIcon
    ChannelSetCoordinator
    ChannelSetDefaults
    ChannelSetHome
    ChannelFolderPack
    ChannelFolderRead
    ChannelFolderSeed
    ChangesRead
    ChangesFile
    ChangesGuideRead
    ChangesGuideSet
    AttachmentBegin
    AttachmentWrite
    ReplyStyleRead
    ReplyStyleSet
    VoiceStatus
    VoiceSaveKey
    VoiceForgetKey
    VoiceStartCall
    VoiceRead
    VoiceRenewCall
    VoiceEndCall
    FolderList
    FolderCreate
    FolderRename
    FolderMove
    FolderDelete
    GithubStatus
    GithubLiveEvents
    GithubConnect
    GithubCancel
    GithubDisconnect
    GithubRepositories
    GithubFeed
    GithubComments
    GithubAddComment
    GithubReactComment
    GithubUnreactComment
    McpServersList
    McpServersSave
    McpServersRemove
    McpServersInspect
    McpServersAuthorize
    McpServersRevoke
    OwnerChoices
    OwnerPeople
    OwnerTransfer
    PersonRename
    PersonMembership
    PersonInvite
    PersonInvites
    PersonWithdrawInvite
    PersonRemove
    PersonRestore
    PersonSetRole
    ConversationSetUsageLimitAutoContinue
    PreviewOpen
    ServerHealth
    ReferenceOpen
    WorkspacePublish
    WorkspaceAnswer
    WorkspaceArrange
    WorkspaceClosePane
    WorkspaceRead
    ServerReach
    ServerActivity
    ServerDrain
    ServerReopen
    TerminalOpen
    TerminalList
    TerminalAttach
    TerminalFocus
    TerminalFit
    TerminalDetach
    TerminalInput
    TerminalHistory
    TerminalRead
    TerminalClose
    TerminalRename
    TerminalResumeSettings
    TerminalSetResumeSettings
    TerminalForgetSaved
    EnterpriseStatus
    EnterpriseLeave
    EnterpriseInspectInvite
    EnterpriseJoin
    EnterpriseRepin
    EnterpriseInvites
    EnterprisePrepareAdmin
    EnterpriseInvite
    EnterpriseWithdrawInvite
    EnterpriseRemoveOrg
    EnterpriseSetPolicy
    EnterpriseSetIdentity
    EnterpriseAdminsSet
    EnterprisePersonRename
    EnterprisePersonSuspend
    EnterprisePersonRemove
    EnterprisePersonRestore
    EnterprisePeople
    DirectorySearch
    DirectoryTeams
    OrgPolicyGet
    OrgPolicySet
    OrgKeys
    OrgAttestGateway
    OrgAttestSession
    ShareOffer
    ShareOfferRevoke
    ShareOffers
    OrgLink
    OrgUnlink
    OrgLinkStatus
    OrgGatewayProof
    GuestKey
    GuestDial
    GuestHangUp
    GuestRefresh
    VisitorStatement
    CredentialIssue
    CredentialIssueWindow
    CredentialList
    CredentialRevoke
    BrowserLoginCode
    ShareGrant
    ShareRevoke
    ShareList
    ShareReceived
    ShareChats
    ShareCandidates
    DirectoryShare
    DirectoryRevoke
    DirectoryGrants
    BoatStatus
    BoatSave
    BoatSignIn
    BoatCancelSignIn
    BoatDisconnect
    Agent37Status
    Agent37Save
    Agent37Disconnect
    CloudRead
    CloudChoose
    CloudAwsProfiles
    CloudAwsBegin
    CloudAwsRead
    CloudAwsPlan
    CloudAwsBack
    CloudAwsApprove
    CloudAwsRemove
    CloudAwsAgain
    CloudAwsClose
    CloudAwsGateway
    ComputeAccounts
    ComputeConnect
    ComputeDisconnect
    ComputeOffers
    ComputePrices
    ComputeGroups
    ComputeGroup
    ComputeAddresses
    ComputeStart
    ComputeStop
    ComputeRun
    ComputeStartJob
    ComputeReadJob
    ComputeStopJob
    RecordList
    RecordRead
    RecordWrite
    RecordDelete
    ArtifactSave
    McpCallTool
    McpReadResource
    McpSendMessage
    McpUpdateModelContext
    McpReleaseApp
    ArtifactRead
    ArtifactGet
    ArtifactVersions
    ArtifactComments
    ArtifactReplies
    ArtifactComment
    ArtifactReply
    ArtifactResolve
    ArtifactRevise
    ArtifactLibrary
    ArtifactOpened
    ArtifactChats
    ArtifactCreate
    ArtifactRename
    ArtifactMove
    ArtifactDelete
    ArtifactLink
    ArtifactUnlink
    IssueCreate
    IssueList
    IssueRead
    IssueReadText
    IssueChildren
    IssueReadGithub
    IssueUpdate
    IssueSetStatus
    IssueHandOff
    IssueSetHelper
    IssueComment
    IssueLinkExternal
    IssueReadSource
    IssueSetSource
    IssueSync
    IssueSlot
    IssueSlotCall
    IssueSlotClose
    ProvidersProbe
    ProvidersCloseIssue
    AppsTrusted
    AppsUntrust
    AppsStarter
    AppsReview
    AppsInstall
    AppsUpdate
    AppsInstalled
    AppsRead
    AppsCatalogue
    AppsCatalogueRead
    AppsUninstall
    AppsApproveVersion
    AppsBlockSource
    AppsSetMounted
    AppsPermissions
    AppsSetPermission
    AppsIssueCredential
    AppsRevokeCredentials
    AppsStop
    AppsTransferBegin
    AppsTransferWrite
    AppsTransferRead
    DevicesList
    RemoteList
    RemoteAdd
    RemoteRemove
    RemoteCredential
    CloudBoxesList
    CloudBoxesCreate
    CloudBoxesEnsure
    CloudBoxesWake
    CloudBoxesSleep
    CloudBoxesRename
    CloudBoxesDelete
    CloudBoxesRemove
    PairingCreate
    PairingPending
    PairingStatus
    PairingApprove
    PairingDeny
    PairingCancel
    PairingSetLinking
    PairingSetTunnel
    PairingTunnel
    PhoneEndpoint
    PhoneAuthorize
    PhoneStatus
    PeerEnroll
    PeerList
    PeerForget
    PeerRelay
    PeerFollow
    VaultStatus
    VaultSetup
    VaultUnlock
    VaultChangePassphrase
    VaultMakeRecoveryCode
    VaultConfirmRecoveryCode
    VaultUnlockWithRecoveryCode
    VaultLock
    BudgetList
    BudgetSet
    BudgetRemove
    ModelUsageList
    UsageSummary
    ModelAccountGet
    ModelAccountSetKey
    ModelAccountClearKey
    AgentsList
    AgentsDescribe
    AgentsRuntimeStatus
    AgentsRecheckRuntimes
    AgentsSetExecutablePath
    AgentsSetEnabled
    AgentsSetNativeHooks
    AgentsSetLaunchSource
    AgentsApplyLaunchSources
    AgentAccountList
    AgentAccountAdd
    AgentAccountRename
    AgentAccountSetDefault
    AgentAccountSetKey
    AgentAccountRemove
    AgentAccountSignInCommand
    AwayKeyList
    AwayKeySave
    AwayKeyForget
    AwayKeyLend
    NessaCloudStatus
    NessaCloudSignIn
    NessaCloudCancelSignIn
    NessaCloudDisconnect
    NessaCloudHooksList
    NessaCloudHooksCreate
    NessaCloudHooksSetSigningSecret
    NessaCloudHooksRevoke
    NessaCloudHooksDeadLetters
    NessaCloudHooksDismissDeadLetter
    DocJoin
    DocKeep
    DocPersonKey
    DocPart
    DocChange
    DocPresence
    DocDone
    DocLeave
    PageList
    PageFind
    PageRead
    PageReleases
    PageSaves
    PageVisits
    PagePublish
    PageRestore
    PageRestoreSave
    PageSetAccess
    PageReplaceLink
    PageSetOptions
    PageSetLive
    PageSetServerUnlock
    PageTakeDown
    PageDelete
    PageInvite
    PageSetRole
    PageRemovePerson
    PagePublishDraft
    PageCloseDraft
    PagePeople
    PageCopy
    PageCheckOut
    PageStanding
    CopiesStatus
    CopiesSet
    CopiesSetArtifact
    CopiesComputers
    CopiesList
    CopiesFind
    CopiesRead
    AccountKeyStatus
    AccountKeyCreate
    AccountKeyRequestApproval
    AccountKeyConfirmRequest
    AccountKeyCancelRequest
    AccountKeyApprovals
    AccountKeyApprove
    AccountKeyDeny
    AccountKeyRecover
    AccountKeyDevices
    AccountKeyRemoveDevice
    AccountKeySignOutDevice
    AccountKeyReplaceCode
    AccountKeyAcceptReplaced
    AccountKeySetServerAccess
    AccountKeyUnlocks
    NessaCloudUsage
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
    let gate = SocketGate {
        state,
        well_formed: valid_product_request(&frame),
    };
    let ends = Arc::new(RunEnds {
        run: run.clone(),
        journaled: journal.map_or(Journaled::Nowhere, Journaled::Socket),
    });
    let RequestFrame {
        id, method, params, ..
    } = frame;
    let areas = &state.areas;
    let Some(request) = areas.request(&method, id.clone(), params, connected, ends) else {
        return nothing_done(&id, "unknown_method");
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
        return nothing_done(&id, "unknown_method");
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
            Self::Socket(journal) if code == "forbidden" => {
                journal.denied(&end.session, end.method);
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
    async fn may_call(&self, session: &AuthenticatedSession, method: &'static str) -> bool {
        super::socket::admit_now(&self.0, session, method)
            .await
            .is_ok()
    }

    async fn may_reach(&self, _: &'static str, _: &str) -> Result<bool, AccessError> {
        Err(AccessError::Denied)
    }
}

pub(super) fn standing_of(state: &ProductRouteState) -> Arc<dyn AskAgain> {
    Arc::new(AsTheyStandNow(state.clone()))
}

struct SocketGate<'a> {
    state: &'a ProductRouteState,
    well_formed: bool,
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
        let (session, _) = current_identity(self.state, connected)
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
        Ok(Allowed {
            admitted_as: admitted_as(&initiation).ok_or(refused("forbidden"))?,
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
