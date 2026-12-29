use nessa_product_values::{Method, ProductLane, TimeLimit};

pub const PRODUCT_READY_METHODS: &[&str] = &[
    "credentials.issue",
    "credentials.issueForWindow",
    "credentials.list",
    "credentials.revoke",
    "groups.list",
    "groups.listMembers",
    "groups.create",
    "people.rename",
    "organization.getMembershipSource",
    "invites.create",
    "invites.list",
    "invites.revoke",
    "people.remove",
    "people.restore",
    "people.setRole",
    "groups.rename",
    "groups.move",
    "groups.delete",
    "groups.addMember",
    "groups.removeMember",
    "credentials.createLoginCode",
    "grants.follow",
    "grants.set",
    "grants.revoke",
    "grants.list",
    "linkedFolders.add",
    "linkedFolders.remove",
    "linkedFolders.list",
    "folderAsks.answer",
    "folderGrants.set",
    "folderGrants.revoke",
    "folderGrants.list",
    "owners.set",
    "owners.list",
    "owners.listPeople",
    "shares.set",
    "shares.revoke",
    "shares.list",
    "shares.listReceived",
    "shares.listSessions",
    "shares.getCandidates",
    "organization.listKeys",
    "organization.attestGateway",
    "organization.attestGuest",
    "shareOffers.create",
    "shareOffers.revoke",
    "shareOffers.list",
    "organization.link",
    "organization.proveGateway",
    "organization.unlink",
    "enterprise.get",
    "enterprise.leave",
    "enterprise.getInvite",
    "enterprise.getWaitingInvite",
    "enterprise.join",
    "enterprise.renewLink",
    "enterprise.listInvites",
    "enterprise.listAdmins",
    "enterprise.prepareChange",
    "enterprise.createInvite",
    "enterprise.revokeInvite",
    "enterprise.removeOrganization",
    "enterprise.setPolicy",
    "enterprise.setIdentity",
    "enterprise.setAdmins",
    "enterprise.renamePerson",
    "enterprise.suspendPerson",
    "enterprise.removePerson",
    "enterprise.restorePerson",
    "enterprise.listPeople",
    "organization.getPolicy",
    "organization.setPolicy",
    "enterprise.searchPeople",
    "enterprise.listTeams",
    "organization.getLink",
    "guests.refresh",
    "guests.getKey",
    "guests.dial",
    "guests.hangUp",
    "visitors.attest",
    "visitors.listOffers",
    "agentProfiles.list",
    "agentProfiles.save",
    "agentProfiles.delete",
    "agentProfiles.addConnector",
    "agentProfiles.removeConnector",
    "connectors.list",
    "connectors.create",
    "connectors.delete",
    "connectors.authorize",
    "connectors.revoke",
    "githubApp.get",
    "githubApp.register",
    "agentAccounts.list",
    "agentAccounts.add",
    "agentAccounts.rename",
    "agentAccounts.setDefault",
    "agentAccounts.setKey",
    "agentAccounts.delete",
    "agentAccounts.getSignInCommand",
    "awayKeys.list",
    "awayKeys.set",
    "awayKeys.delete",
    "awayKeys.lend",
    "sessionCopies.get",
    "sessionCopies.add",
    "sessionCopies.open",
    "sessionCopies.close",
    "sessionCopies.pack",
    "sessionCopies.delete",
    "folderCalls.take",
    "folderCalls.answer",
    "sessionPlaces.list",
    "sessionPlaces.move",
    "handovers.list",
    "handovers.listAsks",
    "handovers.start",
    "handovers.accept",
    "handovers.decline",
    "handovers.end",
    "agents.list",
    "agents.listDetails",
    "agents.applyLaunchSources",
    "agents.setLaunchSource",
    "agents.setNativeHooks",
    "agents.follow",
    "agents.listRuntimes",
    "agents.checkRuntimes",
    "agents.updateRuntimes",
    "agents.setExecutablePath",
    "agents.setEnabled",
    "phones.getEndpoint",
    "phones.authorize",
    "phones.getAuthorization",
    "phoneAlerts.set",
    "phoneAlerts.remove",
    "pairings.create",
    "pairings.list",
    "pairings.get",
    "pairings.approve",
    "pairings.deny",
    "pairings.cancel",
    "pairings.setLinking",
    "pairings.setTunnel",
    "pairings.getTunnel",
    "pairings.getAccountDevices",
    "pairings.setAccountDevices",
    "machines.getOverview",
    "peerGateways.add",
    "peerGateways.list",
    "peerGateways.remove",
    "peerGateways.setRelay",
    "peerGateways.setCopied",
    "remoteGateways.list",
    "remoteGateways.add",
    "remoteGateways.remove",
    "remoteGateways.getCredential",
    "secrets.list",
    "secrets.set",
    "secrets.lend",
    "secrets.delete",
    "vault.getStatus",
    "vault.create",
    "vault.unlock",
    "vault.setPassphrase",
    "vault.createRecoveryCode",
    "vault.confirmRecoveryCode",
    "vault.unlockWithRecoveryCode",
    "vault.lock",
    "boat.getStatus",
    "boat.connect",
    "boat.signIn",
    "boat.cancelSignIn",
    "boat.disconnect",
    "agent37.getStatus",
    "agent37.connect",
    "agent37.disconnect",
    "boxes.getProvider",
    "boxes.setProvider",
    "machineFolders.listPlaces",
    "machineFolders.list",
    "machineFolders.search",
    "machineFolders.create",
    "awsSetup.listProfiles",
    "awsSetup.begin",
    "awsSetup.get",
    "awsSetup.plan",
    "awsSetup.goBack",
    "awsSetup.approve",
    "awsSetup.delete",
    "awsSetup.retry",
    "awsSetup.close",
    "awsSetup.getGateway",
    "awsSetup.getTemplate",
    "awsSignIn.begin",
    "awsSignIn.renew",
    "awsSignIn.get",
    "awsSignIn.answer",
    "awsSignIn.cancel",
    "boxes.list",
    "boxes.create",
    "boxes.ensure",
    "boxes.wake",
    "boxes.sleep",
    "boxes.rename",
    "boxes.delete",
    "boxes.remove",
    "budgets.list",
    "budgets.set",
    "budgets.delete",
    "usage.listModelRequests",
    "usage.getSummary",
    "modelKeys.list",
    "modelKeys.set",
    "modelKeys.delete",
    "computeAccounts.list",
    "computeAccounts.connect",
    "computeAccounts.disconnect",
    "computePrices.list",
    "computeOffers.list",
    "computeGroups.list",
    "computeGroups.get",
    "computeGroups.start",
    "computeGroups.stop",
    "computeGroups.listAddresses",
    "computeGroups.runScript",
    "computeJobs.start",
    "computeJobs.get",
    "computeJobs.stop",
    "simulators.list",
    "simulators.getScreen",
    "simulators.getPicture",
    "simulators.watch",
    "simulators.start",
    "simulators.stop",
    "simulators.tap",
    "simulators.drag",
    "simulators.type",
    "simulators.press",
    "simulators.install",
    "simulators.cancelInstall",
    "sessions.create",
    "sessions.get",
    "sessions.getRecordsHead",
    "sessions.listRecords",
    "sessions.list",
    "sessions.listAll",
    "sessions.send",
    "sessions.steer",
    "turns.remove",
    "turns.stop",
    "sessions.getReceipt",
    "sessions.addNote",
    "sessions.getNote",
    "reviews.answer",
    "reviews.read",
    "questions.read",
    "questions.answer",
    "reviews.cancel",
    "sessions.close",
    "sessions.archive",
    "sessions.unarchive",
    "sessions.setCompanion",
    "sessions.removeCompanion",
    "sessions.rename",
    "sessions.listDecisions",
    "decisions.setAutoPick",
    "decisions.explain",
    "decisions.listSettled",
    "decisions.getOverview",
    "decisions.getHelper",
    "decisions.setHelper",
    "decisions.getHelperQueue",
    "decisions.showAnyway",
    "decisions.deleteHelperNote",
    "projects.listRules",
    "projects.changeRule",
    "sessions.delete",
    "sessions.reorderTurns",
    "attachments.beginUpload",
    "attachments.writeUpload",
    "sessions.setApprovalMode",
    "sessions.getCatalogHead",
    "sessions.listCatalog",
    "sessions.getCatalogEntry",
    "sessions.followView",
    "turns.followView",
    "sessions.followList",
    "permissionRules.list",
    "permissionRules.revoke",
    "projects.create",
    "projects.list",
    "projects.setCoordinator",
    "projects.setDefaults",
    "projects.setHome",
    "projects.packFolder",
    "projects.readFolderPack",
    "projects.getIcon",
    "projects.writeFolderPack",
    "replyStyles.get",
    "replyStyles.set",
    "stepAgents.get",
    "stepAgents.set",
    "sessions.follow",
    "sessions.getEarlier",
    "sessions.getIdentity",
    "sessions.getTranscript",
    "sessions.searchTranscript",
    "attachments.read",
    "sessions.getActiveTurn",
    "sessions.setModel",
    "sessions.setAgent",
    "sessions.startFresh",
    "sessions.fork",
    "sessions.getWebhookCursor",
    "sessions.resetWebhookCursor",
    "sessions.resetSandbox",
    "voice.getStatus",
    "voice.setKey",
    "voice.deleteKey",
    "voice.startCall",
    "voice.callTool",
    "voice.renewCall",
    "voice.endCall",
    "changes.list",
    "changes.readFile",
    "changes.getGuide",
    "pullGuides.get",
    "changes.setGuide",
    "projectFiles.list",
    "projectFiles.search",
    "projectFiles.read",
    "projectFiles.getBranch",
    "projects.listBranches",
    "sessions.setProfile",
    "issueProviders.closeIssue",
    "issueProviders.check",
    "artifacts.read",
    "artifacts.get",
    "artifacts.listVersions",
    "artifacts.list",
    "artifacts.markOpened",
    "artifacts.addVersion",
    "artifacts.create",
    "records.list",
    "records.follow",
    "records.get",
    "records.set",
    "records.delete",
    "artifacts.listComments",
    "artifacts.listReplies",
    "artifacts.addComment",
    "artifacts.addReply",
    "artifacts.resolveComment",
    "mcpApps.callTool",
    "mcpApps.getResource",
    "mcpApps.release",
    "mcpApps.sendMessage",
    "mcpApps.setModelContext",
    "mcpServers.list",
    "mcpServers.save",
    "mcpServers.delete",
    "mcpServers.check",
    "mcpServers.authorize",
    "mcpServers.revoke",
    "plugins.listTrusted",
    "plugins.revokeTrust",
    "plugins.createStarter",
    "plugins.review",
    "plugins.install",
    "plugins.update",
    "plugins.list",
    "plugins.getPackage",
    "plugins.listCatalog",
    "plugins.getCatalogPackage",
    "plugins.uninstall",
    "plugins.setVersionApproved",
    "plugins.setSourceBlocked",
    "plugins.setPinned",
    "plugins.getPermissions",
    "plugins.setPermission",
    "plugins.issueCredential",
    "plugins.revokeCredentials",
    "plugins.stopSessions",
    "plugins.beginTransfer",
    "plugins.writeTransfer",
    "plugins.readTransfer",
    "github.setLiveEvents",
    "github.getStatus",
    "github.connect",
    "github.cancelConnect",
    "github.disconnect",
    "github.listRepositories",
    "github.getFeed",
    "github.listIssues",
    "github.getDescription",
    "github.getPull",
    "github.listPullFiles",
    "github.mergePull",
    "github.createIssue",
    "github.listComments",
    "github.addComment",
    "github.addReaction",
    "github.removeReaction",
    "issues.create",
    "issues.list",
    "issues.get",
    "issues.openSlot",
    "issues.callSlot",
    "issues.closeSlot",
    "issues.getText",
    "issues.update",
    "issues.setStatus",
    "issues.setLead",
    "issues.setHelper",
    "issues.addComment",
    "issues.setExternalLink",
    "issues.getSource",
    "issues.setSource",
    "issues.syncSource",
    "issues.getGithub",
    "issues.follow",
    "issues.listChildren",
    "artifacts.createBlank",
    "artifacts.rename",
    "artifacts.move",
    "artifacts.delete",
    "artifacts.listSessions",
    "artifacts.linkSession",
    "artifacts.unlinkSession",
    "artifacts.follow",
    "folders.list",
    "folders.create",
    "folders.rename",
    "folders.move",
    "folders.delete",
    "workflows.list",
    "workflows.followList",
    "workflows.get",
    "workflows.save",
    "workflows.delete",
    "workflows.runScript",
    "workflowRuns.list",
    "workflowRuns.followList",
    "workflowRuns.get",
    "workflowRuns.followView",
    "workflowRuns.getStep",
    "workflowRuns.start",
    "workflowRuns.answer",
    "workflowRuns.stop",
    "workflowRuns.retry",
    "cloud.getStatus",
    "cloud.signIn",
    "cloud.cancelSignIn",
    "cloud.disconnect",
    "webhooks.list",
    "webhooks.create",
    "webhooks.setSigningSecret",
    "webhooks.revoke",
    "webhooks.listDeadLetters",
    "webhooks.removeDeadLetter",
    "docs.join",
    "docs.keep",
    "docs.getPersonKey",
    "docs.getPart",
    "docs.change",
    "docs.setPresence",
    "docs.saveVersion",
    "docs.leave",
    "pages.list",
    "pages.findByArtifact",
    "pages.get",
    "pages.listReleases",
    "pages.listSaves",
    "pages.listVisits",
    "pages.publish",
    "pages.restoreRelease",
    "pages.restoreSave",
    "pages.setAccess",
    "pages.replaceLink",
    "pages.setOptions",
    "pages.setLive",
    "pages.setServerUnlock",
    "pages.unpublish",
    "pages.delete",
    "pages.invite",
    "pages.setRole",
    "pages.removePerson",
    "pages.publishDraft",
    "pages.closeDraft",
    "pages.listPeople",
    "pages.copy",
    "pages.createArtifact",
    "pages.getStanding",
    "copies.getStatus",
    "copies.set",
    "copies.setArtifact",
    "copies.listComputers",
    "copies.list",
    "copies.find",
    "copies.read",
    "accountKey.getStatus",
    "accountKey.create",
    "accountKey.requestApproval",
    "accountKey.confirmRequest",
    "accountKey.cancelRequest",
    "accountKey.listApprovals",
    "accountKey.approve",
    "accountKey.deny",
    "accountKey.recover",
    "accountKey.recoverWithNessa",
    "accountKey.listDevices",
    "accountKey.removeDevice",
    "accountKey.signOutDevice",
    "accountKey.replaceCode",
    "accountKey.acceptReplaced",
    "accountKey.startOver",
    "accountKey.setServerAccess",
    "accountKey.setNessaHelp",
    "accountKey.listUnlocks",
    "cloud.getUsage",
    "connection.get",
    "connection.refresh",
    "gateway.getHealth",
    "gateway.getReach",
    "gateway.getActivity",
    "gateway.drain",
    "gateway.reopen",
    "window.openTab",
    "window.show",
    "follows.stop",
    "gateway.setAutoContinue",
    "window.publish",
    "window.answer",
    "window.get",
    "window.arrange",
    "window.closePane",
    "previews.open",
    "terminals.open",
    "terminals.list",
    "terminals.attach",
    "terminals.focus",
    "terminals.fit",
    "terminals.detach",
    "terminals.write",
    "terminals.getHistory",
    "terminals.getText",
    "terminals.close",
    "terminals.rename",
    "terminals.getResumeSettings",
    "terminals.setResumeSettings",
    "terminals.deleteSaved",
    "localPages.request",
    "localPages.read",
    "window.publishBrowserPages",
    "browserPages.list",
    "bookmarks.list",
    "bookmarks.follow",
    "bookmarks.change",
];

pub fn action_for_method(method: &str) -> Option<&'static str> {
    ProductMethod::parse(method).and_then(ProductMethod::grant)
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ProductMethod {
    CredentialsIssue,
    CredentialsIssueForWindow,
    CredentialsList,
    CredentialsRevoke,
    GroupsList,
    GroupsListMembers,
    GroupsCreate,
    PeopleRename,
    OrganizationGetMembershipSource,
    InvitesCreate,
    InvitesList,
    InvitesRevoke,
    PeopleRemove,
    PeopleRestore,
    PeopleSetRole,
    GroupsRename,
    GroupsMove,
    GroupsDelete,
    GroupsAddMember,
    GroupsRemoveMember,
    CredentialsCreateLoginCode,
    GrantsFollow,
    GrantsSet,
    GrantsRevoke,
    GrantsList,
    LinkedFoldersAdd,
    LinkedFoldersRemove,
    LinkedFoldersList,
    FolderAsksAnswer,
    FolderGrantsSet,
    FolderGrantsRevoke,
    FolderGrantsList,
    OwnersSet,
    OwnersList,
    OwnersListPeople,
    SharesSet,
    SharesRevoke,
    SharesList,
    SharesListReceived,
    SharesListSessions,
    SharesGetCandidates,
    OrganizationListKeys,
    OrganizationAttestGateway,
    OrganizationAttestGuest,
    ShareOffersCreate,
    ShareOffersRevoke,
    ShareOffersList,
    OrganizationLink,
    OrganizationProveGateway,
    OrganizationUnlink,
    EnterpriseGet,
    EnterpriseLeave,
    EnterpriseGetInvite,
    EnterpriseGetWaitingInvite,
    EnterpriseJoin,
    EnterpriseRenewLink,
    EnterpriseListInvites,
    EnterpriseListAdmins,
    EnterprisePrepareChange,
    EnterpriseCreateInvite,
    EnterpriseRevokeInvite,
    EnterpriseRemoveOrganization,
    EnterpriseSetPolicy,
    EnterpriseSetIdentity,
    EnterpriseSetAdmins,
    EnterpriseRenamePerson,
    EnterpriseSuspendPerson,
    EnterpriseRemovePerson,
    EnterpriseRestorePerson,
    EnterpriseListPeople,
    OrganizationGetPolicy,
    OrganizationSetPolicy,
    EnterpriseSearchPeople,
    EnterpriseListTeams,
    OrganizationGetLink,
    GuestsRefresh,
    GuestsGetKey,
    GuestsDial,
    GuestsHangUp,
    VisitorsAttest,
    VisitorsListOffers,
    AgentProfilesList,
    AgentProfilesSave,
    AgentProfilesDelete,
    AgentProfilesAddConnector,
    AgentProfilesRemoveConnector,
    ConnectorsList,
    ConnectorsCreate,
    ConnectorsDelete,
    ConnectorsAuthorize,
    ConnectorsRevoke,
    GithubAppGet,
    GithubAppRegister,
    AgentAccountsList,
    AgentAccountsAdd,
    AgentAccountsRename,
    AgentAccountsSetDefault,
    AgentAccountsSetKey,
    AgentAccountsDelete,
    AgentAccountsGetSignInCommand,
    AwayKeysList,
    AwayKeysSet,
    AwayKeysDelete,
    AwayKeysLend,
    SessionCopiesGet,
    SessionCopiesAdd,
    SessionCopiesOpen,
    SessionCopiesClose,
    SessionCopiesPack,
    SessionCopiesDelete,
    FolderCallsTake,
    FolderCallsAnswer,
    SessionPlacesList,
    SessionPlacesMove,
    HandoversList,
    HandoversListAsks,
    HandoversStart,
    HandoversAccept,
    HandoversDecline,
    HandoversEnd,
    AgentsList,
    AgentsListDetails,
    AgentsApplyLaunchSources,
    AgentsSetLaunchSource,
    AgentsSetNativeHooks,
    AgentsFollow,
    AgentsListRuntimes,
    AgentsCheckRuntimes,
    AgentsUpdateRuntimes,
    AgentsSetExecutablePath,
    AgentsSetEnabled,
    PhonesGetEndpoint,
    PhonesAuthorize,
    PhonesGetAuthorization,
    PhoneAlertsSet,
    PhoneAlertsRemove,
    PairingsCreate,
    PairingsList,
    PairingsGet,
    PairingsApprove,
    PairingsDeny,
    PairingsCancel,
    PairingsSetLinking,
    PairingsSetTunnel,
    PairingsGetTunnel,
    PairingsGetAccountDevices,
    PairingsSetAccountDevices,
    MachinesGetOverview,
    PeerGatewaysAdd,
    PeerGatewaysList,
    PeerGatewaysRemove,
    PeerGatewaysSetRelay,
    PeerGatewaysSetCopied,
    RemoteGatewaysList,
    RemoteGatewaysAdd,
    RemoteGatewaysRemove,
    RemoteGatewaysGetCredential,
    SecretsList,
    SecretsSet,
    SecretsLend,
    SecretsDelete,
    VaultGetStatus,
    VaultCreate,
    VaultUnlock,
    VaultSetPassphrase,
    VaultCreateRecoveryCode,
    VaultConfirmRecoveryCode,
    VaultUnlockWithRecoveryCode,
    VaultLock,
    BoatGetStatus,
    BoatConnect,
    BoatSignIn,
    BoatCancelSignIn,
    BoatDisconnect,
    Agent37GetStatus,
    Agent37Connect,
    Agent37Disconnect,
    BoxesGetProvider,
    BoxesSetProvider,
    MachineFoldersListPlaces,
    MachineFoldersList,
    MachineFoldersSearch,
    MachineFoldersCreate,
    AwsSetupListProfiles,
    AwsSetupBegin,
    AwsSetupGet,
    AwsSetupPlan,
    AwsSetupGoBack,
    AwsSetupApprove,
    AwsSetupDelete,
    AwsSetupRetry,
    AwsSetupClose,
    AwsSetupGetGateway,
    AwsSetupGetTemplate,
    AwsSignInBegin,
    AwsSignInRenew,
    AwsSignInGet,
    AwsSignInAnswer,
    AwsSignInCancel,
    BoxesList,
    BoxesCreate,
    BoxesEnsure,
    BoxesWake,
    BoxesSleep,
    BoxesRename,
    BoxesDelete,
    BoxesRemove,
    BudgetsList,
    BudgetsSet,
    BudgetsDelete,
    UsageListModelRequests,
    UsageGetSummary,
    ModelKeysList,
    ModelKeysSet,
    ModelKeysDelete,
    ComputeAccountsList,
    ComputeAccountsConnect,
    ComputeAccountsDisconnect,
    ComputePricesList,
    ComputeOffersList,
    ComputeGroupsList,
    ComputeGroupsGet,
    ComputeGroupsStart,
    ComputeGroupsStop,
    ComputeGroupsListAddresses,
    ComputeGroupsRunScript,
    ComputeJobsStart,
    ComputeJobsGet,
    ComputeJobsStop,
    SimulatorsList,
    SimulatorsGetScreen,
    SimulatorsGetPicture,
    SimulatorsWatch,
    SimulatorsStart,
    SimulatorsStop,
    SimulatorsTap,
    SimulatorsDrag,
    SimulatorsType,
    SimulatorsPress,
    SimulatorsInstall,
    SimulatorsCancelInstall,
    SessionsCreate,
    SessionsGet,
    SessionsGetRecordsHead,
    SessionsListRecords,
    SessionsList,
    SessionsListAll,
    SessionsSend,
    SessionsSteer,
    TurnsRemove,
    TurnsStop,
    SessionsGetReceipt,
    SessionsAddNote,
    SessionsGetNote,
    ReviewsAnswer,
    ReviewsRead,
    QuestionsRead,
    QuestionsAnswer,
    ReviewsCancel,
    SessionsClose,
    SessionsArchive,
    SessionsUnarchive,
    SessionsSetCompanion,
    SessionsRemoveCompanion,
    SessionsRename,
    SessionsListDecisions,
    DecisionsSetAutoPick,
    DecisionsExplain,
    DecisionsListSettled,
    DecisionsGetOverview,
    DecisionsGetHelper,
    DecisionsSetHelper,
    DecisionsGetHelperQueue,
    DecisionsShowAnyway,
    DecisionsDeleteHelperNote,
    ProjectsListRules,
    ProjectsChangeRule,
    SessionsDelete,
    SessionsReorderTurns,
    AttachmentsBeginUpload,
    AttachmentsWriteUpload,
    SessionsSetApprovalMode,
    SessionsGetCatalogHead,
    SessionsListCatalog,
    SessionsGetCatalogEntry,
    SessionsFollowView,
    TurnsFollowView,
    SessionsFollowList,
    PermissionRulesList,
    PermissionRulesRevoke,
    ProjectsCreate,
    ProjectsList,
    ProjectsSetCoordinator,
    ProjectsSetDefaults,
    ProjectsSetHome,
    ProjectsPackFolder,
    ProjectsReadFolderPack,
    ProjectsGetIcon,
    ProjectsWriteFolderPack,
    ReplyStylesGet,
    ReplyStylesSet,
    StepAgentsGet,
    StepAgentsSet,
    SessionsFollow,
    SessionsGetEarlier,
    SessionsGetIdentity,
    SessionsGetTranscript,
    SessionsSearchTranscript,
    AttachmentsRead,
    SessionsGetActiveTurn,
    SessionsSetModel,
    SessionsSetAgent,
    SessionsStartFresh,
    SessionsFork,
    SessionsGetWebhookCursor,
    SessionsResetWebhookCursor,
    SessionsResetSandbox,
    VoiceGetStatus,
    VoiceSetKey,
    VoiceDeleteKey,
    VoiceStartCall,
    VoiceCallTool,
    VoiceRenewCall,
    VoiceEndCall,
    ChangesList,
    ChangesReadFile,
    ChangesGetGuide,
    PullGuidesGet,
    ChangesSetGuide,
    ProjectFilesList,
    ProjectFilesSearch,
    ProjectFilesRead,
    ProjectFilesGetBranch,
    ProjectsListBranches,
    SessionsSetProfile,
    IssueProvidersCloseIssue,
    IssueProvidersCheck,
    ArtifactsRead,
    ArtifactsGet,
    ArtifactsListVersions,
    ArtifactsList,
    ArtifactsMarkOpened,
    ArtifactsAddVersion,
    ArtifactsCreate,
    RecordsList,
    RecordsFollow,
    RecordsGet,
    RecordsSet,
    RecordsDelete,
    ArtifactsListComments,
    ArtifactsListReplies,
    ArtifactsAddComment,
    ArtifactsAddReply,
    ArtifactsResolveComment,
    McpAppsCallTool,
    McpAppsGetResource,
    McpAppsRelease,
    McpAppsSendMessage,
    McpAppsSetModelContext,
    McpServersList,
    McpServersSave,
    McpServersDelete,
    McpServersCheck,
    McpServersAuthorize,
    McpServersRevoke,
    PluginsListTrusted,
    PluginsRevokeTrust,
    PluginsCreateStarter,
    PluginsReview,
    PluginsInstall,
    PluginsUpdate,
    PluginsList,
    PluginsGetPackage,
    PluginsListCatalog,
    PluginsGetCatalogPackage,
    PluginsUninstall,
    PluginsSetVersionApproved,
    PluginsSetSourceBlocked,
    PluginsSetPinned,
    PluginsGetPermissions,
    PluginsSetPermission,
    PluginsIssueCredential,
    PluginsRevokeCredentials,
    PluginsStopSessions,
    PluginsBeginTransfer,
    PluginsWriteTransfer,
    PluginsReadTransfer,
    GithubSetLiveEvents,
    GithubGetStatus,
    GithubConnect,
    GithubCancelConnect,
    GithubDisconnect,
    GithubListRepositories,
    GithubGetFeed,
    GithubListIssues,
    GithubGetDescription,
    GithubGetPull,
    GithubListPullFiles,
    GithubMergePull,
    GithubCreateIssue,
    GithubListComments,
    GithubAddComment,
    GithubAddReaction,
    GithubRemoveReaction,
    IssuesCreate,
    IssuesList,
    IssuesGet,
    IssuesOpenSlot,
    IssuesCallSlot,
    IssuesCloseSlot,
    IssuesGetText,
    IssuesUpdate,
    IssuesSetStatus,
    IssuesSetLead,
    IssuesSetHelper,
    IssuesAddComment,
    IssuesSetExternalLink,
    IssuesGetSource,
    IssuesSetSource,
    IssuesSyncSource,
    IssuesGetGithub,
    IssuesFollow,
    IssuesListChildren,
    ArtifactsCreateBlank,
    ArtifactsRename,
    ArtifactsMove,
    ArtifactsDelete,
    ArtifactsListSessions,
    ArtifactsLinkSession,
    ArtifactsUnlinkSession,
    ArtifactsFollow,
    FoldersList,
    FoldersCreate,
    FoldersRename,
    FoldersMove,
    FoldersDelete,
    WorkflowsList,
    WorkflowsFollowList,
    WorkflowsGet,
    WorkflowsSave,
    WorkflowsDelete,
    WorkflowsRunScript,
    WorkflowRunsList,
    WorkflowRunsFollowList,
    WorkflowRunsGet,
    WorkflowRunsFollowView,
    WorkflowRunsGetStep,
    WorkflowRunsStart,
    WorkflowRunsAnswer,
    WorkflowRunsStop,
    WorkflowRunsRetry,
    CloudGetStatus,
    CloudSignIn,
    CloudCancelSignIn,
    CloudDisconnect,
    WebhooksList,
    WebhooksCreate,
    WebhooksSetSigningSecret,
    WebhooksRevoke,
    WebhooksListDeadLetters,
    WebhooksRemoveDeadLetter,
    DocsJoin,
    DocsKeep,
    DocsGetPersonKey,
    DocsGetPart,
    DocsChange,
    DocsSetPresence,
    DocsSaveVersion,
    DocsLeave,
    PagesList,
    PagesFindByArtifact,
    PagesGet,
    PagesListReleases,
    PagesListSaves,
    PagesListVisits,
    PagesPublish,
    PagesRestoreRelease,
    PagesRestoreSave,
    PagesSetAccess,
    PagesReplaceLink,
    PagesSetOptions,
    PagesSetLive,
    PagesSetServerUnlock,
    PagesUnpublish,
    PagesDelete,
    PagesInvite,
    PagesSetRole,
    PagesRemovePerson,
    PagesPublishDraft,
    PagesCloseDraft,
    PagesListPeople,
    PagesCopy,
    PagesCreateArtifact,
    PagesGetStanding,
    CopiesGetStatus,
    CopiesSet,
    CopiesSetArtifact,
    CopiesListComputers,
    CopiesList,
    CopiesFind,
    CopiesRead,
    AccountKeyGetStatus,
    AccountKeyCreate,
    AccountKeyRequestApproval,
    AccountKeyConfirmRequest,
    AccountKeyCancelRequest,
    AccountKeyListApprovals,
    AccountKeyApprove,
    AccountKeyDeny,
    AccountKeyRecover,
    AccountKeyRecoverWithNessa,
    AccountKeyListDevices,
    AccountKeyRemoveDevice,
    AccountKeySignOutDevice,
    AccountKeyReplaceCode,
    AccountKeyAcceptReplaced,
    AccountKeyStartOver,
    AccountKeySetServerAccess,
    AccountKeySetNessaHelp,
    AccountKeyListUnlocks,
    CloudGetUsage,
    ConnectionAuthenticate,
    ConnectionGet,
    ConnectionRefresh,
    GatewayGetHealth,
    GatewayGetReach,
    GatewayGetActivity,
    GatewayDrain,
    GatewayReopen,
    WindowOpenTab,
    WindowShow,
    FollowsStop,
    GatewaySetAutoContinue,
    WindowPublish,
    WindowAnswer,
    WindowGet,
    WindowArrange,
    WindowClosePane,
    PreviewsOpen,
    TerminalsOpen,
    TerminalsList,
    TerminalsAttach,
    TerminalsFocus,
    TerminalsFit,
    TerminalsDetach,
    TerminalsWrite,
    TerminalsGetHistory,
    TerminalsGetText,
    TerminalsClose,
    TerminalsRename,
    TerminalsGetResumeSettings,
    TerminalsSetResumeSettings,
    TerminalsDeleteSaved,
    LocalPagesRequest,
    LocalPagesRead,
    WindowPublishBrowserPages,
    BrowserPagesList,
    BookmarksList,
    BookmarksFollow,
    BookmarksChange,
}

impl ProductMethod {
    pub const ALL: &'static [ProductMethod] = &[
        ProductMethod::CredentialsIssue,
        ProductMethod::CredentialsIssueForWindow,
        ProductMethod::CredentialsList,
        ProductMethod::CredentialsRevoke,
        ProductMethod::GroupsList,
        ProductMethod::GroupsListMembers,
        ProductMethod::GroupsCreate,
        ProductMethod::PeopleRename,
        ProductMethod::OrganizationGetMembershipSource,
        ProductMethod::InvitesCreate,
        ProductMethod::InvitesList,
        ProductMethod::InvitesRevoke,
        ProductMethod::PeopleRemove,
        ProductMethod::PeopleRestore,
        ProductMethod::PeopleSetRole,
        ProductMethod::GroupsRename,
        ProductMethod::GroupsMove,
        ProductMethod::GroupsDelete,
        ProductMethod::GroupsAddMember,
        ProductMethod::GroupsRemoveMember,
        ProductMethod::CredentialsCreateLoginCode,
        ProductMethod::GrantsFollow,
        ProductMethod::GrantsSet,
        ProductMethod::GrantsRevoke,
        ProductMethod::GrantsList,
        ProductMethod::LinkedFoldersAdd,
        ProductMethod::LinkedFoldersRemove,
        ProductMethod::LinkedFoldersList,
        ProductMethod::FolderAsksAnswer,
        ProductMethod::FolderGrantsSet,
        ProductMethod::FolderGrantsRevoke,
        ProductMethod::FolderGrantsList,
        ProductMethod::OwnersSet,
        ProductMethod::OwnersList,
        ProductMethod::OwnersListPeople,
        ProductMethod::SharesSet,
        ProductMethod::SharesRevoke,
        ProductMethod::SharesList,
        ProductMethod::SharesListReceived,
        ProductMethod::SharesListSessions,
        ProductMethod::SharesGetCandidates,
        ProductMethod::OrganizationListKeys,
        ProductMethod::OrganizationAttestGateway,
        ProductMethod::OrganizationAttestGuest,
        ProductMethod::ShareOffersCreate,
        ProductMethod::ShareOffersRevoke,
        ProductMethod::ShareOffersList,
        ProductMethod::OrganizationLink,
        ProductMethod::OrganizationProveGateway,
        ProductMethod::OrganizationUnlink,
        ProductMethod::EnterpriseGet,
        ProductMethod::EnterpriseLeave,
        ProductMethod::EnterpriseGetInvite,
        ProductMethod::EnterpriseGetWaitingInvite,
        ProductMethod::EnterpriseJoin,
        ProductMethod::EnterpriseRenewLink,
        ProductMethod::EnterpriseListInvites,
        ProductMethod::EnterpriseListAdmins,
        ProductMethod::EnterprisePrepareChange,
        ProductMethod::EnterpriseCreateInvite,
        ProductMethod::EnterpriseRevokeInvite,
        ProductMethod::EnterpriseRemoveOrganization,
        ProductMethod::EnterpriseSetPolicy,
        ProductMethod::EnterpriseSetIdentity,
        ProductMethod::EnterpriseSetAdmins,
        ProductMethod::EnterpriseRenamePerson,
        ProductMethod::EnterpriseSuspendPerson,
        ProductMethod::EnterpriseRemovePerson,
        ProductMethod::EnterpriseRestorePerson,
        ProductMethod::EnterpriseListPeople,
        ProductMethod::OrganizationGetPolicy,
        ProductMethod::OrganizationSetPolicy,
        ProductMethod::EnterpriseSearchPeople,
        ProductMethod::EnterpriseListTeams,
        ProductMethod::OrganizationGetLink,
        ProductMethod::GuestsRefresh,
        ProductMethod::GuestsGetKey,
        ProductMethod::GuestsDial,
        ProductMethod::GuestsHangUp,
        ProductMethod::VisitorsAttest,
        ProductMethod::VisitorsListOffers,
        ProductMethod::AgentProfilesList,
        ProductMethod::AgentProfilesSave,
        ProductMethod::AgentProfilesDelete,
        ProductMethod::AgentProfilesAddConnector,
        ProductMethod::AgentProfilesRemoveConnector,
        ProductMethod::ConnectorsList,
        ProductMethod::ConnectorsCreate,
        ProductMethod::ConnectorsDelete,
        ProductMethod::ConnectorsAuthorize,
        ProductMethod::ConnectorsRevoke,
        ProductMethod::GithubAppGet,
        ProductMethod::GithubAppRegister,
        ProductMethod::AgentAccountsList,
        ProductMethod::AgentAccountsAdd,
        ProductMethod::AgentAccountsRename,
        ProductMethod::AgentAccountsSetDefault,
        ProductMethod::AgentAccountsSetKey,
        ProductMethod::AgentAccountsDelete,
        ProductMethod::AgentAccountsGetSignInCommand,
        ProductMethod::AwayKeysList,
        ProductMethod::AwayKeysSet,
        ProductMethod::AwayKeysDelete,
        ProductMethod::AwayKeysLend,
        ProductMethod::SessionCopiesGet,
        ProductMethod::SessionCopiesAdd,
        ProductMethod::SessionCopiesOpen,
        ProductMethod::SessionCopiesClose,
        ProductMethod::SessionCopiesPack,
        ProductMethod::SessionCopiesDelete,
        ProductMethod::FolderCallsTake,
        ProductMethod::FolderCallsAnswer,
        ProductMethod::SessionPlacesList,
        ProductMethod::SessionPlacesMove,
        ProductMethod::HandoversList,
        ProductMethod::HandoversListAsks,
        ProductMethod::HandoversStart,
        ProductMethod::HandoversAccept,
        ProductMethod::HandoversDecline,
        ProductMethod::HandoversEnd,
        ProductMethod::AgentsList,
        ProductMethod::AgentsListDetails,
        ProductMethod::AgentsApplyLaunchSources,
        ProductMethod::AgentsSetLaunchSource,
        ProductMethod::AgentsSetNativeHooks,
        ProductMethod::AgentsFollow,
        ProductMethod::AgentsListRuntimes,
        ProductMethod::AgentsCheckRuntimes,
        ProductMethod::AgentsUpdateRuntimes,
        ProductMethod::AgentsSetExecutablePath,
        ProductMethod::AgentsSetEnabled,
        ProductMethod::PhonesGetEndpoint,
        ProductMethod::PhonesAuthorize,
        ProductMethod::PhonesGetAuthorization,
        ProductMethod::PhoneAlertsSet,
        ProductMethod::PhoneAlertsRemove,
        ProductMethod::PairingsCreate,
        ProductMethod::PairingsList,
        ProductMethod::PairingsGet,
        ProductMethod::PairingsApprove,
        ProductMethod::PairingsDeny,
        ProductMethod::PairingsCancel,
        ProductMethod::PairingsSetLinking,
        ProductMethod::PairingsSetTunnel,
        ProductMethod::PairingsGetTunnel,
        ProductMethod::PairingsGetAccountDevices,
        ProductMethod::PairingsSetAccountDevices,
        ProductMethod::MachinesGetOverview,
        ProductMethod::PeerGatewaysAdd,
        ProductMethod::PeerGatewaysList,
        ProductMethod::PeerGatewaysRemove,
        ProductMethod::PeerGatewaysSetRelay,
        ProductMethod::PeerGatewaysSetCopied,
        ProductMethod::RemoteGatewaysList,
        ProductMethod::RemoteGatewaysAdd,
        ProductMethod::RemoteGatewaysRemove,
        ProductMethod::RemoteGatewaysGetCredential,
        ProductMethod::SecretsList,
        ProductMethod::SecretsSet,
        ProductMethod::SecretsLend,
        ProductMethod::SecretsDelete,
        ProductMethod::VaultGetStatus,
        ProductMethod::VaultCreate,
        ProductMethod::VaultUnlock,
        ProductMethod::VaultSetPassphrase,
        ProductMethod::VaultCreateRecoveryCode,
        ProductMethod::VaultConfirmRecoveryCode,
        ProductMethod::VaultUnlockWithRecoveryCode,
        ProductMethod::VaultLock,
        ProductMethod::BoatGetStatus,
        ProductMethod::BoatConnect,
        ProductMethod::BoatSignIn,
        ProductMethod::BoatCancelSignIn,
        ProductMethod::BoatDisconnect,
        ProductMethod::Agent37GetStatus,
        ProductMethod::Agent37Connect,
        ProductMethod::Agent37Disconnect,
        ProductMethod::BoxesGetProvider,
        ProductMethod::BoxesSetProvider,
        ProductMethod::MachineFoldersListPlaces,
        ProductMethod::MachineFoldersList,
        ProductMethod::MachineFoldersSearch,
        ProductMethod::MachineFoldersCreate,
        ProductMethod::AwsSetupListProfiles,
        ProductMethod::AwsSetupBegin,
        ProductMethod::AwsSetupGet,
        ProductMethod::AwsSetupPlan,
        ProductMethod::AwsSetupGoBack,
        ProductMethod::AwsSetupApprove,
        ProductMethod::AwsSetupDelete,
        ProductMethod::AwsSetupRetry,
        ProductMethod::AwsSetupClose,
        ProductMethod::AwsSetupGetGateway,
        ProductMethod::AwsSetupGetTemplate,
        ProductMethod::AwsSignInBegin,
        ProductMethod::AwsSignInRenew,
        ProductMethod::AwsSignInGet,
        ProductMethod::AwsSignInAnswer,
        ProductMethod::AwsSignInCancel,
        ProductMethod::BoxesList,
        ProductMethod::BoxesCreate,
        ProductMethod::BoxesEnsure,
        ProductMethod::BoxesWake,
        ProductMethod::BoxesSleep,
        ProductMethod::BoxesRename,
        ProductMethod::BoxesDelete,
        ProductMethod::BoxesRemove,
        ProductMethod::BudgetsList,
        ProductMethod::BudgetsSet,
        ProductMethod::BudgetsDelete,
        ProductMethod::UsageListModelRequests,
        ProductMethod::UsageGetSummary,
        ProductMethod::ModelKeysList,
        ProductMethod::ModelKeysSet,
        ProductMethod::ModelKeysDelete,
        ProductMethod::ComputeAccountsList,
        ProductMethod::ComputeAccountsConnect,
        ProductMethod::ComputeAccountsDisconnect,
        ProductMethod::ComputePricesList,
        ProductMethod::ComputeOffersList,
        ProductMethod::ComputeGroupsList,
        ProductMethod::ComputeGroupsGet,
        ProductMethod::ComputeGroupsStart,
        ProductMethod::ComputeGroupsStop,
        ProductMethod::ComputeGroupsListAddresses,
        ProductMethod::ComputeGroupsRunScript,
        ProductMethod::ComputeJobsStart,
        ProductMethod::ComputeJobsGet,
        ProductMethod::ComputeJobsStop,
        ProductMethod::SimulatorsList,
        ProductMethod::SimulatorsGetScreen,
        ProductMethod::SimulatorsGetPicture,
        ProductMethod::SimulatorsWatch,
        ProductMethod::SimulatorsStart,
        ProductMethod::SimulatorsStop,
        ProductMethod::SimulatorsTap,
        ProductMethod::SimulatorsDrag,
        ProductMethod::SimulatorsType,
        ProductMethod::SimulatorsPress,
        ProductMethod::SimulatorsInstall,
        ProductMethod::SimulatorsCancelInstall,
        ProductMethod::SessionsCreate,
        ProductMethod::SessionsGet,
        ProductMethod::SessionsGetRecordsHead,
        ProductMethod::SessionsListRecords,
        ProductMethod::SessionsList,
        ProductMethod::SessionsListAll,
        ProductMethod::SessionsSend,
        ProductMethod::SessionsSteer,
        ProductMethod::TurnsRemove,
        ProductMethod::TurnsStop,
        ProductMethod::SessionsGetReceipt,
        ProductMethod::SessionsAddNote,
        ProductMethod::SessionsGetNote,
        ProductMethod::ReviewsAnswer,
        ProductMethod::ReviewsRead,
        ProductMethod::QuestionsRead,
        ProductMethod::QuestionsAnswer,
        ProductMethod::ReviewsCancel,
        ProductMethod::SessionsClose,
        ProductMethod::SessionsArchive,
        ProductMethod::SessionsUnarchive,
        ProductMethod::SessionsSetCompanion,
        ProductMethod::SessionsRemoveCompanion,
        ProductMethod::SessionsRename,
        ProductMethod::SessionsListDecisions,
        ProductMethod::DecisionsSetAutoPick,
        ProductMethod::DecisionsExplain,
        ProductMethod::DecisionsListSettled,
        ProductMethod::DecisionsGetOverview,
        ProductMethod::DecisionsGetHelper,
        ProductMethod::DecisionsSetHelper,
        ProductMethod::DecisionsGetHelperQueue,
        ProductMethod::DecisionsShowAnyway,
        ProductMethod::DecisionsDeleteHelperNote,
        ProductMethod::ProjectsListRules,
        ProductMethod::ProjectsChangeRule,
        ProductMethod::SessionsDelete,
        ProductMethod::SessionsReorderTurns,
        ProductMethod::AttachmentsBeginUpload,
        ProductMethod::AttachmentsWriteUpload,
        ProductMethod::SessionsSetApprovalMode,
        ProductMethod::SessionsGetCatalogHead,
        ProductMethod::SessionsListCatalog,
        ProductMethod::SessionsGetCatalogEntry,
        ProductMethod::SessionsFollowView,
        ProductMethod::TurnsFollowView,
        ProductMethod::SessionsFollowList,
        ProductMethod::PermissionRulesList,
        ProductMethod::PermissionRulesRevoke,
        ProductMethod::ProjectsCreate,
        ProductMethod::ProjectsList,
        ProductMethod::ProjectsSetCoordinator,
        ProductMethod::ProjectsSetDefaults,
        ProductMethod::ProjectsSetHome,
        ProductMethod::ProjectsPackFolder,
        ProductMethod::ProjectsReadFolderPack,
        ProductMethod::ProjectsGetIcon,
        ProductMethod::ProjectsWriteFolderPack,
        ProductMethod::ReplyStylesGet,
        ProductMethod::ReplyStylesSet,
        ProductMethod::StepAgentsGet,
        ProductMethod::StepAgentsSet,
        ProductMethod::SessionsFollow,
        ProductMethod::SessionsGetEarlier,
        ProductMethod::SessionsGetIdentity,
        ProductMethod::SessionsGetTranscript,
        ProductMethod::SessionsSearchTranscript,
        ProductMethod::AttachmentsRead,
        ProductMethod::SessionsGetActiveTurn,
        ProductMethod::SessionsSetModel,
        ProductMethod::SessionsSetAgent,
        ProductMethod::SessionsStartFresh,
        ProductMethod::SessionsFork,
        ProductMethod::SessionsGetWebhookCursor,
        ProductMethod::SessionsResetWebhookCursor,
        ProductMethod::SessionsResetSandbox,
        ProductMethod::VoiceGetStatus,
        ProductMethod::VoiceSetKey,
        ProductMethod::VoiceDeleteKey,
        ProductMethod::VoiceStartCall,
        ProductMethod::VoiceCallTool,
        ProductMethod::VoiceRenewCall,
        ProductMethod::VoiceEndCall,
        ProductMethod::ChangesList,
        ProductMethod::ChangesReadFile,
        ProductMethod::ChangesGetGuide,
        ProductMethod::PullGuidesGet,
        ProductMethod::ChangesSetGuide,
        ProductMethod::ProjectFilesList,
        ProductMethod::ProjectFilesSearch,
        ProductMethod::ProjectFilesRead,
        ProductMethod::ProjectFilesGetBranch,
        ProductMethod::ProjectsListBranches,
        ProductMethod::SessionsSetProfile,
        ProductMethod::IssueProvidersCloseIssue,
        ProductMethod::IssueProvidersCheck,
        ProductMethod::ArtifactsRead,
        ProductMethod::ArtifactsGet,
        ProductMethod::ArtifactsListVersions,
        ProductMethod::ArtifactsList,
        ProductMethod::ArtifactsMarkOpened,
        ProductMethod::ArtifactsAddVersion,
        ProductMethod::ArtifactsCreate,
        ProductMethod::RecordsList,
        ProductMethod::RecordsFollow,
        ProductMethod::RecordsGet,
        ProductMethod::RecordsSet,
        ProductMethod::RecordsDelete,
        ProductMethod::ArtifactsListComments,
        ProductMethod::ArtifactsListReplies,
        ProductMethod::ArtifactsAddComment,
        ProductMethod::ArtifactsAddReply,
        ProductMethod::ArtifactsResolveComment,
        ProductMethod::McpAppsCallTool,
        ProductMethod::McpAppsGetResource,
        ProductMethod::McpAppsRelease,
        ProductMethod::McpAppsSendMessage,
        ProductMethod::McpAppsSetModelContext,
        ProductMethod::McpServersList,
        ProductMethod::McpServersSave,
        ProductMethod::McpServersDelete,
        ProductMethod::McpServersCheck,
        ProductMethod::McpServersAuthorize,
        ProductMethod::McpServersRevoke,
        ProductMethod::PluginsListTrusted,
        ProductMethod::PluginsRevokeTrust,
        ProductMethod::PluginsCreateStarter,
        ProductMethod::PluginsReview,
        ProductMethod::PluginsInstall,
        ProductMethod::PluginsUpdate,
        ProductMethod::PluginsList,
        ProductMethod::PluginsGetPackage,
        ProductMethod::PluginsListCatalog,
        ProductMethod::PluginsGetCatalogPackage,
        ProductMethod::PluginsUninstall,
        ProductMethod::PluginsSetVersionApproved,
        ProductMethod::PluginsSetSourceBlocked,
        ProductMethod::PluginsSetPinned,
        ProductMethod::PluginsGetPermissions,
        ProductMethod::PluginsSetPermission,
        ProductMethod::PluginsIssueCredential,
        ProductMethod::PluginsRevokeCredentials,
        ProductMethod::PluginsStopSessions,
        ProductMethod::PluginsBeginTransfer,
        ProductMethod::PluginsWriteTransfer,
        ProductMethod::PluginsReadTransfer,
        ProductMethod::GithubSetLiveEvents,
        ProductMethod::GithubGetStatus,
        ProductMethod::GithubConnect,
        ProductMethod::GithubCancelConnect,
        ProductMethod::GithubDisconnect,
        ProductMethod::GithubListRepositories,
        ProductMethod::GithubGetFeed,
        ProductMethod::GithubListIssues,
        ProductMethod::GithubGetDescription,
        ProductMethod::GithubGetPull,
        ProductMethod::GithubListPullFiles,
        ProductMethod::GithubMergePull,
        ProductMethod::GithubCreateIssue,
        ProductMethod::GithubListComments,
        ProductMethod::GithubAddComment,
        ProductMethod::GithubAddReaction,
        ProductMethod::GithubRemoveReaction,
        ProductMethod::IssuesCreate,
        ProductMethod::IssuesList,
        ProductMethod::IssuesGet,
        ProductMethod::IssuesOpenSlot,
        ProductMethod::IssuesCallSlot,
        ProductMethod::IssuesCloseSlot,
        ProductMethod::IssuesGetText,
        ProductMethod::IssuesUpdate,
        ProductMethod::IssuesSetStatus,
        ProductMethod::IssuesSetLead,
        ProductMethod::IssuesSetHelper,
        ProductMethod::IssuesAddComment,
        ProductMethod::IssuesSetExternalLink,
        ProductMethod::IssuesGetSource,
        ProductMethod::IssuesSetSource,
        ProductMethod::IssuesSyncSource,
        ProductMethod::IssuesGetGithub,
        ProductMethod::IssuesFollow,
        ProductMethod::IssuesListChildren,
        ProductMethod::ArtifactsCreateBlank,
        ProductMethod::ArtifactsRename,
        ProductMethod::ArtifactsMove,
        ProductMethod::ArtifactsDelete,
        ProductMethod::ArtifactsListSessions,
        ProductMethod::ArtifactsLinkSession,
        ProductMethod::ArtifactsUnlinkSession,
        ProductMethod::ArtifactsFollow,
        ProductMethod::FoldersList,
        ProductMethod::FoldersCreate,
        ProductMethod::FoldersRename,
        ProductMethod::FoldersMove,
        ProductMethod::FoldersDelete,
        ProductMethod::WorkflowsList,
        ProductMethod::WorkflowsFollowList,
        ProductMethod::WorkflowsGet,
        ProductMethod::WorkflowsSave,
        ProductMethod::WorkflowsDelete,
        ProductMethod::WorkflowsRunScript,
        ProductMethod::WorkflowRunsList,
        ProductMethod::WorkflowRunsFollowList,
        ProductMethod::WorkflowRunsGet,
        ProductMethod::WorkflowRunsFollowView,
        ProductMethod::WorkflowRunsGetStep,
        ProductMethod::WorkflowRunsStart,
        ProductMethod::WorkflowRunsAnswer,
        ProductMethod::WorkflowRunsStop,
        ProductMethod::WorkflowRunsRetry,
        ProductMethod::CloudGetStatus,
        ProductMethod::CloudSignIn,
        ProductMethod::CloudCancelSignIn,
        ProductMethod::CloudDisconnect,
        ProductMethod::WebhooksList,
        ProductMethod::WebhooksCreate,
        ProductMethod::WebhooksSetSigningSecret,
        ProductMethod::WebhooksRevoke,
        ProductMethod::WebhooksListDeadLetters,
        ProductMethod::WebhooksRemoveDeadLetter,
        ProductMethod::DocsJoin,
        ProductMethod::DocsKeep,
        ProductMethod::DocsGetPersonKey,
        ProductMethod::DocsGetPart,
        ProductMethod::DocsChange,
        ProductMethod::DocsSetPresence,
        ProductMethod::DocsSaveVersion,
        ProductMethod::DocsLeave,
        ProductMethod::PagesList,
        ProductMethod::PagesFindByArtifact,
        ProductMethod::PagesGet,
        ProductMethod::PagesListReleases,
        ProductMethod::PagesListSaves,
        ProductMethod::PagesListVisits,
        ProductMethod::PagesPublish,
        ProductMethod::PagesRestoreRelease,
        ProductMethod::PagesRestoreSave,
        ProductMethod::PagesSetAccess,
        ProductMethod::PagesReplaceLink,
        ProductMethod::PagesSetOptions,
        ProductMethod::PagesSetLive,
        ProductMethod::PagesSetServerUnlock,
        ProductMethod::PagesUnpublish,
        ProductMethod::PagesDelete,
        ProductMethod::PagesInvite,
        ProductMethod::PagesSetRole,
        ProductMethod::PagesRemovePerson,
        ProductMethod::PagesPublishDraft,
        ProductMethod::PagesCloseDraft,
        ProductMethod::PagesListPeople,
        ProductMethod::PagesCopy,
        ProductMethod::PagesCreateArtifact,
        ProductMethod::PagesGetStanding,
        ProductMethod::CopiesGetStatus,
        ProductMethod::CopiesSet,
        ProductMethod::CopiesSetArtifact,
        ProductMethod::CopiesListComputers,
        ProductMethod::CopiesList,
        ProductMethod::CopiesFind,
        ProductMethod::CopiesRead,
        ProductMethod::AccountKeyGetStatus,
        ProductMethod::AccountKeyCreate,
        ProductMethod::AccountKeyRequestApproval,
        ProductMethod::AccountKeyConfirmRequest,
        ProductMethod::AccountKeyCancelRequest,
        ProductMethod::AccountKeyListApprovals,
        ProductMethod::AccountKeyApprove,
        ProductMethod::AccountKeyDeny,
        ProductMethod::AccountKeyRecover,
        ProductMethod::AccountKeyRecoverWithNessa,
        ProductMethod::AccountKeyListDevices,
        ProductMethod::AccountKeyRemoveDevice,
        ProductMethod::AccountKeySignOutDevice,
        ProductMethod::AccountKeyReplaceCode,
        ProductMethod::AccountKeyAcceptReplaced,
        ProductMethod::AccountKeyStartOver,
        ProductMethod::AccountKeySetServerAccess,
        ProductMethod::AccountKeySetNessaHelp,
        ProductMethod::AccountKeyListUnlocks,
        ProductMethod::CloudGetUsage,
        ProductMethod::ConnectionAuthenticate,
        ProductMethod::ConnectionGet,
        ProductMethod::ConnectionRefresh,
        ProductMethod::GatewayGetHealth,
        ProductMethod::GatewayGetReach,
        ProductMethod::GatewayGetActivity,
        ProductMethod::GatewayDrain,
        ProductMethod::GatewayReopen,
        ProductMethod::WindowOpenTab,
        ProductMethod::WindowShow,
        ProductMethod::FollowsStop,
        ProductMethod::GatewaySetAutoContinue,
        ProductMethod::WindowPublish,
        ProductMethod::WindowAnswer,
        ProductMethod::WindowGet,
        ProductMethod::WindowArrange,
        ProductMethod::WindowClosePane,
        ProductMethod::PreviewsOpen,
        ProductMethod::TerminalsOpen,
        ProductMethod::TerminalsList,
        ProductMethod::TerminalsAttach,
        ProductMethod::TerminalsFocus,
        ProductMethod::TerminalsFit,
        ProductMethod::TerminalsDetach,
        ProductMethod::TerminalsWrite,
        ProductMethod::TerminalsGetHistory,
        ProductMethod::TerminalsGetText,
        ProductMethod::TerminalsClose,
        ProductMethod::TerminalsRename,
        ProductMethod::TerminalsGetResumeSettings,
        ProductMethod::TerminalsSetResumeSettings,
        ProductMethod::TerminalsDeleteSaved,
        ProductMethod::LocalPagesRequest,
        ProductMethod::LocalPagesRead,
        ProductMethod::WindowPublishBrowserPages,
        ProductMethod::BrowserPagesList,
        ProductMethod::BookmarksList,
        ProductMethod::BookmarksFollow,
        ProductMethod::BookmarksChange,
    ];

    pub fn parse(method: &str) -> Option<Self> {
        match method {
            "credentials.issue" => Some(ProductMethod::CredentialsIssue),
            "credentials.issueForWindow" => Some(ProductMethod::CredentialsIssueForWindow),
            "credentials.list" => Some(ProductMethod::CredentialsList),
            "credentials.revoke" => Some(ProductMethod::CredentialsRevoke),
            "groups.list" => Some(ProductMethod::GroupsList),
            "groups.listMembers" => Some(ProductMethod::GroupsListMembers),
            "groups.create" => Some(ProductMethod::GroupsCreate),
            "people.rename" => Some(ProductMethod::PeopleRename),
            "organization.getMembershipSource" => {
                Some(ProductMethod::OrganizationGetMembershipSource)
            }
            "invites.create" => Some(ProductMethod::InvitesCreate),
            "invites.list" => Some(ProductMethod::InvitesList),
            "invites.revoke" => Some(ProductMethod::InvitesRevoke),
            "people.remove" => Some(ProductMethod::PeopleRemove),
            "people.restore" => Some(ProductMethod::PeopleRestore),
            "people.setRole" => Some(ProductMethod::PeopleSetRole),
            "groups.rename" => Some(ProductMethod::GroupsRename),
            "groups.move" => Some(ProductMethod::GroupsMove),
            "groups.delete" => Some(ProductMethod::GroupsDelete),
            "groups.addMember" => Some(ProductMethod::GroupsAddMember),
            "groups.removeMember" => Some(ProductMethod::GroupsRemoveMember),
            "credentials.createLoginCode" => Some(ProductMethod::CredentialsCreateLoginCode),
            "grants.follow" => Some(ProductMethod::GrantsFollow),
            "grants.set" => Some(ProductMethod::GrantsSet),
            "grants.revoke" => Some(ProductMethod::GrantsRevoke),
            "grants.list" => Some(ProductMethod::GrantsList),
            "linkedFolders.add" => Some(ProductMethod::LinkedFoldersAdd),
            "linkedFolders.remove" => Some(ProductMethod::LinkedFoldersRemove),
            "linkedFolders.list" => Some(ProductMethod::LinkedFoldersList),
            "folderAsks.answer" => Some(ProductMethod::FolderAsksAnswer),
            "folderGrants.set" => Some(ProductMethod::FolderGrantsSet),
            "folderGrants.revoke" => Some(ProductMethod::FolderGrantsRevoke),
            "folderGrants.list" => Some(ProductMethod::FolderGrantsList),
            "owners.set" => Some(ProductMethod::OwnersSet),
            "owners.list" => Some(ProductMethod::OwnersList),
            "owners.listPeople" => Some(ProductMethod::OwnersListPeople),
            "shares.set" => Some(ProductMethod::SharesSet),
            "shares.revoke" => Some(ProductMethod::SharesRevoke),
            "shares.list" => Some(ProductMethod::SharesList),
            "shares.listReceived" => Some(ProductMethod::SharesListReceived),
            "shares.listSessions" => Some(ProductMethod::SharesListSessions),
            "shares.getCandidates" => Some(ProductMethod::SharesGetCandidates),
            "organization.listKeys" => Some(ProductMethod::OrganizationListKeys),
            "organization.attestGateway" => Some(ProductMethod::OrganizationAttestGateway),
            "organization.attestGuest" => Some(ProductMethod::OrganizationAttestGuest),
            "shareOffers.create" => Some(ProductMethod::ShareOffersCreate),
            "shareOffers.revoke" => Some(ProductMethod::ShareOffersRevoke),
            "shareOffers.list" => Some(ProductMethod::ShareOffersList),
            "organization.link" => Some(ProductMethod::OrganizationLink),
            "organization.proveGateway" => Some(ProductMethod::OrganizationProveGateway),
            "organization.unlink" => Some(ProductMethod::OrganizationUnlink),
            "enterprise.get" => Some(ProductMethod::EnterpriseGet),
            "enterprise.leave" => Some(ProductMethod::EnterpriseLeave),
            "enterprise.getInvite" => Some(ProductMethod::EnterpriseGetInvite),
            "enterprise.getWaitingInvite" => Some(ProductMethod::EnterpriseGetWaitingInvite),
            "enterprise.join" => Some(ProductMethod::EnterpriseJoin),
            "enterprise.renewLink" => Some(ProductMethod::EnterpriseRenewLink),
            "enterprise.listInvites" => Some(ProductMethod::EnterpriseListInvites),
            "enterprise.listAdmins" => Some(ProductMethod::EnterpriseListAdmins),
            "enterprise.prepareChange" => Some(ProductMethod::EnterprisePrepareChange),
            "enterprise.createInvite" => Some(ProductMethod::EnterpriseCreateInvite),
            "enterprise.revokeInvite" => Some(ProductMethod::EnterpriseRevokeInvite),
            "enterprise.removeOrganization" => Some(ProductMethod::EnterpriseRemoveOrganization),
            "enterprise.setPolicy" => Some(ProductMethod::EnterpriseSetPolicy),
            "enterprise.setIdentity" => Some(ProductMethod::EnterpriseSetIdentity),
            "enterprise.setAdmins" => Some(ProductMethod::EnterpriseSetAdmins),
            "enterprise.renamePerson" => Some(ProductMethod::EnterpriseRenamePerson),
            "enterprise.suspendPerson" => Some(ProductMethod::EnterpriseSuspendPerson),
            "enterprise.removePerson" => Some(ProductMethod::EnterpriseRemovePerson),
            "enterprise.restorePerson" => Some(ProductMethod::EnterpriseRestorePerson),
            "enterprise.listPeople" => Some(ProductMethod::EnterpriseListPeople),
            "organization.getPolicy" => Some(ProductMethod::OrganizationGetPolicy),
            "organization.setPolicy" => Some(ProductMethod::OrganizationSetPolicy),
            "enterprise.searchPeople" => Some(ProductMethod::EnterpriseSearchPeople),
            "enterprise.listTeams" => Some(ProductMethod::EnterpriseListTeams),
            "organization.getLink" => Some(ProductMethod::OrganizationGetLink),
            "guests.refresh" => Some(ProductMethod::GuestsRefresh),
            "guests.getKey" => Some(ProductMethod::GuestsGetKey),
            "guests.dial" => Some(ProductMethod::GuestsDial),
            "guests.hangUp" => Some(ProductMethod::GuestsHangUp),
            "visitors.attest" => Some(ProductMethod::VisitorsAttest),
            "visitors.listOffers" => Some(ProductMethod::VisitorsListOffers),
            "agentProfiles.list" => Some(ProductMethod::AgentProfilesList),
            "agentProfiles.save" => Some(ProductMethod::AgentProfilesSave),
            "agentProfiles.delete" => Some(ProductMethod::AgentProfilesDelete),
            "agentProfiles.addConnector" => Some(ProductMethod::AgentProfilesAddConnector),
            "agentProfiles.removeConnector" => Some(ProductMethod::AgentProfilesRemoveConnector),
            "connectors.list" => Some(ProductMethod::ConnectorsList),
            "connectors.create" => Some(ProductMethod::ConnectorsCreate),
            "connectors.delete" => Some(ProductMethod::ConnectorsDelete),
            "connectors.authorize" => Some(ProductMethod::ConnectorsAuthorize),
            "connectors.revoke" => Some(ProductMethod::ConnectorsRevoke),
            "githubApp.get" => Some(ProductMethod::GithubAppGet),
            "githubApp.register" => Some(ProductMethod::GithubAppRegister),
            "agentAccounts.list" => Some(ProductMethod::AgentAccountsList),
            "agentAccounts.add" => Some(ProductMethod::AgentAccountsAdd),
            "agentAccounts.rename" => Some(ProductMethod::AgentAccountsRename),
            "agentAccounts.setDefault" => Some(ProductMethod::AgentAccountsSetDefault),
            "agentAccounts.setKey" => Some(ProductMethod::AgentAccountsSetKey),
            "agentAccounts.delete" => Some(ProductMethod::AgentAccountsDelete),
            "agentAccounts.getSignInCommand" => Some(ProductMethod::AgentAccountsGetSignInCommand),
            "awayKeys.list" => Some(ProductMethod::AwayKeysList),
            "awayKeys.set" => Some(ProductMethod::AwayKeysSet),
            "awayKeys.delete" => Some(ProductMethod::AwayKeysDelete),
            "awayKeys.lend" => Some(ProductMethod::AwayKeysLend),
            "sessionCopies.get" => Some(ProductMethod::SessionCopiesGet),
            "sessionCopies.add" => Some(ProductMethod::SessionCopiesAdd),
            "sessionCopies.open" => Some(ProductMethod::SessionCopiesOpen),
            "sessionCopies.close" => Some(ProductMethod::SessionCopiesClose),
            "sessionCopies.pack" => Some(ProductMethod::SessionCopiesPack),
            "sessionCopies.delete" => Some(ProductMethod::SessionCopiesDelete),
            "folderCalls.take" => Some(ProductMethod::FolderCallsTake),
            "folderCalls.answer" => Some(ProductMethod::FolderCallsAnswer),
            "sessionPlaces.list" => Some(ProductMethod::SessionPlacesList),
            "sessionPlaces.move" => Some(ProductMethod::SessionPlacesMove),
            "handovers.list" => Some(ProductMethod::HandoversList),
            "handovers.listAsks" => Some(ProductMethod::HandoversListAsks),
            "handovers.start" => Some(ProductMethod::HandoversStart),
            "handovers.accept" => Some(ProductMethod::HandoversAccept),
            "handovers.decline" => Some(ProductMethod::HandoversDecline),
            "handovers.end" => Some(ProductMethod::HandoversEnd),
            "agents.list" => Some(ProductMethod::AgentsList),
            "agents.listDetails" => Some(ProductMethod::AgentsListDetails),
            "agents.applyLaunchSources" => Some(ProductMethod::AgentsApplyLaunchSources),
            "agents.setLaunchSource" => Some(ProductMethod::AgentsSetLaunchSource),
            "agents.setNativeHooks" => Some(ProductMethod::AgentsSetNativeHooks),
            "agents.follow" => Some(ProductMethod::AgentsFollow),
            "agents.listRuntimes" => Some(ProductMethod::AgentsListRuntimes),
            "agents.checkRuntimes" => Some(ProductMethod::AgentsCheckRuntimes),
            "agents.updateRuntimes" => Some(ProductMethod::AgentsUpdateRuntimes),
            "agents.setExecutablePath" => Some(ProductMethod::AgentsSetExecutablePath),
            "agents.setEnabled" => Some(ProductMethod::AgentsSetEnabled),
            "phones.getEndpoint" => Some(ProductMethod::PhonesGetEndpoint),
            "phones.authorize" => Some(ProductMethod::PhonesAuthorize),
            "phones.getAuthorization" => Some(ProductMethod::PhonesGetAuthorization),
            "phoneAlerts.set" => Some(ProductMethod::PhoneAlertsSet),
            "phoneAlerts.remove" => Some(ProductMethod::PhoneAlertsRemove),
            "pairings.create" => Some(ProductMethod::PairingsCreate),
            "pairings.list" => Some(ProductMethod::PairingsList),
            "pairings.get" => Some(ProductMethod::PairingsGet),
            "pairings.approve" => Some(ProductMethod::PairingsApprove),
            "pairings.deny" => Some(ProductMethod::PairingsDeny),
            "pairings.cancel" => Some(ProductMethod::PairingsCancel),
            "pairings.setLinking" => Some(ProductMethod::PairingsSetLinking),
            "pairings.setTunnel" => Some(ProductMethod::PairingsSetTunnel),
            "pairings.getTunnel" => Some(ProductMethod::PairingsGetTunnel),
            "pairings.getAccountDevices" => Some(ProductMethod::PairingsGetAccountDevices),
            "pairings.setAccountDevices" => Some(ProductMethod::PairingsSetAccountDevices),
            "machines.getOverview" => Some(ProductMethod::MachinesGetOverview),
            "peerGateways.add" => Some(ProductMethod::PeerGatewaysAdd),
            "peerGateways.list" => Some(ProductMethod::PeerGatewaysList),
            "peerGateways.remove" => Some(ProductMethod::PeerGatewaysRemove),
            "peerGateways.setRelay" => Some(ProductMethod::PeerGatewaysSetRelay),
            "peerGateways.setCopied" => Some(ProductMethod::PeerGatewaysSetCopied),
            "remoteGateways.list" => Some(ProductMethod::RemoteGatewaysList),
            "remoteGateways.add" => Some(ProductMethod::RemoteGatewaysAdd),
            "remoteGateways.remove" => Some(ProductMethod::RemoteGatewaysRemove),
            "remoteGateways.getCredential" => Some(ProductMethod::RemoteGatewaysGetCredential),
            "secrets.list" => Some(ProductMethod::SecretsList),
            "secrets.set" => Some(ProductMethod::SecretsSet),
            "secrets.lend" => Some(ProductMethod::SecretsLend),
            "secrets.delete" => Some(ProductMethod::SecretsDelete),
            "vault.getStatus" => Some(ProductMethod::VaultGetStatus),
            "vault.create" => Some(ProductMethod::VaultCreate),
            "vault.unlock" => Some(ProductMethod::VaultUnlock),
            "vault.setPassphrase" => Some(ProductMethod::VaultSetPassphrase),
            "vault.createRecoveryCode" => Some(ProductMethod::VaultCreateRecoveryCode),
            "vault.confirmRecoveryCode" => Some(ProductMethod::VaultConfirmRecoveryCode),
            "vault.unlockWithRecoveryCode" => Some(ProductMethod::VaultUnlockWithRecoveryCode),
            "vault.lock" => Some(ProductMethod::VaultLock),
            "boat.getStatus" => Some(ProductMethod::BoatGetStatus),
            "boat.connect" => Some(ProductMethod::BoatConnect),
            "boat.signIn" => Some(ProductMethod::BoatSignIn),
            "boat.cancelSignIn" => Some(ProductMethod::BoatCancelSignIn),
            "boat.disconnect" => Some(ProductMethod::BoatDisconnect),
            "agent37.getStatus" => Some(ProductMethod::Agent37GetStatus),
            "agent37.connect" => Some(ProductMethod::Agent37Connect),
            "agent37.disconnect" => Some(ProductMethod::Agent37Disconnect),
            "boxes.getProvider" => Some(ProductMethod::BoxesGetProvider),
            "boxes.setProvider" => Some(ProductMethod::BoxesSetProvider),
            "machineFolders.listPlaces" => Some(ProductMethod::MachineFoldersListPlaces),
            "machineFolders.list" => Some(ProductMethod::MachineFoldersList),
            "machineFolders.search" => Some(ProductMethod::MachineFoldersSearch),
            "machineFolders.create" => Some(ProductMethod::MachineFoldersCreate),
            "awsSetup.listProfiles" => Some(ProductMethod::AwsSetupListProfiles),
            "awsSetup.begin" => Some(ProductMethod::AwsSetupBegin),
            "awsSetup.get" => Some(ProductMethod::AwsSetupGet),
            "awsSetup.plan" => Some(ProductMethod::AwsSetupPlan),
            "awsSetup.goBack" => Some(ProductMethod::AwsSetupGoBack),
            "awsSetup.approve" => Some(ProductMethod::AwsSetupApprove),
            "awsSetup.delete" => Some(ProductMethod::AwsSetupDelete),
            "awsSetup.retry" => Some(ProductMethod::AwsSetupRetry),
            "awsSetup.close" => Some(ProductMethod::AwsSetupClose),
            "awsSetup.getGateway" => Some(ProductMethod::AwsSetupGetGateway),
            "awsSetup.getTemplate" => Some(ProductMethod::AwsSetupGetTemplate),
            "awsSignIn.begin" => Some(ProductMethod::AwsSignInBegin),
            "awsSignIn.renew" => Some(ProductMethod::AwsSignInRenew),
            "awsSignIn.get" => Some(ProductMethod::AwsSignInGet),
            "awsSignIn.answer" => Some(ProductMethod::AwsSignInAnswer),
            "awsSignIn.cancel" => Some(ProductMethod::AwsSignInCancel),
            "boxes.list" => Some(ProductMethod::BoxesList),
            "boxes.create" => Some(ProductMethod::BoxesCreate),
            "boxes.ensure" => Some(ProductMethod::BoxesEnsure),
            "boxes.wake" => Some(ProductMethod::BoxesWake),
            "boxes.sleep" => Some(ProductMethod::BoxesSleep),
            "boxes.rename" => Some(ProductMethod::BoxesRename),
            "boxes.delete" => Some(ProductMethod::BoxesDelete),
            "boxes.remove" => Some(ProductMethod::BoxesRemove),
            "budgets.list" => Some(ProductMethod::BudgetsList),
            "budgets.set" => Some(ProductMethod::BudgetsSet),
            "budgets.delete" => Some(ProductMethod::BudgetsDelete),
            "usage.listModelRequests" => Some(ProductMethod::UsageListModelRequests),
            "usage.getSummary" => Some(ProductMethod::UsageGetSummary),
            "modelKeys.list" => Some(ProductMethod::ModelKeysList),
            "modelKeys.set" => Some(ProductMethod::ModelKeysSet),
            "modelKeys.delete" => Some(ProductMethod::ModelKeysDelete),
            "computeAccounts.list" => Some(ProductMethod::ComputeAccountsList),
            "computeAccounts.connect" => Some(ProductMethod::ComputeAccountsConnect),
            "computeAccounts.disconnect" => Some(ProductMethod::ComputeAccountsDisconnect),
            "computePrices.list" => Some(ProductMethod::ComputePricesList),
            "computeOffers.list" => Some(ProductMethod::ComputeOffersList),
            "computeGroups.list" => Some(ProductMethod::ComputeGroupsList),
            "computeGroups.get" => Some(ProductMethod::ComputeGroupsGet),
            "computeGroups.start" => Some(ProductMethod::ComputeGroupsStart),
            "computeGroups.stop" => Some(ProductMethod::ComputeGroupsStop),
            "computeGroups.listAddresses" => Some(ProductMethod::ComputeGroupsListAddresses),
            "computeGroups.runScript" => Some(ProductMethod::ComputeGroupsRunScript),
            "computeJobs.start" => Some(ProductMethod::ComputeJobsStart),
            "computeJobs.get" => Some(ProductMethod::ComputeJobsGet),
            "computeJobs.stop" => Some(ProductMethod::ComputeJobsStop),
            "simulators.list" => Some(ProductMethod::SimulatorsList),
            "simulators.getScreen" => Some(ProductMethod::SimulatorsGetScreen),
            "simulators.getPicture" => Some(ProductMethod::SimulatorsGetPicture),
            "simulators.watch" => Some(ProductMethod::SimulatorsWatch),
            "simulators.start" => Some(ProductMethod::SimulatorsStart),
            "simulators.stop" => Some(ProductMethod::SimulatorsStop),
            "simulators.tap" => Some(ProductMethod::SimulatorsTap),
            "simulators.drag" => Some(ProductMethod::SimulatorsDrag),
            "simulators.type" => Some(ProductMethod::SimulatorsType),
            "simulators.press" => Some(ProductMethod::SimulatorsPress),
            "simulators.install" => Some(ProductMethod::SimulatorsInstall),
            "simulators.cancelInstall" => Some(ProductMethod::SimulatorsCancelInstall),
            "sessions.create" => Some(ProductMethod::SessionsCreate),
            "sessions.get" => Some(ProductMethod::SessionsGet),
            "sessions.getRecordsHead" => Some(ProductMethod::SessionsGetRecordsHead),
            "sessions.listRecords" => Some(ProductMethod::SessionsListRecords),
            "sessions.list" => Some(ProductMethod::SessionsList),
            "sessions.listAll" => Some(ProductMethod::SessionsListAll),
            "sessions.send" => Some(ProductMethod::SessionsSend),
            "sessions.steer" => Some(ProductMethod::SessionsSteer),
            "turns.remove" => Some(ProductMethod::TurnsRemove),
            "turns.stop" => Some(ProductMethod::TurnsStop),
            "sessions.getReceipt" => Some(ProductMethod::SessionsGetReceipt),
            "sessions.addNote" => Some(ProductMethod::SessionsAddNote),
            "sessions.getNote" => Some(ProductMethod::SessionsGetNote),
            "reviews.answer" => Some(ProductMethod::ReviewsAnswer),
            "reviews.read" => Some(ProductMethod::ReviewsRead),
            "questions.read" => Some(ProductMethod::QuestionsRead),
            "questions.answer" => Some(ProductMethod::QuestionsAnswer),
            "reviews.cancel" => Some(ProductMethod::ReviewsCancel),
            "sessions.close" => Some(ProductMethod::SessionsClose),
            "sessions.archive" => Some(ProductMethod::SessionsArchive),
            "sessions.unarchive" => Some(ProductMethod::SessionsUnarchive),
            "sessions.setCompanion" => Some(ProductMethod::SessionsSetCompanion),
            "sessions.removeCompanion" => Some(ProductMethod::SessionsRemoveCompanion),
            "sessions.rename" => Some(ProductMethod::SessionsRename),
            "sessions.listDecisions" => Some(ProductMethod::SessionsListDecisions),
            "decisions.setAutoPick" => Some(ProductMethod::DecisionsSetAutoPick),
            "decisions.explain" => Some(ProductMethod::DecisionsExplain),
            "decisions.listSettled" => Some(ProductMethod::DecisionsListSettled),
            "decisions.getOverview" => Some(ProductMethod::DecisionsGetOverview),
            "decisions.getHelper" => Some(ProductMethod::DecisionsGetHelper),
            "decisions.setHelper" => Some(ProductMethod::DecisionsSetHelper),
            "decisions.getHelperQueue" => Some(ProductMethod::DecisionsGetHelperQueue),
            "decisions.showAnyway" => Some(ProductMethod::DecisionsShowAnyway),
            "decisions.deleteHelperNote" => Some(ProductMethod::DecisionsDeleteHelperNote),
            "projects.listRules" => Some(ProductMethod::ProjectsListRules),
            "projects.changeRule" => Some(ProductMethod::ProjectsChangeRule),
            "sessions.delete" => Some(ProductMethod::SessionsDelete),
            "sessions.reorderTurns" => Some(ProductMethod::SessionsReorderTurns),
            "attachments.beginUpload" => Some(ProductMethod::AttachmentsBeginUpload),
            "attachments.writeUpload" => Some(ProductMethod::AttachmentsWriteUpload),
            "sessions.setApprovalMode" => Some(ProductMethod::SessionsSetApprovalMode),
            "sessions.getCatalogHead" => Some(ProductMethod::SessionsGetCatalogHead),
            "sessions.listCatalog" => Some(ProductMethod::SessionsListCatalog),
            "sessions.getCatalogEntry" => Some(ProductMethod::SessionsGetCatalogEntry),
            "sessions.followView" => Some(ProductMethod::SessionsFollowView),
            "turns.followView" => Some(ProductMethod::TurnsFollowView),
            "sessions.followList" => Some(ProductMethod::SessionsFollowList),
            "permissionRules.list" => Some(ProductMethod::PermissionRulesList),
            "permissionRules.revoke" => Some(ProductMethod::PermissionRulesRevoke),
            "projects.create" => Some(ProductMethod::ProjectsCreate),
            "projects.list" => Some(ProductMethod::ProjectsList),
            "projects.setCoordinator" => Some(ProductMethod::ProjectsSetCoordinator),
            "projects.setDefaults" => Some(ProductMethod::ProjectsSetDefaults),
            "projects.setHome" => Some(ProductMethod::ProjectsSetHome),
            "projects.packFolder" => Some(ProductMethod::ProjectsPackFolder),
            "projects.readFolderPack" => Some(ProductMethod::ProjectsReadFolderPack),
            "projects.getIcon" => Some(ProductMethod::ProjectsGetIcon),
            "projects.writeFolderPack" => Some(ProductMethod::ProjectsWriteFolderPack),
            "replyStyles.get" => Some(ProductMethod::ReplyStylesGet),
            "replyStyles.set" => Some(ProductMethod::ReplyStylesSet),
            "stepAgents.get" => Some(ProductMethod::StepAgentsGet),
            "stepAgents.set" => Some(ProductMethod::StepAgentsSet),
            "sessions.follow" => Some(ProductMethod::SessionsFollow),
            "sessions.getEarlier" => Some(ProductMethod::SessionsGetEarlier),
            "sessions.getIdentity" => Some(ProductMethod::SessionsGetIdentity),
            "sessions.getTranscript" => Some(ProductMethod::SessionsGetTranscript),
            "sessions.searchTranscript" => Some(ProductMethod::SessionsSearchTranscript),
            "attachments.read" => Some(ProductMethod::AttachmentsRead),
            "sessions.getActiveTurn" => Some(ProductMethod::SessionsGetActiveTurn),
            "sessions.setModel" => Some(ProductMethod::SessionsSetModel),
            "sessions.setAgent" => Some(ProductMethod::SessionsSetAgent),
            "sessions.startFresh" => Some(ProductMethod::SessionsStartFresh),
            "sessions.fork" => Some(ProductMethod::SessionsFork),
            "sessions.getWebhookCursor" => Some(ProductMethod::SessionsGetWebhookCursor),
            "sessions.resetWebhookCursor" => Some(ProductMethod::SessionsResetWebhookCursor),
            "sessions.resetSandbox" => Some(ProductMethod::SessionsResetSandbox),
            "voice.getStatus" => Some(ProductMethod::VoiceGetStatus),
            "voice.setKey" => Some(ProductMethod::VoiceSetKey),
            "voice.deleteKey" => Some(ProductMethod::VoiceDeleteKey),
            "voice.startCall" => Some(ProductMethod::VoiceStartCall),
            "voice.callTool" => Some(ProductMethod::VoiceCallTool),
            "voice.renewCall" => Some(ProductMethod::VoiceRenewCall),
            "voice.endCall" => Some(ProductMethod::VoiceEndCall),
            "changes.list" => Some(ProductMethod::ChangesList),
            "changes.readFile" => Some(ProductMethod::ChangesReadFile),
            "changes.getGuide" => Some(ProductMethod::ChangesGetGuide),
            "pullGuides.get" => Some(ProductMethod::PullGuidesGet),
            "changes.setGuide" => Some(ProductMethod::ChangesSetGuide),
            "projectFiles.list" => Some(ProductMethod::ProjectFilesList),
            "projectFiles.search" => Some(ProductMethod::ProjectFilesSearch),
            "projectFiles.read" => Some(ProductMethod::ProjectFilesRead),
            "projectFiles.getBranch" => Some(ProductMethod::ProjectFilesGetBranch),
            "projects.listBranches" => Some(ProductMethod::ProjectsListBranches),
            "sessions.setProfile" => Some(ProductMethod::SessionsSetProfile),
            "issueProviders.closeIssue" => Some(ProductMethod::IssueProvidersCloseIssue),
            "issueProviders.check" => Some(ProductMethod::IssueProvidersCheck),
            "artifacts.read" => Some(ProductMethod::ArtifactsRead),
            "artifacts.get" => Some(ProductMethod::ArtifactsGet),
            "artifacts.listVersions" => Some(ProductMethod::ArtifactsListVersions),
            "artifacts.list" => Some(ProductMethod::ArtifactsList),
            "artifacts.markOpened" => Some(ProductMethod::ArtifactsMarkOpened),
            "artifacts.addVersion" => Some(ProductMethod::ArtifactsAddVersion),
            "artifacts.create" => Some(ProductMethod::ArtifactsCreate),
            "records.list" => Some(ProductMethod::RecordsList),
            "records.follow" => Some(ProductMethod::RecordsFollow),
            "records.get" => Some(ProductMethod::RecordsGet),
            "records.set" => Some(ProductMethod::RecordsSet),
            "records.delete" => Some(ProductMethod::RecordsDelete),
            "artifacts.listComments" => Some(ProductMethod::ArtifactsListComments),
            "artifacts.listReplies" => Some(ProductMethod::ArtifactsListReplies),
            "artifacts.addComment" => Some(ProductMethod::ArtifactsAddComment),
            "artifacts.addReply" => Some(ProductMethod::ArtifactsAddReply),
            "artifacts.resolveComment" => Some(ProductMethod::ArtifactsResolveComment),
            "mcpApps.callTool" => Some(ProductMethod::McpAppsCallTool),
            "mcpApps.getResource" => Some(ProductMethod::McpAppsGetResource),
            "mcpApps.release" => Some(ProductMethod::McpAppsRelease),
            "mcpApps.sendMessage" => Some(ProductMethod::McpAppsSendMessage),
            "mcpApps.setModelContext" => Some(ProductMethod::McpAppsSetModelContext),
            "mcpServers.list" => Some(ProductMethod::McpServersList),
            "mcpServers.save" => Some(ProductMethod::McpServersSave),
            "mcpServers.delete" => Some(ProductMethod::McpServersDelete),
            "mcpServers.check" => Some(ProductMethod::McpServersCheck),
            "mcpServers.authorize" => Some(ProductMethod::McpServersAuthorize),
            "mcpServers.revoke" => Some(ProductMethod::McpServersRevoke),
            "plugins.listTrusted" => Some(ProductMethod::PluginsListTrusted),
            "plugins.revokeTrust" => Some(ProductMethod::PluginsRevokeTrust),
            "plugins.createStarter" => Some(ProductMethod::PluginsCreateStarter),
            "plugins.review" => Some(ProductMethod::PluginsReview),
            "plugins.install" => Some(ProductMethod::PluginsInstall),
            "plugins.update" => Some(ProductMethod::PluginsUpdate),
            "plugins.list" => Some(ProductMethod::PluginsList),
            "plugins.getPackage" => Some(ProductMethod::PluginsGetPackage),
            "plugins.listCatalog" => Some(ProductMethod::PluginsListCatalog),
            "plugins.getCatalogPackage" => Some(ProductMethod::PluginsGetCatalogPackage),
            "plugins.uninstall" => Some(ProductMethod::PluginsUninstall),
            "plugins.setVersionApproved" => Some(ProductMethod::PluginsSetVersionApproved),
            "plugins.setSourceBlocked" => Some(ProductMethod::PluginsSetSourceBlocked),
            "plugins.setPinned" => Some(ProductMethod::PluginsSetPinned),
            "plugins.getPermissions" => Some(ProductMethod::PluginsGetPermissions),
            "plugins.setPermission" => Some(ProductMethod::PluginsSetPermission),
            "plugins.issueCredential" => Some(ProductMethod::PluginsIssueCredential),
            "plugins.revokeCredentials" => Some(ProductMethod::PluginsRevokeCredentials),
            "plugins.stopSessions" => Some(ProductMethod::PluginsStopSessions),
            "plugins.beginTransfer" => Some(ProductMethod::PluginsBeginTransfer),
            "plugins.writeTransfer" => Some(ProductMethod::PluginsWriteTransfer),
            "plugins.readTransfer" => Some(ProductMethod::PluginsReadTransfer),
            "github.setLiveEvents" => Some(ProductMethod::GithubSetLiveEvents),
            "github.getStatus" => Some(ProductMethod::GithubGetStatus),
            "github.connect" => Some(ProductMethod::GithubConnect),
            "github.cancelConnect" => Some(ProductMethod::GithubCancelConnect),
            "github.disconnect" => Some(ProductMethod::GithubDisconnect),
            "github.listRepositories" => Some(ProductMethod::GithubListRepositories),
            "github.getFeed" => Some(ProductMethod::GithubGetFeed),
            "github.listIssues" => Some(ProductMethod::GithubListIssues),
            "github.getDescription" => Some(ProductMethod::GithubGetDescription),
            "github.getPull" => Some(ProductMethod::GithubGetPull),
            "github.listPullFiles" => Some(ProductMethod::GithubListPullFiles),
            "github.mergePull" => Some(ProductMethod::GithubMergePull),
            "github.createIssue" => Some(ProductMethod::GithubCreateIssue),
            "github.listComments" => Some(ProductMethod::GithubListComments),
            "github.addComment" => Some(ProductMethod::GithubAddComment),
            "github.addReaction" => Some(ProductMethod::GithubAddReaction),
            "github.removeReaction" => Some(ProductMethod::GithubRemoveReaction),
            "issues.create" => Some(ProductMethod::IssuesCreate),
            "issues.list" => Some(ProductMethod::IssuesList),
            "issues.get" => Some(ProductMethod::IssuesGet),
            "issues.openSlot" => Some(ProductMethod::IssuesOpenSlot),
            "issues.callSlot" => Some(ProductMethod::IssuesCallSlot),
            "issues.closeSlot" => Some(ProductMethod::IssuesCloseSlot),
            "issues.getText" => Some(ProductMethod::IssuesGetText),
            "issues.update" => Some(ProductMethod::IssuesUpdate),
            "issues.setStatus" => Some(ProductMethod::IssuesSetStatus),
            "issues.setLead" => Some(ProductMethod::IssuesSetLead),
            "issues.setHelper" => Some(ProductMethod::IssuesSetHelper),
            "issues.addComment" => Some(ProductMethod::IssuesAddComment),
            "issues.setExternalLink" => Some(ProductMethod::IssuesSetExternalLink),
            "issues.getSource" => Some(ProductMethod::IssuesGetSource),
            "issues.setSource" => Some(ProductMethod::IssuesSetSource),
            "issues.syncSource" => Some(ProductMethod::IssuesSyncSource),
            "issues.getGithub" => Some(ProductMethod::IssuesGetGithub),
            "issues.follow" => Some(ProductMethod::IssuesFollow),
            "issues.listChildren" => Some(ProductMethod::IssuesListChildren),
            "artifacts.createBlank" => Some(ProductMethod::ArtifactsCreateBlank),
            "artifacts.rename" => Some(ProductMethod::ArtifactsRename),
            "artifacts.move" => Some(ProductMethod::ArtifactsMove),
            "artifacts.delete" => Some(ProductMethod::ArtifactsDelete),
            "artifacts.listSessions" => Some(ProductMethod::ArtifactsListSessions),
            "artifacts.linkSession" => Some(ProductMethod::ArtifactsLinkSession),
            "artifacts.unlinkSession" => Some(ProductMethod::ArtifactsUnlinkSession),
            "artifacts.follow" => Some(ProductMethod::ArtifactsFollow),
            "folders.list" => Some(ProductMethod::FoldersList),
            "folders.create" => Some(ProductMethod::FoldersCreate),
            "folders.rename" => Some(ProductMethod::FoldersRename),
            "folders.move" => Some(ProductMethod::FoldersMove),
            "folders.delete" => Some(ProductMethod::FoldersDelete),
            "workflows.list" => Some(ProductMethod::WorkflowsList),
            "workflows.followList" => Some(ProductMethod::WorkflowsFollowList),
            "workflows.get" => Some(ProductMethod::WorkflowsGet),
            "workflows.save" => Some(ProductMethod::WorkflowsSave),
            "workflows.delete" => Some(ProductMethod::WorkflowsDelete),
            "workflows.runScript" => Some(ProductMethod::WorkflowsRunScript),
            "workflowRuns.list" => Some(ProductMethod::WorkflowRunsList),
            "workflowRuns.followList" => Some(ProductMethod::WorkflowRunsFollowList),
            "workflowRuns.get" => Some(ProductMethod::WorkflowRunsGet),
            "workflowRuns.followView" => Some(ProductMethod::WorkflowRunsFollowView),
            "workflowRuns.getStep" => Some(ProductMethod::WorkflowRunsGetStep),
            "workflowRuns.start" => Some(ProductMethod::WorkflowRunsStart),
            "workflowRuns.answer" => Some(ProductMethod::WorkflowRunsAnswer),
            "workflowRuns.stop" => Some(ProductMethod::WorkflowRunsStop),
            "workflowRuns.retry" => Some(ProductMethod::WorkflowRunsRetry),
            "cloud.getStatus" => Some(ProductMethod::CloudGetStatus),
            "cloud.signIn" => Some(ProductMethod::CloudSignIn),
            "cloud.cancelSignIn" => Some(ProductMethod::CloudCancelSignIn),
            "cloud.disconnect" => Some(ProductMethod::CloudDisconnect),
            "webhooks.list" => Some(ProductMethod::WebhooksList),
            "webhooks.create" => Some(ProductMethod::WebhooksCreate),
            "webhooks.setSigningSecret" => Some(ProductMethod::WebhooksSetSigningSecret),
            "webhooks.revoke" => Some(ProductMethod::WebhooksRevoke),
            "webhooks.listDeadLetters" => Some(ProductMethod::WebhooksListDeadLetters),
            "webhooks.removeDeadLetter" => Some(ProductMethod::WebhooksRemoveDeadLetter),
            "docs.join" => Some(ProductMethod::DocsJoin),
            "docs.keep" => Some(ProductMethod::DocsKeep),
            "docs.getPersonKey" => Some(ProductMethod::DocsGetPersonKey),
            "docs.getPart" => Some(ProductMethod::DocsGetPart),
            "docs.change" => Some(ProductMethod::DocsChange),
            "docs.setPresence" => Some(ProductMethod::DocsSetPresence),
            "docs.saveVersion" => Some(ProductMethod::DocsSaveVersion),
            "docs.leave" => Some(ProductMethod::DocsLeave),
            "pages.list" => Some(ProductMethod::PagesList),
            "pages.findByArtifact" => Some(ProductMethod::PagesFindByArtifact),
            "pages.get" => Some(ProductMethod::PagesGet),
            "pages.listReleases" => Some(ProductMethod::PagesListReleases),
            "pages.listSaves" => Some(ProductMethod::PagesListSaves),
            "pages.listVisits" => Some(ProductMethod::PagesListVisits),
            "pages.publish" => Some(ProductMethod::PagesPublish),
            "pages.restoreRelease" => Some(ProductMethod::PagesRestoreRelease),
            "pages.restoreSave" => Some(ProductMethod::PagesRestoreSave),
            "pages.setAccess" => Some(ProductMethod::PagesSetAccess),
            "pages.replaceLink" => Some(ProductMethod::PagesReplaceLink),
            "pages.setOptions" => Some(ProductMethod::PagesSetOptions),
            "pages.setLive" => Some(ProductMethod::PagesSetLive),
            "pages.setServerUnlock" => Some(ProductMethod::PagesSetServerUnlock),
            "pages.unpublish" => Some(ProductMethod::PagesUnpublish),
            "pages.delete" => Some(ProductMethod::PagesDelete),
            "pages.invite" => Some(ProductMethod::PagesInvite),
            "pages.setRole" => Some(ProductMethod::PagesSetRole),
            "pages.removePerson" => Some(ProductMethod::PagesRemovePerson),
            "pages.publishDraft" => Some(ProductMethod::PagesPublishDraft),
            "pages.closeDraft" => Some(ProductMethod::PagesCloseDraft),
            "pages.listPeople" => Some(ProductMethod::PagesListPeople),
            "pages.copy" => Some(ProductMethod::PagesCopy),
            "pages.createArtifact" => Some(ProductMethod::PagesCreateArtifact),
            "pages.getStanding" => Some(ProductMethod::PagesGetStanding),
            "copies.getStatus" => Some(ProductMethod::CopiesGetStatus),
            "copies.set" => Some(ProductMethod::CopiesSet),
            "copies.setArtifact" => Some(ProductMethod::CopiesSetArtifact),
            "copies.listComputers" => Some(ProductMethod::CopiesListComputers),
            "copies.list" => Some(ProductMethod::CopiesList),
            "copies.find" => Some(ProductMethod::CopiesFind),
            "copies.read" => Some(ProductMethod::CopiesRead),
            "accountKey.getStatus" => Some(ProductMethod::AccountKeyGetStatus),
            "accountKey.create" => Some(ProductMethod::AccountKeyCreate),
            "accountKey.requestApproval" => Some(ProductMethod::AccountKeyRequestApproval),
            "accountKey.confirmRequest" => Some(ProductMethod::AccountKeyConfirmRequest),
            "accountKey.cancelRequest" => Some(ProductMethod::AccountKeyCancelRequest),
            "accountKey.listApprovals" => Some(ProductMethod::AccountKeyListApprovals),
            "accountKey.approve" => Some(ProductMethod::AccountKeyApprove),
            "accountKey.deny" => Some(ProductMethod::AccountKeyDeny),
            "accountKey.recover" => Some(ProductMethod::AccountKeyRecover),
            "accountKey.recoverWithNessa" => Some(ProductMethod::AccountKeyRecoverWithNessa),
            "accountKey.listDevices" => Some(ProductMethod::AccountKeyListDevices),
            "accountKey.removeDevice" => Some(ProductMethod::AccountKeyRemoveDevice),
            "accountKey.signOutDevice" => Some(ProductMethod::AccountKeySignOutDevice),
            "accountKey.replaceCode" => Some(ProductMethod::AccountKeyReplaceCode),
            "accountKey.acceptReplaced" => Some(ProductMethod::AccountKeyAcceptReplaced),
            "accountKey.startOver" => Some(ProductMethod::AccountKeyStartOver),
            "accountKey.setServerAccess" => Some(ProductMethod::AccountKeySetServerAccess),
            "accountKey.setNessaHelp" => Some(ProductMethod::AccountKeySetNessaHelp),
            "accountKey.listUnlocks" => Some(ProductMethod::AccountKeyListUnlocks),
            "cloud.getUsage" => Some(ProductMethod::CloudGetUsage),
            "connection.authenticate" => Some(ProductMethod::ConnectionAuthenticate),
            "connection.get" => Some(ProductMethod::ConnectionGet),
            "connection.refresh" => Some(ProductMethod::ConnectionRefresh),
            "gateway.getHealth" => Some(ProductMethod::GatewayGetHealth),
            "gateway.getReach" => Some(ProductMethod::GatewayGetReach),
            "gateway.getActivity" => Some(ProductMethod::GatewayGetActivity),
            "gateway.drain" => Some(ProductMethod::GatewayDrain),
            "gateway.reopen" => Some(ProductMethod::GatewayReopen),
            "window.openTab" => Some(ProductMethod::WindowOpenTab),
            "window.show" => Some(ProductMethod::WindowShow),
            "follows.stop" => Some(ProductMethod::FollowsStop),
            "gateway.setAutoContinue" => Some(ProductMethod::GatewaySetAutoContinue),
            "window.publish" => Some(ProductMethod::WindowPublish),
            "window.answer" => Some(ProductMethod::WindowAnswer),
            "window.get" => Some(ProductMethod::WindowGet),
            "window.arrange" => Some(ProductMethod::WindowArrange),
            "window.closePane" => Some(ProductMethod::WindowClosePane),
            "previews.open" => Some(ProductMethod::PreviewsOpen),
            "terminals.open" => Some(ProductMethod::TerminalsOpen),
            "terminals.list" => Some(ProductMethod::TerminalsList),
            "terminals.attach" => Some(ProductMethod::TerminalsAttach),
            "terminals.focus" => Some(ProductMethod::TerminalsFocus),
            "terminals.fit" => Some(ProductMethod::TerminalsFit),
            "terminals.detach" => Some(ProductMethod::TerminalsDetach),
            "terminals.write" => Some(ProductMethod::TerminalsWrite),
            "terminals.getHistory" => Some(ProductMethod::TerminalsGetHistory),
            "terminals.getText" => Some(ProductMethod::TerminalsGetText),
            "terminals.close" => Some(ProductMethod::TerminalsClose),
            "terminals.rename" => Some(ProductMethod::TerminalsRename),
            "terminals.getResumeSettings" => Some(ProductMethod::TerminalsGetResumeSettings),
            "terminals.setResumeSettings" => Some(ProductMethod::TerminalsSetResumeSettings),
            "terminals.deleteSaved" => Some(ProductMethod::TerminalsDeleteSaved),
            "localPages.request" => Some(ProductMethod::LocalPagesRequest),
            "localPages.read" => Some(ProductMethod::LocalPagesRead),
            "window.publishBrowserPages" => Some(ProductMethod::WindowPublishBrowserPages),
            "browserPages.list" => Some(ProductMethod::BrowserPagesList),
            "bookmarks.list" => Some(ProductMethod::BookmarksList),
            "bookmarks.follow" => Some(ProductMethod::BookmarksFollow),
            "bookmarks.change" => Some(ProductMethod::BookmarksChange),
            _ => None,
        }
    }

    pub const fn as_str(self) -> &'static str {
        match self {
            ProductMethod::CredentialsIssue => "credentials.issue",
            ProductMethod::CredentialsIssueForWindow => "credentials.issueForWindow",
            ProductMethod::CredentialsList => "credentials.list",
            ProductMethod::CredentialsRevoke => "credentials.revoke",
            ProductMethod::GroupsList => "groups.list",
            ProductMethod::GroupsListMembers => "groups.listMembers",
            ProductMethod::GroupsCreate => "groups.create",
            ProductMethod::PeopleRename => "people.rename",
            ProductMethod::OrganizationGetMembershipSource => "organization.getMembershipSource",
            ProductMethod::InvitesCreate => "invites.create",
            ProductMethod::InvitesList => "invites.list",
            ProductMethod::InvitesRevoke => "invites.revoke",
            ProductMethod::PeopleRemove => "people.remove",
            ProductMethod::PeopleRestore => "people.restore",
            ProductMethod::PeopleSetRole => "people.setRole",
            ProductMethod::GroupsRename => "groups.rename",
            ProductMethod::GroupsMove => "groups.move",
            ProductMethod::GroupsDelete => "groups.delete",
            ProductMethod::GroupsAddMember => "groups.addMember",
            ProductMethod::GroupsRemoveMember => "groups.removeMember",
            ProductMethod::CredentialsCreateLoginCode => "credentials.createLoginCode",
            ProductMethod::GrantsFollow => "grants.follow",
            ProductMethod::GrantsSet => "grants.set",
            ProductMethod::GrantsRevoke => "grants.revoke",
            ProductMethod::GrantsList => "grants.list",
            ProductMethod::LinkedFoldersAdd => "linkedFolders.add",
            ProductMethod::LinkedFoldersRemove => "linkedFolders.remove",
            ProductMethod::LinkedFoldersList => "linkedFolders.list",
            ProductMethod::FolderAsksAnswer => "folderAsks.answer",
            ProductMethod::FolderGrantsSet => "folderGrants.set",
            ProductMethod::FolderGrantsRevoke => "folderGrants.revoke",
            ProductMethod::FolderGrantsList => "folderGrants.list",
            ProductMethod::OwnersSet => "owners.set",
            ProductMethod::OwnersList => "owners.list",
            ProductMethod::OwnersListPeople => "owners.listPeople",
            ProductMethod::SharesSet => "shares.set",
            ProductMethod::SharesRevoke => "shares.revoke",
            ProductMethod::SharesList => "shares.list",
            ProductMethod::SharesListReceived => "shares.listReceived",
            ProductMethod::SharesListSessions => "shares.listSessions",
            ProductMethod::SharesGetCandidates => "shares.getCandidates",
            ProductMethod::OrganizationListKeys => "organization.listKeys",
            ProductMethod::OrganizationAttestGateway => "organization.attestGateway",
            ProductMethod::OrganizationAttestGuest => "organization.attestGuest",
            ProductMethod::ShareOffersCreate => "shareOffers.create",
            ProductMethod::ShareOffersRevoke => "shareOffers.revoke",
            ProductMethod::ShareOffersList => "shareOffers.list",
            ProductMethod::OrganizationLink => "organization.link",
            ProductMethod::OrganizationProveGateway => "organization.proveGateway",
            ProductMethod::OrganizationUnlink => "organization.unlink",
            ProductMethod::EnterpriseGet => "enterprise.get",
            ProductMethod::EnterpriseLeave => "enterprise.leave",
            ProductMethod::EnterpriseGetInvite => "enterprise.getInvite",
            ProductMethod::EnterpriseGetWaitingInvite => "enterprise.getWaitingInvite",
            ProductMethod::EnterpriseJoin => "enterprise.join",
            ProductMethod::EnterpriseRenewLink => "enterprise.renewLink",
            ProductMethod::EnterpriseListInvites => "enterprise.listInvites",
            ProductMethod::EnterpriseListAdmins => "enterprise.listAdmins",
            ProductMethod::EnterprisePrepareChange => "enterprise.prepareChange",
            ProductMethod::EnterpriseCreateInvite => "enterprise.createInvite",
            ProductMethod::EnterpriseRevokeInvite => "enterprise.revokeInvite",
            ProductMethod::EnterpriseRemoveOrganization => "enterprise.removeOrganization",
            ProductMethod::EnterpriseSetPolicy => "enterprise.setPolicy",
            ProductMethod::EnterpriseSetIdentity => "enterprise.setIdentity",
            ProductMethod::EnterpriseSetAdmins => "enterprise.setAdmins",
            ProductMethod::EnterpriseRenamePerson => "enterprise.renamePerson",
            ProductMethod::EnterpriseSuspendPerson => "enterprise.suspendPerson",
            ProductMethod::EnterpriseRemovePerson => "enterprise.removePerson",
            ProductMethod::EnterpriseRestorePerson => "enterprise.restorePerson",
            ProductMethod::EnterpriseListPeople => "enterprise.listPeople",
            ProductMethod::OrganizationGetPolicy => "organization.getPolicy",
            ProductMethod::OrganizationSetPolicy => "organization.setPolicy",
            ProductMethod::EnterpriseSearchPeople => "enterprise.searchPeople",
            ProductMethod::EnterpriseListTeams => "enterprise.listTeams",
            ProductMethod::OrganizationGetLink => "organization.getLink",
            ProductMethod::GuestsRefresh => "guests.refresh",
            ProductMethod::GuestsGetKey => "guests.getKey",
            ProductMethod::GuestsDial => "guests.dial",
            ProductMethod::GuestsHangUp => "guests.hangUp",
            ProductMethod::VisitorsAttest => "visitors.attest",
            ProductMethod::VisitorsListOffers => "visitors.listOffers",
            ProductMethod::AgentProfilesList => "agentProfiles.list",
            ProductMethod::AgentProfilesSave => "agentProfiles.save",
            ProductMethod::AgentProfilesDelete => "agentProfiles.delete",
            ProductMethod::AgentProfilesAddConnector => "agentProfiles.addConnector",
            ProductMethod::AgentProfilesRemoveConnector => "agentProfiles.removeConnector",
            ProductMethod::ConnectorsList => "connectors.list",
            ProductMethod::ConnectorsCreate => "connectors.create",
            ProductMethod::ConnectorsDelete => "connectors.delete",
            ProductMethod::ConnectorsAuthorize => "connectors.authorize",
            ProductMethod::ConnectorsRevoke => "connectors.revoke",
            ProductMethod::GithubAppGet => "githubApp.get",
            ProductMethod::GithubAppRegister => "githubApp.register",
            ProductMethod::AgentAccountsList => "agentAccounts.list",
            ProductMethod::AgentAccountsAdd => "agentAccounts.add",
            ProductMethod::AgentAccountsRename => "agentAccounts.rename",
            ProductMethod::AgentAccountsSetDefault => "agentAccounts.setDefault",
            ProductMethod::AgentAccountsSetKey => "agentAccounts.setKey",
            ProductMethod::AgentAccountsDelete => "agentAccounts.delete",
            ProductMethod::AgentAccountsGetSignInCommand => "agentAccounts.getSignInCommand",
            ProductMethod::AwayKeysList => "awayKeys.list",
            ProductMethod::AwayKeysSet => "awayKeys.set",
            ProductMethod::AwayKeysDelete => "awayKeys.delete",
            ProductMethod::AwayKeysLend => "awayKeys.lend",
            ProductMethod::SessionCopiesGet => "sessionCopies.get",
            ProductMethod::SessionCopiesAdd => "sessionCopies.add",
            ProductMethod::SessionCopiesOpen => "sessionCopies.open",
            ProductMethod::SessionCopiesClose => "sessionCopies.close",
            ProductMethod::SessionCopiesPack => "sessionCopies.pack",
            ProductMethod::SessionCopiesDelete => "sessionCopies.delete",
            ProductMethod::FolderCallsTake => "folderCalls.take",
            ProductMethod::FolderCallsAnswer => "folderCalls.answer",
            ProductMethod::SessionPlacesList => "sessionPlaces.list",
            ProductMethod::SessionPlacesMove => "sessionPlaces.move",
            ProductMethod::HandoversList => "handovers.list",
            ProductMethod::HandoversListAsks => "handovers.listAsks",
            ProductMethod::HandoversStart => "handovers.start",
            ProductMethod::HandoversAccept => "handovers.accept",
            ProductMethod::HandoversDecline => "handovers.decline",
            ProductMethod::HandoversEnd => "handovers.end",
            ProductMethod::AgentsList => "agents.list",
            ProductMethod::AgentsListDetails => "agents.listDetails",
            ProductMethod::AgentsApplyLaunchSources => "agents.applyLaunchSources",
            ProductMethod::AgentsSetLaunchSource => "agents.setLaunchSource",
            ProductMethod::AgentsSetNativeHooks => "agents.setNativeHooks",
            ProductMethod::AgentsFollow => "agents.follow",
            ProductMethod::AgentsListRuntimes => "agents.listRuntimes",
            ProductMethod::AgentsCheckRuntimes => "agents.checkRuntimes",
            ProductMethod::AgentsUpdateRuntimes => "agents.updateRuntimes",
            ProductMethod::AgentsSetExecutablePath => "agents.setExecutablePath",
            ProductMethod::AgentsSetEnabled => "agents.setEnabled",
            ProductMethod::PhonesGetEndpoint => "phones.getEndpoint",
            ProductMethod::PhonesAuthorize => "phones.authorize",
            ProductMethod::PhonesGetAuthorization => "phones.getAuthorization",
            ProductMethod::PhoneAlertsSet => "phoneAlerts.set",
            ProductMethod::PhoneAlertsRemove => "phoneAlerts.remove",
            ProductMethod::PairingsCreate => "pairings.create",
            ProductMethod::PairingsList => "pairings.list",
            ProductMethod::PairingsGet => "pairings.get",
            ProductMethod::PairingsApprove => "pairings.approve",
            ProductMethod::PairingsDeny => "pairings.deny",
            ProductMethod::PairingsCancel => "pairings.cancel",
            ProductMethod::PairingsSetLinking => "pairings.setLinking",
            ProductMethod::PairingsSetTunnel => "pairings.setTunnel",
            ProductMethod::PairingsGetTunnel => "pairings.getTunnel",
            ProductMethod::PairingsGetAccountDevices => "pairings.getAccountDevices",
            ProductMethod::PairingsSetAccountDevices => "pairings.setAccountDevices",
            ProductMethod::MachinesGetOverview => "machines.getOverview",
            ProductMethod::PeerGatewaysAdd => "peerGateways.add",
            ProductMethod::PeerGatewaysList => "peerGateways.list",
            ProductMethod::PeerGatewaysRemove => "peerGateways.remove",
            ProductMethod::PeerGatewaysSetRelay => "peerGateways.setRelay",
            ProductMethod::PeerGatewaysSetCopied => "peerGateways.setCopied",
            ProductMethod::RemoteGatewaysList => "remoteGateways.list",
            ProductMethod::RemoteGatewaysAdd => "remoteGateways.add",
            ProductMethod::RemoteGatewaysRemove => "remoteGateways.remove",
            ProductMethod::RemoteGatewaysGetCredential => "remoteGateways.getCredential",
            ProductMethod::SecretsList => "secrets.list",
            ProductMethod::SecretsSet => "secrets.set",
            ProductMethod::SecretsLend => "secrets.lend",
            ProductMethod::SecretsDelete => "secrets.delete",
            ProductMethod::VaultGetStatus => "vault.getStatus",
            ProductMethod::VaultCreate => "vault.create",
            ProductMethod::VaultUnlock => "vault.unlock",
            ProductMethod::VaultSetPassphrase => "vault.setPassphrase",
            ProductMethod::VaultCreateRecoveryCode => "vault.createRecoveryCode",
            ProductMethod::VaultConfirmRecoveryCode => "vault.confirmRecoveryCode",
            ProductMethod::VaultUnlockWithRecoveryCode => "vault.unlockWithRecoveryCode",
            ProductMethod::VaultLock => "vault.lock",
            ProductMethod::BoatGetStatus => "boat.getStatus",
            ProductMethod::BoatConnect => "boat.connect",
            ProductMethod::BoatSignIn => "boat.signIn",
            ProductMethod::BoatCancelSignIn => "boat.cancelSignIn",
            ProductMethod::BoatDisconnect => "boat.disconnect",
            ProductMethod::Agent37GetStatus => "agent37.getStatus",
            ProductMethod::Agent37Connect => "agent37.connect",
            ProductMethod::Agent37Disconnect => "agent37.disconnect",
            ProductMethod::BoxesGetProvider => "boxes.getProvider",
            ProductMethod::BoxesSetProvider => "boxes.setProvider",
            ProductMethod::MachineFoldersListPlaces => "machineFolders.listPlaces",
            ProductMethod::MachineFoldersList => "machineFolders.list",
            ProductMethod::MachineFoldersSearch => "machineFolders.search",
            ProductMethod::MachineFoldersCreate => "machineFolders.create",
            ProductMethod::AwsSetupListProfiles => "awsSetup.listProfiles",
            ProductMethod::AwsSetupBegin => "awsSetup.begin",
            ProductMethod::AwsSetupGet => "awsSetup.get",
            ProductMethod::AwsSetupPlan => "awsSetup.plan",
            ProductMethod::AwsSetupGoBack => "awsSetup.goBack",
            ProductMethod::AwsSetupApprove => "awsSetup.approve",
            ProductMethod::AwsSetupDelete => "awsSetup.delete",
            ProductMethod::AwsSetupRetry => "awsSetup.retry",
            ProductMethod::AwsSetupClose => "awsSetup.close",
            ProductMethod::AwsSetupGetGateway => "awsSetup.getGateway",
            ProductMethod::AwsSetupGetTemplate => "awsSetup.getTemplate",
            ProductMethod::AwsSignInBegin => "awsSignIn.begin",
            ProductMethod::AwsSignInRenew => "awsSignIn.renew",
            ProductMethod::AwsSignInGet => "awsSignIn.get",
            ProductMethod::AwsSignInAnswer => "awsSignIn.answer",
            ProductMethod::AwsSignInCancel => "awsSignIn.cancel",
            ProductMethod::BoxesList => "boxes.list",
            ProductMethod::BoxesCreate => "boxes.create",
            ProductMethod::BoxesEnsure => "boxes.ensure",
            ProductMethod::BoxesWake => "boxes.wake",
            ProductMethod::BoxesSleep => "boxes.sleep",
            ProductMethod::BoxesRename => "boxes.rename",
            ProductMethod::BoxesDelete => "boxes.delete",
            ProductMethod::BoxesRemove => "boxes.remove",
            ProductMethod::BudgetsList => "budgets.list",
            ProductMethod::BudgetsSet => "budgets.set",
            ProductMethod::BudgetsDelete => "budgets.delete",
            ProductMethod::UsageListModelRequests => "usage.listModelRequests",
            ProductMethod::UsageGetSummary => "usage.getSummary",
            ProductMethod::ModelKeysList => "modelKeys.list",
            ProductMethod::ModelKeysSet => "modelKeys.set",
            ProductMethod::ModelKeysDelete => "modelKeys.delete",
            ProductMethod::ComputeAccountsList => "computeAccounts.list",
            ProductMethod::ComputeAccountsConnect => "computeAccounts.connect",
            ProductMethod::ComputeAccountsDisconnect => "computeAccounts.disconnect",
            ProductMethod::ComputePricesList => "computePrices.list",
            ProductMethod::ComputeOffersList => "computeOffers.list",
            ProductMethod::ComputeGroupsList => "computeGroups.list",
            ProductMethod::ComputeGroupsGet => "computeGroups.get",
            ProductMethod::ComputeGroupsStart => "computeGroups.start",
            ProductMethod::ComputeGroupsStop => "computeGroups.stop",
            ProductMethod::ComputeGroupsListAddresses => "computeGroups.listAddresses",
            ProductMethod::ComputeGroupsRunScript => "computeGroups.runScript",
            ProductMethod::ComputeJobsStart => "computeJobs.start",
            ProductMethod::ComputeJobsGet => "computeJobs.get",
            ProductMethod::ComputeJobsStop => "computeJobs.stop",
            ProductMethod::SimulatorsList => "simulators.list",
            ProductMethod::SimulatorsGetScreen => "simulators.getScreen",
            ProductMethod::SimulatorsGetPicture => "simulators.getPicture",
            ProductMethod::SimulatorsWatch => "simulators.watch",
            ProductMethod::SimulatorsStart => "simulators.start",
            ProductMethod::SimulatorsStop => "simulators.stop",
            ProductMethod::SimulatorsTap => "simulators.tap",
            ProductMethod::SimulatorsDrag => "simulators.drag",
            ProductMethod::SimulatorsType => "simulators.type",
            ProductMethod::SimulatorsPress => "simulators.press",
            ProductMethod::SimulatorsInstall => "simulators.install",
            ProductMethod::SimulatorsCancelInstall => "simulators.cancelInstall",
            ProductMethod::SessionsCreate => "sessions.create",
            ProductMethod::SessionsGet => "sessions.get",
            ProductMethod::SessionsGetRecordsHead => "sessions.getRecordsHead",
            ProductMethod::SessionsListRecords => "sessions.listRecords",
            ProductMethod::SessionsList => "sessions.list",
            ProductMethod::SessionsListAll => "sessions.listAll",
            ProductMethod::SessionsSend => "sessions.send",
            ProductMethod::SessionsSteer => "sessions.steer",
            ProductMethod::TurnsRemove => "turns.remove",
            ProductMethod::TurnsStop => "turns.stop",
            ProductMethod::SessionsGetReceipt => "sessions.getReceipt",
            ProductMethod::SessionsAddNote => "sessions.addNote",
            ProductMethod::SessionsGetNote => "sessions.getNote",
            ProductMethod::ReviewsAnswer => "reviews.answer",
            ProductMethod::ReviewsRead => "reviews.read",
            ProductMethod::QuestionsRead => "questions.read",
            ProductMethod::QuestionsAnswer => "questions.answer",
            ProductMethod::ReviewsCancel => "reviews.cancel",
            ProductMethod::SessionsClose => "sessions.close",
            ProductMethod::SessionsArchive => "sessions.archive",
            ProductMethod::SessionsUnarchive => "sessions.unarchive",
            ProductMethod::SessionsSetCompanion => "sessions.setCompanion",
            ProductMethod::SessionsRemoveCompanion => "sessions.removeCompanion",
            ProductMethod::SessionsRename => "sessions.rename",
            ProductMethod::SessionsListDecisions => "sessions.listDecisions",
            ProductMethod::DecisionsSetAutoPick => "decisions.setAutoPick",
            ProductMethod::DecisionsExplain => "decisions.explain",
            ProductMethod::DecisionsListSettled => "decisions.listSettled",
            ProductMethod::DecisionsGetOverview => "decisions.getOverview",
            ProductMethod::DecisionsGetHelper => "decisions.getHelper",
            ProductMethod::DecisionsSetHelper => "decisions.setHelper",
            ProductMethod::DecisionsGetHelperQueue => "decisions.getHelperQueue",
            ProductMethod::DecisionsShowAnyway => "decisions.showAnyway",
            ProductMethod::DecisionsDeleteHelperNote => "decisions.deleteHelperNote",
            ProductMethod::ProjectsListRules => "projects.listRules",
            ProductMethod::ProjectsChangeRule => "projects.changeRule",
            ProductMethod::SessionsDelete => "sessions.delete",
            ProductMethod::SessionsReorderTurns => "sessions.reorderTurns",
            ProductMethod::AttachmentsBeginUpload => "attachments.beginUpload",
            ProductMethod::AttachmentsWriteUpload => "attachments.writeUpload",
            ProductMethod::SessionsSetApprovalMode => "sessions.setApprovalMode",
            ProductMethod::SessionsGetCatalogHead => "sessions.getCatalogHead",
            ProductMethod::SessionsListCatalog => "sessions.listCatalog",
            ProductMethod::SessionsGetCatalogEntry => "sessions.getCatalogEntry",
            ProductMethod::SessionsFollowView => "sessions.followView",
            ProductMethod::TurnsFollowView => "turns.followView",
            ProductMethod::SessionsFollowList => "sessions.followList",
            ProductMethod::PermissionRulesList => "permissionRules.list",
            ProductMethod::PermissionRulesRevoke => "permissionRules.revoke",
            ProductMethod::ProjectsCreate => "projects.create",
            ProductMethod::ProjectsList => "projects.list",
            ProductMethod::ProjectsSetCoordinator => "projects.setCoordinator",
            ProductMethod::ProjectsSetDefaults => "projects.setDefaults",
            ProductMethod::ProjectsSetHome => "projects.setHome",
            ProductMethod::ProjectsPackFolder => "projects.packFolder",
            ProductMethod::ProjectsReadFolderPack => "projects.readFolderPack",
            ProductMethod::ProjectsGetIcon => "projects.getIcon",
            ProductMethod::ProjectsWriteFolderPack => "projects.writeFolderPack",
            ProductMethod::ReplyStylesGet => "replyStyles.get",
            ProductMethod::ReplyStylesSet => "replyStyles.set",
            ProductMethod::StepAgentsGet => "stepAgents.get",
            ProductMethod::StepAgentsSet => "stepAgents.set",
            ProductMethod::SessionsFollow => "sessions.follow",
            ProductMethod::SessionsGetEarlier => "sessions.getEarlier",
            ProductMethod::SessionsGetIdentity => "sessions.getIdentity",
            ProductMethod::SessionsGetTranscript => "sessions.getTranscript",
            ProductMethod::SessionsSearchTranscript => "sessions.searchTranscript",
            ProductMethod::AttachmentsRead => "attachments.read",
            ProductMethod::SessionsGetActiveTurn => "sessions.getActiveTurn",
            ProductMethod::SessionsSetModel => "sessions.setModel",
            ProductMethod::SessionsSetAgent => "sessions.setAgent",
            ProductMethod::SessionsStartFresh => "sessions.startFresh",
            ProductMethod::SessionsFork => "sessions.fork",
            ProductMethod::SessionsGetWebhookCursor => "sessions.getWebhookCursor",
            ProductMethod::SessionsResetWebhookCursor => "sessions.resetWebhookCursor",
            ProductMethod::SessionsResetSandbox => "sessions.resetSandbox",
            ProductMethod::VoiceGetStatus => "voice.getStatus",
            ProductMethod::VoiceSetKey => "voice.setKey",
            ProductMethod::VoiceDeleteKey => "voice.deleteKey",
            ProductMethod::VoiceStartCall => "voice.startCall",
            ProductMethod::VoiceCallTool => "voice.callTool",
            ProductMethod::VoiceRenewCall => "voice.renewCall",
            ProductMethod::VoiceEndCall => "voice.endCall",
            ProductMethod::ChangesList => "changes.list",
            ProductMethod::ChangesReadFile => "changes.readFile",
            ProductMethod::ChangesGetGuide => "changes.getGuide",
            ProductMethod::PullGuidesGet => "pullGuides.get",
            ProductMethod::ChangesSetGuide => "changes.setGuide",
            ProductMethod::ProjectFilesList => "projectFiles.list",
            ProductMethod::ProjectFilesSearch => "projectFiles.search",
            ProductMethod::ProjectFilesRead => "projectFiles.read",
            ProductMethod::ProjectFilesGetBranch => "projectFiles.getBranch",
            ProductMethod::ProjectsListBranches => "projects.listBranches",
            ProductMethod::SessionsSetProfile => "sessions.setProfile",
            ProductMethod::IssueProvidersCloseIssue => "issueProviders.closeIssue",
            ProductMethod::IssueProvidersCheck => "issueProviders.check",
            ProductMethod::ArtifactsRead => "artifacts.read",
            ProductMethod::ArtifactsGet => "artifacts.get",
            ProductMethod::ArtifactsListVersions => "artifacts.listVersions",
            ProductMethod::ArtifactsList => "artifacts.list",
            ProductMethod::ArtifactsMarkOpened => "artifacts.markOpened",
            ProductMethod::ArtifactsAddVersion => "artifacts.addVersion",
            ProductMethod::ArtifactsCreate => "artifacts.create",
            ProductMethod::RecordsList => "records.list",
            ProductMethod::RecordsFollow => "records.follow",
            ProductMethod::RecordsGet => "records.get",
            ProductMethod::RecordsSet => "records.set",
            ProductMethod::RecordsDelete => "records.delete",
            ProductMethod::ArtifactsListComments => "artifacts.listComments",
            ProductMethod::ArtifactsListReplies => "artifacts.listReplies",
            ProductMethod::ArtifactsAddComment => "artifacts.addComment",
            ProductMethod::ArtifactsAddReply => "artifacts.addReply",
            ProductMethod::ArtifactsResolveComment => "artifacts.resolveComment",
            ProductMethod::McpAppsCallTool => "mcpApps.callTool",
            ProductMethod::McpAppsGetResource => "mcpApps.getResource",
            ProductMethod::McpAppsRelease => "mcpApps.release",
            ProductMethod::McpAppsSendMessage => "mcpApps.sendMessage",
            ProductMethod::McpAppsSetModelContext => "mcpApps.setModelContext",
            ProductMethod::McpServersList => "mcpServers.list",
            ProductMethod::McpServersSave => "mcpServers.save",
            ProductMethod::McpServersDelete => "mcpServers.delete",
            ProductMethod::McpServersCheck => "mcpServers.check",
            ProductMethod::McpServersAuthorize => "mcpServers.authorize",
            ProductMethod::McpServersRevoke => "mcpServers.revoke",
            ProductMethod::PluginsListTrusted => "plugins.listTrusted",
            ProductMethod::PluginsRevokeTrust => "plugins.revokeTrust",
            ProductMethod::PluginsCreateStarter => "plugins.createStarter",
            ProductMethod::PluginsReview => "plugins.review",
            ProductMethod::PluginsInstall => "plugins.install",
            ProductMethod::PluginsUpdate => "plugins.update",
            ProductMethod::PluginsList => "plugins.list",
            ProductMethod::PluginsGetPackage => "plugins.getPackage",
            ProductMethod::PluginsListCatalog => "plugins.listCatalog",
            ProductMethod::PluginsGetCatalogPackage => "plugins.getCatalogPackage",
            ProductMethod::PluginsUninstall => "plugins.uninstall",
            ProductMethod::PluginsSetVersionApproved => "plugins.setVersionApproved",
            ProductMethod::PluginsSetSourceBlocked => "plugins.setSourceBlocked",
            ProductMethod::PluginsSetPinned => "plugins.setPinned",
            ProductMethod::PluginsGetPermissions => "plugins.getPermissions",
            ProductMethod::PluginsSetPermission => "plugins.setPermission",
            ProductMethod::PluginsIssueCredential => "plugins.issueCredential",
            ProductMethod::PluginsRevokeCredentials => "plugins.revokeCredentials",
            ProductMethod::PluginsStopSessions => "plugins.stopSessions",
            ProductMethod::PluginsBeginTransfer => "plugins.beginTransfer",
            ProductMethod::PluginsWriteTransfer => "plugins.writeTransfer",
            ProductMethod::PluginsReadTransfer => "plugins.readTransfer",
            ProductMethod::GithubSetLiveEvents => "github.setLiveEvents",
            ProductMethod::GithubGetStatus => "github.getStatus",
            ProductMethod::GithubConnect => "github.connect",
            ProductMethod::GithubCancelConnect => "github.cancelConnect",
            ProductMethod::GithubDisconnect => "github.disconnect",
            ProductMethod::GithubListRepositories => "github.listRepositories",
            ProductMethod::GithubGetFeed => "github.getFeed",
            ProductMethod::GithubListIssues => "github.listIssues",
            ProductMethod::GithubGetDescription => "github.getDescription",
            ProductMethod::GithubGetPull => "github.getPull",
            ProductMethod::GithubListPullFiles => "github.listPullFiles",
            ProductMethod::GithubMergePull => "github.mergePull",
            ProductMethod::GithubCreateIssue => "github.createIssue",
            ProductMethod::GithubListComments => "github.listComments",
            ProductMethod::GithubAddComment => "github.addComment",
            ProductMethod::GithubAddReaction => "github.addReaction",
            ProductMethod::GithubRemoveReaction => "github.removeReaction",
            ProductMethod::IssuesCreate => "issues.create",
            ProductMethod::IssuesList => "issues.list",
            ProductMethod::IssuesGet => "issues.get",
            ProductMethod::IssuesOpenSlot => "issues.openSlot",
            ProductMethod::IssuesCallSlot => "issues.callSlot",
            ProductMethod::IssuesCloseSlot => "issues.closeSlot",
            ProductMethod::IssuesGetText => "issues.getText",
            ProductMethod::IssuesUpdate => "issues.update",
            ProductMethod::IssuesSetStatus => "issues.setStatus",
            ProductMethod::IssuesSetLead => "issues.setLead",
            ProductMethod::IssuesSetHelper => "issues.setHelper",
            ProductMethod::IssuesAddComment => "issues.addComment",
            ProductMethod::IssuesSetExternalLink => "issues.setExternalLink",
            ProductMethod::IssuesGetSource => "issues.getSource",
            ProductMethod::IssuesSetSource => "issues.setSource",
            ProductMethod::IssuesSyncSource => "issues.syncSource",
            ProductMethod::IssuesGetGithub => "issues.getGithub",
            ProductMethod::IssuesFollow => "issues.follow",
            ProductMethod::IssuesListChildren => "issues.listChildren",
            ProductMethod::ArtifactsCreateBlank => "artifacts.createBlank",
            ProductMethod::ArtifactsRename => "artifacts.rename",
            ProductMethod::ArtifactsMove => "artifacts.move",
            ProductMethod::ArtifactsDelete => "artifacts.delete",
            ProductMethod::ArtifactsListSessions => "artifacts.listSessions",
            ProductMethod::ArtifactsLinkSession => "artifacts.linkSession",
            ProductMethod::ArtifactsUnlinkSession => "artifacts.unlinkSession",
            ProductMethod::ArtifactsFollow => "artifacts.follow",
            ProductMethod::FoldersList => "folders.list",
            ProductMethod::FoldersCreate => "folders.create",
            ProductMethod::FoldersRename => "folders.rename",
            ProductMethod::FoldersMove => "folders.move",
            ProductMethod::FoldersDelete => "folders.delete",
            ProductMethod::WorkflowsList => "workflows.list",
            ProductMethod::WorkflowsFollowList => "workflows.followList",
            ProductMethod::WorkflowsGet => "workflows.get",
            ProductMethod::WorkflowsSave => "workflows.save",
            ProductMethod::WorkflowsDelete => "workflows.delete",
            ProductMethod::WorkflowsRunScript => "workflows.runScript",
            ProductMethod::WorkflowRunsList => "workflowRuns.list",
            ProductMethod::WorkflowRunsFollowList => "workflowRuns.followList",
            ProductMethod::WorkflowRunsGet => "workflowRuns.get",
            ProductMethod::WorkflowRunsFollowView => "workflowRuns.followView",
            ProductMethod::WorkflowRunsGetStep => "workflowRuns.getStep",
            ProductMethod::WorkflowRunsStart => "workflowRuns.start",
            ProductMethod::WorkflowRunsAnswer => "workflowRuns.answer",
            ProductMethod::WorkflowRunsStop => "workflowRuns.stop",
            ProductMethod::WorkflowRunsRetry => "workflowRuns.retry",
            ProductMethod::CloudGetStatus => "cloud.getStatus",
            ProductMethod::CloudSignIn => "cloud.signIn",
            ProductMethod::CloudCancelSignIn => "cloud.cancelSignIn",
            ProductMethod::CloudDisconnect => "cloud.disconnect",
            ProductMethod::WebhooksList => "webhooks.list",
            ProductMethod::WebhooksCreate => "webhooks.create",
            ProductMethod::WebhooksSetSigningSecret => "webhooks.setSigningSecret",
            ProductMethod::WebhooksRevoke => "webhooks.revoke",
            ProductMethod::WebhooksListDeadLetters => "webhooks.listDeadLetters",
            ProductMethod::WebhooksRemoveDeadLetter => "webhooks.removeDeadLetter",
            ProductMethod::DocsJoin => "docs.join",
            ProductMethod::DocsKeep => "docs.keep",
            ProductMethod::DocsGetPersonKey => "docs.getPersonKey",
            ProductMethod::DocsGetPart => "docs.getPart",
            ProductMethod::DocsChange => "docs.change",
            ProductMethod::DocsSetPresence => "docs.setPresence",
            ProductMethod::DocsSaveVersion => "docs.saveVersion",
            ProductMethod::DocsLeave => "docs.leave",
            ProductMethod::PagesList => "pages.list",
            ProductMethod::PagesFindByArtifact => "pages.findByArtifact",
            ProductMethod::PagesGet => "pages.get",
            ProductMethod::PagesListReleases => "pages.listReleases",
            ProductMethod::PagesListSaves => "pages.listSaves",
            ProductMethod::PagesListVisits => "pages.listVisits",
            ProductMethod::PagesPublish => "pages.publish",
            ProductMethod::PagesRestoreRelease => "pages.restoreRelease",
            ProductMethod::PagesRestoreSave => "pages.restoreSave",
            ProductMethod::PagesSetAccess => "pages.setAccess",
            ProductMethod::PagesReplaceLink => "pages.replaceLink",
            ProductMethod::PagesSetOptions => "pages.setOptions",
            ProductMethod::PagesSetLive => "pages.setLive",
            ProductMethod::PagesSetServerUnlock => "pages.setServerUnlock",
            ProductMethod::PagesUnpublish => "pages.unpublish",
            ProductMethod::PagesDelete => "pages.delete",
            ProductMethod::PagesInvite => "pages.invite",
            ProductMethod::PagesSetRole => "pages.setRole",
            ProductMethod::PagesRemovePerson => "pages.removePerson",
            ProductMethod::PagesPublishDraft => "pages.publishDraft",
            ProductMethod::PagesCloseDraft => "pages.closeDraft",
            ProductMethod::PagesListPeople => "pages.listPeople",
            ProductMethod::PagesCopy => "pages.copy",
            ProductMethod::PagesCreateArtifact => "pages.createArtifact",
            ProductMethod::PagesGetStanding => "pages.getStanding",
            ProductMethod::CopiesGetStatus => "copies.getStatus",
            ProductMethod::CopiesSet => "copies.set",
            ProductMethod::CopiesSetArtifact => "copies.setArtifact",
            ProductMethod::CopiesListComputers => "copies.listComputers",
            ProductMethod::CopiesList => "copies.list",
            ProductMethod::CopiesFind => "copies.find",
            ProductMethod::CopiesRead => "copies.read",
            ProductMethod::AccountKeyGetStatus => "accountKey.getStatus",
            ProductMethod::AccountKeyCreate => "accountKey.create",
            ProductMethod::AccountKeyRequestApproval => "accountKey.requestApproval",
            ProductMethod::AccountKeyConfirmRequest => "accountKey.confirmRequest",
            ProductMethod::AccountKeyCancelRequest => "accountKey.cancelRequest",
            ProductMethod::AccountKeyListApprovals => "accountKey.listApprovals",
            ProductMethod::AccountKeyApprove => "accountKey.approve",
            ProductMethod::AccountKeyDeny => "accountKey.deny",
            ProductMethod::AccountKeyRecover => "accountKey.recover",
            ProductMethod::AccountKeyRecoverWithNessa => "accountKey.recoverWithNessa",
            ProductMethod::AccountKeyListDevices => "accountKey.listDevices",
            ProductMethod::AccountKeyRemoveDevice => "accountKey.removeDevice",
            ProductMethod::AccountKeySignOutDevice => "accountKey.signOutDevice",
            ProductMethod::AccountKeyReplaceCode => "accountKey.replaceCode",
            ProductMethod::AccountKeyAcceptReplaced => "accountKey.acceptReplaced",
            ProductMethod::AccountKeyStartOver => "accountKey.startOver",
            ProductMethod::AccountKeySetServerAccess => "accountKey.setServerAccess",
            ProductMethod::AccountKeySetNessaHelp => "accountKey.setNessaHelp",
            ProductMethod::AccountKeyListUnlocks => "accountKey.listUnlocks",
            ProductMethod::CloudGetUsage => "cloud.getUsage",
            ProductMethod::ConnectionAuthenticate => "connection.authenticate",
            ProductMethod::ConnectionGet => "connection.get",
            ProductMethod::ConnectionRefresh => "connection.refresh",
            ProductMethod::GatewayGetHealth => "gateway.getHealth",
            ProductMethod::GatewayGetReach => "gateway.getReach",
            ProductMethod::GatewayGetActivity => "gateway.getActivity",
            ProductMethod::GatewayDrain => "gateway.drain",
            ProductMethod::GatewayReopen => "gateway.reopen",
            ProductMethod::WindowOpenTab => "window.openTab",
            ProductMethod::WindowShow => "window.show",
            ProductMethod::FollowsStop => "follows.stop",
            ProductMethod::GatewaySetAutoContinue => "gateway.setAutoContinue",
            ProductMethod::WindowPublish => "window.publish",
            ProductMethod::WindowAnswer => "window.answer",
            ProductMethod::WindowGet => "window.get",
            ProductMethod::WindowArrange => "window.arrange",
            ProductMethod::WindowClosePane => "window.closePane",
            ProductMethod::PreviewsOpen => "previews.open",
            ProductMethod::TerminalsOpen => "terminals.open",
            ProductMethod::TerminalsList => "terminals.list",
            ProductMethod::TerminalsAttach => "terminals.attach",
            ProductMethod::TerminalsFocus => "terminals.focus",
            ProductMethod::TerminalsFit => "terminals.fit",
            ProductMethod::TerminalsDetach => "terminals.detach",
            ProductMethod::TerminalsWrite => "terminals.write",
            ProductMethod::TerminalsGetHistory => "terminals.getHistory",
            ProductMethod::TerminalsGetText => "terminals.getText",
            ProductMethod::TerminalsClose => "terminals.close",
            ProductMethod::TerminalsRename => "terminals.rename",
            ProductMethod::TerminalsGetResumeSettings => "terminals.getResumeSettings",
            ProductMethod::TerminalsSetResumeSettings => "terminals.setResumeSettings",
            ProductMethod::TerminalsDeleteSaved => "terminals.deleteSaved",
            ProductMethod::LocalPagesRequest => "localPages.request",
            ProductMethod::LocalPagesRead => "localPages.read",
            ProductMethod::WindowPublishBrowserPages => "window.publishBrowserPages",
            ProductMethod::BrowserPagesList => "browserPages.list",
            ProductMethod::BookmarksList => "bookmarks.list",
            ProductMethod::BookmarksFollow => "bookmarks.follow",
            ProductMethod::BookmarksChange => "bookmarks.change",
        }
    }

    pub const fn grant(self) -> Option<&'static str> {
        match self {
            ProductMethod::CredentialsIssue => Some("organization.manage"),
            ProductMethod::CredentialsIssueForWindow => Some("organization.manage"),
            ProductMethod::CredentialsList => Some("organization.manage"),
            ProductMethod::CredentialsRevoke => Some("organization.manage"),
            ProductMethod::GroupsList => Some("organization.manage"),
            ProductMethod::GroupsListMembers => Some("organization.manage"),
            ProductMethod::GroupsCreate => Some("organization.manage"),
            ProductMethod::PeopleRename => Some("organization.manage"),
            ProductMethod::OrganizationGetMembershipSource => Some("organization.manage"),
            ProductMethod::InvitesCreate => Some("organization.manage"),
            ProductMethod::InvitesList => Some("organization.manage"),
            ProductMethod::InvitesRevoke => Some("organization.manage"),
            ProductMethod::PeopleRemove => Some("organization.manage"),
            ProductMethod::PeopleRestore => Some("organization.manage"),
            ProductMethod::PeopleSetRole => Some("organization.manage"),
            ProductMethod::GroupsRename => Some("organization.manage"),
            ProductMethod::GroupsMove => Some("organization.manage"),
            ProductMethod::GroupsDelete => Some("organization.manage"),
            ProductMethod::GroupsAddMember => Some("organization.manage"),
            ProductMethod::GroupsRemoveMember => Some("organization.manage"),
            ProductMethod::CredentialsCreateLoginCode => Some("organization.manage"),
            ProductMethod::GrantsFollow => Some("sharing.read"),
            ProductMethod::GrantsSet => Some("sharing.manage"),
            ProductMethod::GrantsRevoke => Some("sharing.manage"),
            ProductMethod::GrantsList => Some("sharing.manage"),
            ProductMethod::LinkedFoldersAdd => Some("sharing.manage"),
            ProductMethod::LinkedFoldersRemove => Some("sharing.manage"),
            ProductMethod::LinkedFoldersList => Some("sharing.manage"),
            ProductMethod::FolderAsksAnswer => Some("sharing.manage"),
            ProductMethod::FolderGrantsSet => Some("sharing.manage"),
            ProductMethod::FolderGrantsRevoke => Some("sharing.manage"),
            ProductMethod::FolderGrantsList => Some("sharing.manage"),
            ProductMethod::OwnersSet => Some("organization.change"),
            ProductMethod::OwnersList => Some("organization.read"),
            ProductMethod::OwnersListPeople => Some("organization.read"),
            ProductMethod::SharesSet => Some("sharing.change"),
            ProductMethod::SharesRevoke => Some("sharing.change"),
            ProductMethod::SharesList => Some("sharing.read"),
            ProductMethod::SharesListReceived => Some("sharing.read"),
            ProductMethod::SharesListSessions => Some("sharing.read"),
            ProductMethod::SharesGetCandidates => Some("sharing.read"),
            ProductMethod::OrganizationListKeys => Some("organization.read"),
            ProductMethod::OrganizationAttestGateway => Some("organization.change"),
            ProductMethod::OrganizationAttestGuest => Some("organization.change"),
            ProductMethod::ShareOffersCreate => Some("sharing.change"),
            ProductMethod::ShareOffersRevoke => Some("sharing.change"),
            ProductMethod::ShareOffersList => Some("sharing.read"),
            ProductMethod::OrganizationLink => Some("organization.manage"),
            ProductMethod::OrganizationProveGateway => Some("organization.manage"),
            ProductMethod::OrganizationUnlink => Some("organization.manage"),
            ProductMethod::EnterpriseGet => Some("organization.read"),
            ProductMethod::EnterpriseLeave => Some("organization.manage"),
            ProductMethod::EnterpriseGetInvite => Some("organization.manage"),
            ProductMethod::EnterpriseGetWaitingInvite => Some("organization.manage"),
            ProductMethod::EnterpriseJoin => Some("organization.manage"),
            ProductMethod::EnterpriseRenewLink => Some("organization.manage"),
            ProductMethod::EnterpriseListInvites => Some("organization.read"),
            ProductMethod::EnterpriseListAdmins => Some("organization.read"),
            ProductMethod::EnterprisePrepareChange => Some("organization.read"),
            ProductMethod::EnterpriseCreateInvite => Some("organization.change"),
            ProductMethod::EnterpriseRevokeInvite => Some("organization.change"),
            ProductMethod::EnterpriseRemoveOrganization => Some("organization.change"),
            ProductMethod::EnterpriseSetPolicy => Some("organization.change"),
            ProductMethod::EnterpriseSetIdentity => Some("organization.change"),
            ProductMethod::EnterpriseSetAdmins => Some("organization.change"),
            ProductMethod::EnterpriseRenamePerson => Some("organization.change"),
            ProductMethod::EnterpriseSuspendPerson => Some("organization.change"),
            ProductMethod::EnterpriseRemovePerson => Some("organization.change"),
            ProductMethod::EnterpriseRestorePerson => Some("organization.change"),
            ProductMethod::EnterpriseListPeople => Some("organization.read"),
            ProductMethod::OrganizationGetPolicy => Some("organization.read"),
            ProductMethod::OrganizationSetPolicy => Some("organization.manage"),
            ProductMethod::EnterpriseSearchPeople => Some("organization.read"),
            ProductMethod::EnterpriseListTeams => Some("organization.read"),
            ProductMethod::OrganizationGetLink => Some("organization.read"),
            ProductMethod::GuestsRefresh => Some("sharing.change"),
            ProductMethod::GuestsGetKey => Some("sharing.manage"),
            ProductMethod::GuestsDial => Some("sharing.manage"),
            ProductMethod::GuestsHangUp => Some("sharing.manage"),
            ProductMethod::VisitorsAttest => Some("organization.visit"),
            ProductMethod::VisitorsListOffers => Some("organization.visit"),
            ProductMethod::AgentProfilesList => Some("organization.read"),
            ProductMethod::AgentProfilesSave => Some("organization.change"),
            ProductMethod::AgentProfilesDelete => Some("organization.change"),
            ProductMethod::AgentProfilesAddConnector => Some("organization.change"),
            ProductMethod::AgentProfilesRemoveConnector => Some("organization.change"),
            ProductMethod::ConnectorsList => Some("organization.read"),
            ProductMethod::ConnectorsCreate => Some("organization.change"),
            ProductMethod::ConnectorsDelete => Some("organization.change"),
            ProductMethod::ConnectorsAuthorize => Some("organization.change"),
            ProductMethod::ConnectorsRevoke => Some("organization.change"),
            ProductMethod::GithubAppGet => Some("organization.read"),
            ProductMethod::GithubAppRegister => Some("organization.change"),
            ProductMethod::AgentAccountsList => Some("agents.read"),
            ProductMethod::AgentAccountsAdd => Some("agents.change"),
            ProductMethod::AgentAccountsRename => Some("agents.change"),
            ProductMethod::AgentAccountsSetDefault => Some("agents.change"),
            ProductMethod::AgentAccountsSetKey => Some("agents.change"),
            ProductMethod::AgentAccountsDelete => Some("agents.change"),
            ProductMethod::AgentAccountsGetSignInCommand => Some("agents.change"),
            ProductMethod::AwayKeysList => Some("machines.manage"),
            ProductMethod::AwayKeysSet => Some("machines.manage"),
            ProductMethod::AwayKeysDelete => Some("machines.manage"),
            ProductMethod::AwayKeysLend => Some("machines.manage"),
            ProductMethod::SessionCopiesGet => Some("machines.manage"),
            ProductMethod::SessionCopiesAdd => Some("machines.manage"),
            ProductMethod::SessionCopiesOpen => Some("machines.manage"),
            ProductMethod::SessionCopiesClose => Some("machines.manage"),
            ProductMethod::SessionCopiesPack => Some("machines.manage"),
            ProductMethod::SessionCopiesDelete => Some("machines.manage"),
            ProductMethod::FolderCallsTake => Some("machines.manage"),
            ProductMethod::FolderCallsAnswer => Some("machines.manage"),
            ProductMethod::SessionPlacesList => Some("machines.manage"),
            ProductMethod::SessionPlacesMove => Some("machines.manage"),
            ProductMethod::HandoversList => Some("machines.manage"),
            ProductMethod::HandoversListAsks => Some("machines.manage"),
            ProductMethod::HandoversStart => Some("machines.manage"),
            ProductMethod::HandoversAccept => Some("machines.manage"),
            ProductMethod::HandoversDecline => Some("machines.manage"),
            ProductMethod::HandoversEnd => Some("machines.manage"),
            ProductMethod::AgentsList => Some("agents.read"),
            ProductMethod::AgentsListDetails => Some("agents.read"),
            ProductMethod::AgentsApplyLaunchSources => Some("agents.manage"),
            ProductMethod::AgentsSetLaunchSource => Some("agents.manage"),
            ProductMethod::AgentsSetNativeHooks => Some("agents.manage"),
            ProductMethod::AgentsFollow => Some("agents.read"),
            ProductMethod::AgentsListRuntimes => Some("agents.read"),
            ProductMethod::AgentsCheckRuntimes => Some("agents.manage"),
            ProductMethod::AgentsUpdateRuntimes => Some("agents.manage"),
            ProductMethod::AgentsSetExecutablePath => Some("agents.manage"),
            ProductMethod::AgentsSetEnabled => Some("agents.manage"),
            ProductMethod::PhonesGetEndpoint => Some("machines.read"),
            ProductMethod::PhonesAuthorize => Some("machines.manage"),
            ProductMethod::PhonesGetAuthorization => Some("machines.manage"),
            ProductMethod::PhoneAlertsSet => Some("sessions.read"),
            ProductMethod::PhoneAlertsRemove => Some("sessions.read"),
            ProductMethod::PairingsCreate => Some("machines.manage"),
            ProductMethod::PairingsList => Some("machines.manage"),
            ProductMethod::PairingsGet => Some("machines.manage"),
            ProductMethod::PairingsApprove => Some("machines.manage"),
            ProductMethod::PairingsDeny => Some("machines.manage"),
            ProductMethod::PairingsCancel => Some("machines.manage"),
            ProductMethod::PairingsSetLinking => Some("machines.manage"),
            ProductMethod::PairingsSetTunnel => Some("machines.manage"),
            ProductMethod::PairingsGetTunnel => Some("machines.manage"),
            ProductMethod::PairingsGetAccountDevices => Some("machines.manage"),
            ProductMethod::PairingsSetAccountDevices => Some("machines.manage"),
            ProductMethod::MachinesGetOverview => Some("machines.read"),
            ProductMethod::PeerGatewaysAdd => Some("machines.manage"),
            ProductMethod::PeerGatewaysList => Some("machines.manage"),
            ProductMethod::PeerGatewaysRemove => Some("machines.manage"),
            ProductMethod::PeerGatewaysSetRelay => Some("machines.manage"),
            ProductMethod::PeerGatewaysSetCopied => Some("machines.manage"),
            ProductMethod::RemoteGatewaysList => Some("machines.read"),
            ProductMethod::RemoteGatewaysAdd => Some("machines.manage"),
            ProductMethod::RemoteGatewaysRemove => Some("machines.manage"),
            ProductMethod::RemoteGatewaysGetCredential => Some("machines.manage"),
            ProductMethod::SecretsList => Some("account.manage"),
            ProductMethod::SecretsSet => Some("account.manage"),
            ProductMethod::SecretsLend => Some("account.manage"),
            ProductMethod::SecretsDelete => Some("account.manage"),
            ProductMethod::VaultGetStatus => Some("account.manage"),
            ProductMethod::VaultCreate => Some("account.manage"),
            ProductMethod::VaultUnlock => Some("account.manage"),
            ProductMethod::VaultSetPassphrase => Some("account.manage"),
            ProductMethod::VaultCreateRecoveryCode => Some("account.manage"),
            ProductMethod::VaultConfirmRecoveryCode => Some("account.manage"),
            ProductMethod::VaultUnlockWithRecoveryCode => Some("account.manage"),
            ProductMethod::VaultLock => Some("account.manage"),
            ProductMethod::BoatGetStatus => Some("machines.manage"),
            ProductMethod::BoatConnect => Some("machines.manage"),
            ProductMethod::BoatSignIn => Some("machines.manage"),
            ProductMethod::BoatCancelSignIn => Some("machines.manage"),
            ProductMethod::BoatDisconnect => Some("machines.manage"),
            ProductMethod::Agent37GetStatus => Some("machines.manage"),
            ProductMethod::Agent37Connect => Some("machines.manage"),
            ProductMethod::Agent37Disconnect => Some("machines.manage"),
            ProductMethod::BoxesGetProvider => Some("machines.manage"),
            ProductMethod::BoxesSetProvider => Some("machines.manage"),
            ProductMethod::MachineFoldersListPlaces => Some("machines.manage"),
            ProductMethod::MachineFoldersList => Some("machines.manage"),
            ProductMethod::MachineFoldersSearch => Some("machines.manage"),
            ProductMethod::MachineFoldersCreate => Some("machines.manage"),
            ProductMethod::AwsSetupListProfiles => Some("machines.manage"),
            ProductMethod::AwsSetupBegin => Some("machines.manage"),
            ProductMethod::AwsSetupGet => Some("machines.manage"),
            ProductMethod::AwsSetupPlan => Some("machines.manage"),
            ProductMethod::AwsSetupGoBack => Some("machines.manage"),
            ProductMethod::AwsSetupApprove => Some("machines.manage"),
            ProductMethod::AwsSetupDelete => Some("machines.manage"),
            ProductMethod::AwsSetupRetry => Some("machines.manage"),
            ProductMethod::AwsSetupClose => Some("machines.manage"),
            ProductMethod::AwsSetupGetGateway => Some("machines.manage"),
            ProductMethod::AwsSetupGetTemplate => Some("machines.manage"),
            ProductMethod::AwsSignInBegin => Some("machines.manage"),
            ProductMethod::AwsSignInRenew => Some("machines.manage"),
            ProductMethod::AwsSignInGet => Some("machines.manage"),
            ProductMethod::AwsSignInAnswer => Some("machines.manage"),
            ProductMethod::AwsSignInCancel => Some("machines.manage"),
            ProductMethod::BoxesList => Some("machines.manage"),
            ProductMethod::BoxesCreate => Some("machines.manage"),
            ProductMethod::BoxesEnsure => Some("machines.manage"),
            ProductMethod::BoxesWake => Some("machines.manage"),
            ProductMethod::BoxesSleep => Some("machines.manage"),
            ProductMethod::BoxesRename => Some("machines.manage"),
            ProductMethod::BoxesDelete => Some("machines.manage"),
            ProductMethod::BoxesRemove => Some("machines.manage"),
            ProductMethod::BudgetsList => Some("usage.manage"),
            ProductMethod::BudgetsSet => Some("usage.manage"),
            ProductMethod::BudgetsDelete => Some("usage.manage"),
            ProductMethod::UsageListModelRequests => Some("usage.manage"),
            ProductMethod::UsageGetSummary => Some("usage.manage"),
            ProductMethod::ModelKeysList => Some("account.manage"),
            ProductMethod::ModelKeysSet => Some("account.manage"),
            ProductMethod::ModelKeysDelete => Some("account.manage"),
            ProductMethod::ComputeAccountsList => Some("compute.manage"),
            ProductMethod::ComputeAccountsConnect => Some("compute.manage"),
            ProductMethod::ComputeAccountsDisconnect => Some("compute.manage"),
            ProductMethod::ComputePricesList => Some("compute.manage"),
            ProductMethod::ComputeOffersList => Some("compute.manage"),
            ProductMethod::ComputeGroupsList => Some("compute.manage"),
            ProductMethod::ComputeGroupsGet => Some("compute.manage"),
            ProductMethod::ComputeGroupsStart => Some("compute.manage"),
            ProductMethod::ComputeGroupsStop => Some("compute.manage"),
            ProductMethod::ComputeGroupsListAddresses => Some("compute.manage"),
            ProductMethod::ComputeGroupsRunScript => Some("compute.manage"),
            ProductMethod::ComputeJobsStart => Some("compute.manage"),
            ProductMethod::ComputeJobsGet => Some("compute.manage"),
            ProductMethod::ComputeJobsStop => Some("compute.manage"),
            ProductMethod::SimulatorsList => Some("simulators.manage"),
            ProductMethod::SimulatorsGetScreen => Some("simulators.manage"),
            ProductMethod::SimulatorsGetPicture => Some("simulators.manage"),
            ProductMethod::SimulatorsWatch => Some("simulators.manage"),
            ProductMethod::SimulatorsStart => Some("simulators.manage"),
            ProductMethod::SimulatorsStop => Some("simulators.manage"),
            ProductMethod::SimulatorsTap => Some("simulators.manage"),
            ProductMethod::SimulatorsDrag => Some("simulators.manage"),
            ProductMethod::SimulatorsType => Some("simulators.manage"),
            ProductMethod::SimulatorsPress => Some("simulators.manage"),
            ProductMethod::SimulatorsInstall => Some("simulators.manage"),
            ProductMethod::SimulatorsCancelInstall => Some("simulators.manage"),
            ProductMethod::SessionsCreate => Some("sessions.change"),
            ProductMethod::SessionsGet => Some("sessions.read"),
            ProductMethod::SessionsGetRecordsHead => Some("sessions.history"),
            ProductMethod::SessionsListRecords => Some("sessions.history"),
            ProductMethod::SessionsList => Some("sessions.read"),
            ProductMethod::SessionsListAll => Some("sessions.read"),
            ProductMethod::SessionsSend => Some("sessions.change"),
            ProductMethod::SessionsSteer => Some("sessions.change"),
            ProductMethod::TurnsRemove => Some("sessions.change"),
            ProductMethod::TurnsStop => Some("sessions.change"),
            ProductMethod::SessionsGetReceipt => Some("sessions.read"),
            ProductMethod::SessionsAddNote => Some("sessions.change"),
            ProductMethod::SessionsGetNote => Some("sessions.read"),
            ProductMethod::ReviewsAnswer => Some("sessions.change"),
            ProductMethod::ReviewsRead => Some("sessions.read"),
            ProductMethod::QuestionsRead => Some("sessions.read"),
            ProductMethod::QuestionsAnswer => Some("sessions.change"),
            ProductMethod::ReviewsCancel => Some("sessions.change"),
            ProductMethod::SessionsClose => Some("sessions.change"),
            ProductMethod::SessionsArchive => Some("sessions.change"),
            ProductMethod::SessionsUnarchive => Some("sessions.change"),
            ProductMethod::SessionsSetCompanion => Some("sessions.change"),
            ProductMethod::SessionsRemoveCompanion => Some("sessions.change"),
            ProductMethod::SessionsRename => Some("sessions.change"),
            ProductMethod::SessionsListDecisions => Some("sessions.read"),
            ProductMethod::DecisionsSetAutoPick => Some("sessions.change"),
            ProductMethod::DecisionsExplain => Some("sessions.change"),
            ProductMethod::DecisionsListSettled => Some("sessions.read"),
            ProductMethod::DecisionsGetOverview => Some("sessions.read"),
            ProductMethod::DecisionsGetHelper => Some("sessions.read"),
            ProductMethod::DecisionsSetHelper => Some("sessions.change"),
            ProductMethod::DecisionsGetHelperQueue => Some("sessions.read"),
            ProductMethod::DecisionsShowAnyway => Some("sessions.change"),
            ProductMethod::DecisionsDeleteHelperNote => Some("sessions.change"),
            ProductMethod::ProjectsListRules => Some("projects.read"),
            ProductMethod::ProjectsChangeRule => Some("projects.change"),
            ProductMethod::SessionsDelete => Some("sessions.change"),
            ProductMethod::SessionsReorderTurns => Some("sessions.change"),
            ProductMethod::AttachmentsBeginUpload => Some("artifacts.change"),
            ProductMethod::AttachmentsWriteUpload => Some("artifacts.change"),
            ProductMethod::SessionsSetApprovalMode => Some("sessions.change"),
            ProductMethod::SessionsGetCatalogHead => Some("sessions.history"),
            ProductMethod::SessionsListCatalog => Some("sessions.history"),
            ProductMethod::SessionsGetCatalogEntry => Some("sessions.history"),
            ProductMethod::SessionsFollowView => Some("sessions.read"),
            ProductMethod::TurnsFollowView => Some("sessions.read"),
            ProductMethod::SessionsFollowList => Some("sessions.read"),
            ProductMethod::PermissionRulesList => Some("sessions.read"),
            ProductMethod::PermissionRulesRevoke => Some("sessions.change"),
            ProductMethod::ProjectsCreate => Some("projects.change"),
            ProductMethod::ProjectsList => Some("projects.read"),
            ProductMethod::ProjectsSetCoordinator => Some("projects.change"),
            ProductMethod::ProjectsSetDefaults => Some("projects.change"),
            ProductMethod::ProjectsSetHome => Some("projects.change"),
            ProductMethod::ProjectsPackFolder => Some("projects.change"),
            ProductMethod::ProjectsReadFolderPack => Some("projects.read"),
            ProductMethod::ProjectsGetIcon => Some("projects.read"),
            ProductMethod::ProjectsWriteFolderPack => Some("projects.change"),
            ProductMethod::ReplyStylesGet => Some("projects.read"),
            ProductMethod::ReplyStylesSet => Some("projects.change"),
            ProductMethod::StepAgentsGet => Some("projects.read"),
            ProductMethod::StepAgentsSet => Some("projects.change"),
            ProductMethod::SessionsFollow => Some("sessions.read"),
            ProductMethod::SessionsGetEarlier => Some("sessions.read"),
            ProductMethod::SessionsGetIdentity => Some("sessions.history"),
            ProductMethod::SessionsGetTranscript => Some("sessions.history"),
            ProductMethod::SessionsSearchTranscript => Some("sessions.history"),
            ProductMethod::AttachmentsRead => Some("sessions.history"),
            ProductMethod::SessionsGetActiveTurn => Some("sessions.read"),
            ProductMethod::SessionsSetModel => Some("sessions.change"),
            ProductMethod::SessionsSetAgent => Some("sessions.change"),
            ProductMethod::SessionsStartFresh => Some("sessions.change"),
            ProductMethod::SessionsFork => Some("sessions.change"),
            ProductMethod::SessionsGetWebhookCursor => Some("sessions.manage"),
            ProductMethod::SessionsResetWebhookCursor => Some("sessions.manage"),
            ProductMethod::SessionsResetSandbox => Some("sessions.change"),
            ProductMethod::VoiceGetStatus => Some("voice.manage"),
            ProductMethod::VoiceSetKey => Some("voice.manage"),
            ProductMethod::VoiceDeleteKey => Some("voice.manage"),
            ProductMethod::VoiceStartCall => Some("voice.change"),
            ProductMethod::VoiceCallTool => Some("voice.read"),
            ProductMethod::VoiceRenewCall => Some("voice.change"),
            ProductMethod::VoiceEndCall => Some("voice.change"),
            ProductMethod::ChangesList => Some("projects.read"),
            ProductMethod::ChangesReadFile => Some("projects.read"),
            ProductMethod::ChangesGetGuide => Some("projects.read"),
            ProductMethod::PullGuidesGet => Some("issues.manage"),
            ProductMethod::ChangesSetGuide => Some("projects.change"),
            ProductMethod::ProjectFilesList => Some("projects.read"),
            ProductMethod::ProjectFilesSearch => Some("projects.read"),
            ProductMethod::ProjectFilesRead => Some("projects.read"),
            ProductMethod::ProjectFilesGetBranch => Some("projects.read"),
            ProductMethod::ProjectsListBranches => Some("projects.read"),
            ProductMethod::SessionsSetProfile => Some("sessions.change"),
            ProductMethod::IssueProvidersCloseIssue => Some("issues.change"),
            ProductMethod::IssueProvidersCheck => Some("issues.manage"),
            ProductMethod::ArtifactsRead => Some("artifacts.read"),
            ProductMethod::ArtifactsGet => Some("artifacts.read"),
            ProductMethod::ArtifactsListVersions => Some("artifacts.read"),
            ProductMethod::ArtifactsList => Some("artifacts.read"),
            ProductMethod::ArtifactsMarkOpened => Some("artifacts.read"),
            ProductMethod::ArtifactsAddVersion => Some("artifacts.change"),
            ProductMethod::ArtifactsCreate => Some("artifacts.change"),
            ProductMethod::RecordsList => Some("records.read"),
            ProductMethod::RecordsFollow => Some("records.read"),
            ProductMethod::RecordsGet => Some("records.read"),
            ProductMethod::RecordsSet => Some("records.change"),
            ProductMethod::RecordsDelete => Some("records.change"),
            ProductMethod::ArtifactsListComments => Some("artifacts.read"),
            ProductMethod::ArtifactsListReplies => Some("artifacts.read"),
            ProductMethod::ArtifactsAddComment => Some("artifacts.change"),
            ProductMethod::ArtifactsAddReply => Some("artifacts.change"),
            ProductMethod::ArtifactsResolveComment => Some("artifacts.change"),
            ProductMethod::McpAppsCallTool => Some("plugins.change"),
            ProductMethod::McpAppsGetResource => Some("plugins.change"),
            ProductMethod::McpAppsRelease => Some("plugins.change"),
            ProductMethod::McpAppsSendMessage => Some("plugins.change"),
            ProductMethod::McpAppsSetModelContext => Some("plugins.change"),
            ProductMethod::McpServersList => Some("plugins.manage"),
            ProductMethod::McpServersSave => Some("plugins.manage"),
            ProductMethod::McpServersDelete => Some("plugins.manage"),
            ProductMethod::McpServersCheck => Some("plugins.manage"),
            ProductMethod::McpServersAuthorize => Some("plugins.manage"),
            ProductMethod::McpServersRevoke => Some("plugins.manage"),
            ProductMethod::PluginsListTrusted => Some("plugins.manage"),
            ProductMethod::PluginsRevokeTrust => Some("plugins.manage"),
            ProductMethod::PluginsCreateStarter => Some("plugins.manage"),
            ProductMethod::PluginsReview => Some("plugins.manage"),
            ProductMethod::PluginsInstall => Some("plugins.manage"),
            ProductMethod::PluginsUpdate => Some("plugins.manage"),
            ProductMethod::PluginsList => Some("plugins.manage"),
            ProductMethod::PluginsGetPackage => Some("plugins.manage"),
            ProductMethod::PluginsListCatalog => Some("plugins.manage"),
            ProductMethod::PluginsGetCatalogPackage => Some("plugins.manage"),
            ProductMethod::PluginsUninstall => Some("plugins.manage"),
            ProductMethod::PluginsSetVersionApproved => Some("plugins.manage"),
            ProductMethod::PluginsSetSourceBlocked => Some("plugins.manage"),
            ProductMethod::PluginsSetPinned => Some("plugins.manage"),
            ProductMethod::PluginsGetPermissions => Some("plugins.manage"),
            ProductMethod::PluginsSetPermission => Some("plugins.manage"),
            ProductMethod::PluginsIssueCredential => Some("plugins.manage"),
            ProductMethod::PluginsRevokeCredentials => Some("plugins.manage"),
            ProductMethod::PluginsStopSessions => Some("plugins.manage"),
            ProductMethod::PluginsBeginTransfer => Some("plugins.manage"),
            ProductMethod::PluginsWriteTransfer => Some("plugins.manage"),
            ProductMethod::PluginsReadTransfer => Some("plugins.read"),
            ProductMethod::GithubSetLiveEvents => Some("issues.manage"),
            ProductMethod::GithubGetStatus => Some("issues.manage"),
            ProductMethod::GithubConnect => Some("issues.manage"),
            ProductMethod::GithubCancelConnect => Some("issues.manage"),
            ProductMethod::GithubDisconnect => Some("issues.manage"),
            ProductMethod::GithubListRepositories => Some("issues.manage"),
            ProductMethod::GithubGetFeed => Some("issues.manage"),
            ProductMethod::GithubListIssues => Some("issues.manage"),
            ProductMethod::GithubGetDescription => Some("issues.manage"),
            ProductMethod::GithubGetPull => Some("issues.manage"),
            ProductMethod::GithubListPullFiles => Some("issues.manage"),
            ProductMethod::GithubMergePull => Some("issues.manage"),
            ProductMethod::GithubCreateIssue => Some("issues.manage"),
            ProductMethod::GithubListComments => Some("issues.manage"),
            ProductMethod::GithubAddComment => Some("issues.manage"),
            ProductMethod::GithubAddReaction => Some("issues.manage"),
            ProductMethod::GithubRemoveReaction => Some("issues.manage"),
            ProductMethod::IssuesCreate => Some("issues.change"),
            ProductMethod::IssuesList => Some("issues.read"),
            ProductMethod::IssuesGet => Some("issues.read"),
            ProductMethod::IssuesOpenSlot => Some("issues.change"),
            ProductMethod::IssuesCallSlot => Some("issues.change"),
            ProductMethod::IssuesCloseSlot => Some("issues.change"),
            ProductMethod::IssuesGetText => Some("issues.read"),
            ProductMethod::IssuesUpdate => Some("issues.change"),
            ProductMethod::IssuesSetStatus => Some("issues.change"),
            ProductMethod::IssuesSetLead => Some("issues.change"),
            ProductMethod::IssuesSetHelper => Some("issues.change"),
            ProductMethod::IssuesAddComment => Some("issues.change"),
            ProductMethod::IssuesSetExternalLink => Some("issues.change"),
            ProductMethod::IssuesGetSource => Some("issues.read"),
            ProductMethod::IssuesSetSource => Some("issues.change"),
            ProductMethod::IssuesSyncSource => Some("issues.change"),
            ProductMethod::IssuesGetGithub => Some("issues.read"),
            ProductMethod::IssuesFollow => Some("issues.read"),
            ProductMethod::IssuesListChildren => Some("issues.read"),
            ProductMethod::ArtifactsCreateBlank => Some("artifacts.change"),
            ProductMethod::ArtifactsRename => Some("artifacts.change"),
            ProductMethod::ArtifactsMove => Some("artifacts.change"),
            ProductMethod::ArtifactsDelete => Some("artifacts.change"),
            ProductMethod::ArtifactsListSessions => Some("artifacts.read"),
            ProductMethod::ArtifactsLinkSession => Some("artifacts.change"),
            ProductMethod::ArtifactsUnlinkSession => Some("artifacts.change"),
            ProductMethod::ArtifactsFollow => Some("artifacts.read"),
            ProductMethod::FoldersList => Some("artifacts.read"),
            ProductMethod::FoldersCreate => Some("artifacts.change"),
            ProductMethod::FoldersRename => Some("artifacts.change"),
            ProductMethod::FoldersMove => Some("artifacts.change"),
            ProductMethod::FoldersDelete => Some("artifacts.change"),
            ProductMethod::WorkflowsList => Some("workflows.read"),
            ProductMethod::WorkflowsFollowList => Some("workflows.read"),
            ProductMethod::WorkflowsGet => Some("workflows.read"),
            ProductMethod::WorkflowsSave => Some("workflows.change"),
            ProductMethod::WorkflowsDelete => Some("workflows.change"),
            ProductMethod::WorkflowsRunScript => Some("workflows.change"),
            ProductMethod::WorkflowRunsList => Some("workflows.read"),
            ProductMethod::WorkflowRunsFollowList => Some("workflows.read"),
            ProductMethod::WorkflowRunsGet => Some("workflows.read"),
            ProductMethod::WorkflowRunsFollowView => Some("workflows.read"),
            ProductMethod::WorkflowRunsGetStep => Some("workflows.read"),
            ProductMethod::WorkflowRunsStart => Some("workflows.change"),
            ProductMethod::WorkflowRunsAnswer => Some("workflows.change"),
            ProductMethod::WorkflowRunsStop => Some("workflows.change"),
            ProductMethod::WorkflowRunsRetry => Some("workflows.change"),
            ProductMethod::CloudGetStatus => Some("cloud.manage"),
            ProductMethod::CloudSignIn => Some("cloud.manage"),
            ProductMethod::CloudCancelSignIn => Some("cloud.manage"),
            ProductMethod::CloudDisconnect => Some("cloud.manage"),
            ProductMethod::WebhooksList => Some("cloud.manage"),
            ProductMethod::WebhooksCreate => Some("cloud.manage"),
            ProductMethod::WebhooksSetSigningSecret => Some("cloud.manage"),
            ProductMethod::WebhooksRevoke => Some("cloud.manage"),
            ProductMethod::WebhooksListDeadLetters => Some("cloud.manage"),
            ProductMethod::WebhooksRemoveDeadLetter => Some("cloud.manage"),
            ProductMethod::DocsJoin => Some("docs.read"),
            ProductMethod::DocsKeep => Some("docs.read"),
            ProductMethod::DocsGetPersonKey => Some("docs.read"),
            ProductMethod::DocsGetPart => Some("docs.read"),
            ProductMethod::DocsChange => Some("docs.change"),
            ProductMethod::DocsSetPresence => Some("docs.read"),
            ProductMethod::DocsSaveVersion => Some("docs.change"),
            ProductMethod::DocsLeave => Some("docs.read"),
            ProductMethod::PagesList => Some("pages.read"),
            ProductMethod::PagesFindByArtifact => Some("pages.read"),
            ProductMethod::PagesGet => Some("pages.read"),
            ProductMethod::PagesListReleases => Some("pages.read"),
            ProductMethod::PagesListSaves => Some("pages.read"),
            ProductMethod::PagesListVisits => Some("pages.read"),
            ProductMethod::PagesPublish => Some("pages.publish"),
            ProductMethod::PagesRestoreRelease => Some("pages.publish"),
            ProductMethod::PagesRestoreSave => Some("pages.publish"),
            ProductMethod::PagesSetAccess => Some("pages.share"),
            ProductMethod::PagesReplaceLink => Some("pages.share"),
            ProductMethod::PagesSetOptions => Some("pages.share"),
            ProductMethod::PagesSetLive => Some("pages.share"),
            ProductMethod::PagesSetServerUnlock => Some("pages.share"),
            ProductMethod::PagesUnpublish => Some("pages.publish"),
            ProductMethod::PagesDelete => Some("pages.publish"),
            ProductMethod::PagesInvite => Some("pages.share"),
            ProductMethod::PagesSetRole => Some("pages.share"),
            ProductMethod::PagesRemovePerson => Some("pages.share"),
            ProductMethod::PagesPublishDraft => Some("pages.publish"),
            ProductMethod::PagesCloseDraft => Some("pages.publish"),
            ProductMethod::PagesListPeople => Some("pages.read"),
            ProductMethod::PagesCopy => Some("pages.publish"),
            ProductMethod::PagesCreateArtifact => Some("pages.publish"),
            ProductMethod::PagesGetStanding => Some("pages.read"),
            ProductMethod::CopiesGetStatus => Some("copies.read"),
            ProductMethod::CopiesSet => Some("copies.change"),
            ProductMethod::CopiesSetArtifact => Some("copies.change"),
            ProductMethod::CopiesListComputers => Some("copies.read"),
            ProductMethod::CopiesList => Some("copies.read"),
            ProductMethod::CopiesFind => Some("copies.read"),
            ProductMethod::CopiesRead => Some("copies.read"),
            ProductMethod::AccountKeyGetStatus => Some("accountKey.read"),
            ProductMethod::AccountKeyCreate => Some("accountKey.change"),
            ProductMethod::AccountKeyRequestApproval => Some("accountKey.change"),
            ProductMethod::AccountKeyConfirmRequest => Some("accountKey.change"),
            ProductMethod::AccountKeyCancelRequest => Some("accountKey.change"),
            ProductMethod::AccountKeyListApprovals => Some("accountKey.read"),
            ProductMethod::AccountKeyApprove => Some("accountKey.change"),
            ProductMethod::AccountKeyDeny => Some("accountKey.change"),
            ProductMethod::AccountKeyRecover => Some("accountKey.change"),
            ProductMethod::AccountKeyRecoverWithNessa => Some("accountKey.change"),
            ProductMethod::AccountKeyListDevices => Some("accountKey.read"),
            ProductMethod::AccountKeyRemoveDevice => Some("accountKey.change"),
            ProductMethod::AccountKeySignOutDevice => Some("accountKey.change"),
            ProductMethod::AccountKeyReplaceCode => Some("accountKey.change"),
            ProductMethod::AccountKeyAcceptReplaced => Some("accountKey.change"),
            ProductMethod::AccountKeyStartOver => Some("accountKey.change"),
            ProductMethod::AccountKeySetServerAccess => Some("accountKey.change"),
            ProductMethod::AccountKeySetNessaHelp => Some("accountKey.change"),
            ProductMethod::AccountKeyListUnlocks => Some("accountKey.read"),
            ProductMethod::CloudGetUsage => Some("cloud.manage"),
            ProductMethod::ConnectionAuthenticate => None,
            ProductMethod::ConnectionGet => None,
            ProductMethod::ConnectionRefresh => None,
            ProductMethod::GatewayGetHealth => Some("machines.read"),
            ProductMethod::GatewayGetReach => Some("machines.read"),
            ProductMethod::GatewayGetActivity => Some("machines.manage"),
            ProductMethod::GatewayDrain => Some("machines.manage"),
            ProductMethod::GatewayReopen => Some("machines.manage"),
            ProductMethod::WindowOpenTab => Some("window.change"),
            ProductMethod::WindowShow => Some("window.change"),
            ProductMethod::FollowsStop => None,
            ProductMethod::GatewaySetAutoContinue => Some("machines.manage"),
            ProductMethod::WindowPublish => Some("window.change"),
            ProductMethod::WindowAnswer => Some("window.change"),
            ProductMethod::WindowGet => Some("window.read"),
            ProductMethod::WindowArrange => Some("window.change"),
            ProductMethod::WindowClosePane => Some("window.change"),
            ProductMethod::PreviewsOpen => Some("window.manage"),
            ProductMethod::TerminalsOpen => Some("terminals.manage"),
            ProductMethod::TerminalsList => Some("terminals.manage"),
            ProductMethod::TerminalsAttach => Some("terminals.manage"),
            ProductMethod::TerminalsFocus => Some("terminals.manage"),
            ProductMethod::TerminalsFit => Some("terminals.manage"),
            ProductMethod::TerminalsDetach => Some("terminals.manage"),
            ProductMethod::TerminalsWrite => Some("terminals.manage"),
            ProductMethod::TerminalsGetHistory => Some("terminals.manage"),
            ProductMethod::TerminalsGetText => Some("terminals.manage"),
            ProductMethod::TerminalsClose => Some("terminals.manage"),
            ProductMethod::TerminalsRename => Some("terminals.manage"),
            ProductMethod::TerminalsGetResumeSettings => Some("terminals.manage"),
            ProductMethod::TerminalsSetResumeSettings => Some("terminals.manage"),
            ProductMethod::TerminalsDeleteSaved => Some("terminals.manage"),
            ProductMethod::LocalPagesRequest => Some("terminals.manage"),
            ProductMethod::LocalPagesRead => Some("terminals.manage"),
            ProductMethod::WindowPublishBrowserPages => Some("window.change"),
            ProductMethod::BrowserPagesList => Some("projects.read"),
            ProductMethod::BookmarksList => Some("window.read"),
            ProductMethod::BookmarksFollow => Some("window.read"),
            ProductMethod::BookmarksChange => Some("window.change"),
        }
    }

    pub const fn right(self) -> Option<nessa_types::app_rights::AppMethodRight> {
        match self {
            ProductMethod::CredentialsIssue => None,
            ProductMethod::CredentialsIssueForWindow => None,
            ProductMethod::CredentialsList => None,
            ProductMethod::CredentialsRevoke => None,
            ProductMethod::GroupsList => None,
            ProductMethod::GroupsListMembers => None,
            ProductMethod::GroupsCreate => None,
            ProductMethod::PeopleRename => None,
            ProductMethod::OrganizationGetMembershipSource => None,
            ProductMethod::InvitesCreate => None,
            ProductMethod::InvitesList => None,
            ProductMethod::InvitesRevoke => None,
            ProductMethod::PeopleRemove => None,
            ProductMethod::PeopleRestore => None,
            ProductMethod::PeopleSetRole => None,
            ProductMethod::GroupsRename => None,
            ProductMethod::GroupsMove => None,
            ProductMethod::GroupsDelete => None,
            ProductMethod::GroupsAddMember => None,
            ProductMethod::GroupsRemoveMember => None,
            ProductMethod::CredentialsCreateLoginCode => None,
            ProductMethod::GrantsFollow => None,
            ProductMethod::GrantsSet => None,
            ProductMethod::GrantsRevoke => None,
            ProductMethod::GrantsList => None,
            ProductMethod::LinkedFoldersAdd => None,
            ProductMethod::LinkedFoldersRemove => None,
            ProductMethod::LinkedFoldersList => None,
            ProductMethod::FolderAsksAnswer => None,
            ProductMethod::FolderGrantsSet => None,
            ProductMethod::FolderGrantsRevoke => None,
            ProductMethod::FolderGrantsList => None,
            ProductMethod::OwnersSet => None,
            ProductMethod::OwnersList => None,
            ProductMethod::OwnersListPeople => None,
            ProductMethod::SharesSet => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Sharing,
                access: nessa_types::app_rights::AppRightAccess::Change,
                reach: nessa_types::app_rights::AppRightReach::Own,
            }),
            ProductMethod::SharesRevoke => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Sharing,
                access: nessa_types::app_rights::AppRightAccess::Change,
                reach: nessa_types::app_rights::AppRightReach::Own,
            }),
            ProductMethod::SharesList => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Sharing,
                access: nessa_types::app_rights::AppRightAccess::Read,
                reach: nessa_types::app_rights::AppRightReach::Own,
            }),
            ProductMethod::SharesListReceived => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Sharing,
                access: nessa_types::app_rights::AppRightAccess::Read,
                reach: nessa_types::app_rights::AppRightReach::Everywhere,
            }),
            ProductMethod::SharesListSessions => None,
            ProductMethod::SharesGetCandidates => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Sharing,
                access: nessa_types::app_rights::AppRightAccess::Read,
                reach: nessa_types::app_rights::AppRightReach::Everywhere,
            }),
            ProductMethod::OrganizationListKeys => None,
            ProductMethod::OrganizationAttestGateway => None,
            ProductMethod::OrganizationAttestGuest => None,
            ProductMethod::ShareOffersCreate => None,
            ProductMethod::ShareOffersRevoke => None,
            ProductMethod::ShareOffersList => None,
            ProductMethod::OrganizationLink => None,
            ProductMethod::OrganizationProveGateway => None,
            ProductMethod::OrganizationUnlink => None,
            ProductMethod::EnterpriseGet => None,
            ProductMethod::EnterpriseLeave => None,
            ProductMethod::EnterpriseGetInvite => None,
            ProductMethod::EnterpriseGetWaitingInvite => None,
            ProductMethod::EnterpriseJoin => None,
            ProductMethod::EnterpriseRenewLink => None,
            ProductMethod::EnterpriseListInvites => None,
            ProductMethod::EnterpriseListAdmins => None,
            ProductMethod::EnterprisePrepareChange => None,
            ProductMethod::EnterpriseCreateInvite => None,
            ProductMethod::EnterpriseRevokeInvite => None,
            ProductMethod::EnterpriseRemoveOrganization => None,
            ProductMethod::EnterpriseSetPolicy => None,
            ProductMethod::EnterpriseSetIdentity => None,
            ProductMethod::EnterpriseSetAdmins => None,
            ProductMethod::EnterpriseRenamePerson => None,
            ProductMethod::EnterpriseSuspendPerson => None,
            ProductMethod::EnterpriseRemovePerson => None,
            ProductMethod::EnterpriseRestorePerson => None,
            ProductMethod::EnterpriseListPeople => None,
            ProductMethod::OrganizationGetPolicy => None,
            ProductMethod::OrganizationSetPolicy => None,
            ProductMethod::EnterpriseSearchPeople => None,
            ProductMethod::EnterpriseListTeams => None,
            ProductMethod::OrganizationGetLink => None,
            ProductMethod::GuestsRefresh => None,
            ProductMethod::GuestsGetKey => None,
            ProductMethod::GuestsDial => None,
            ProductMethod::GuestsHangUp => None,
            ProductMethod::VisitorsAttest => None,
            ProductMethod::VisitorsListOffers => None,
            ProductMethod::AgentProfilesList => None,
            ProductMethod::AgentProfilesSave => None,
            ProductMethod::AgentProfilesDelete => None,
            ProductMethod::AgentProfilesAddConnector => None,
            ProductMethod::AgentProfilesRemoveConnector => None,
            ProductMethod::ConnectorsList => None,
            ProductMethod::ConnectorsCreate => None,
            ProductMethod::ConnectorsDelete => None,
            ProductMethod::ConnectorsAuthorize => None,
            ProductMethod::ConnectorsRevoke => None,
            ProductMethod::GithubAppGet => None,
            ProductMethod::GithubAppRegister => None,
            ProductMethod::AgentAccountsList => None,
            ProductMethod::AgentAccountsAdd => None,
            ProductMethod::AgentAccountsRename => None,
            ProductMethod::AgentAccountsSetDefault => None,
            ProductMethod::AgentAccountsSetKey => None,
            ProductMethod::AgentAccountsDelete => None,
            ProductMethod::AgentAccountsGetSignInCommand => None,
            ProductMethod::AwayKeysList => None,
            ProductMethod::AwayKeysSet => None,
            ProductMethod::AwayKeysDelete => None,
            ProductMethod::AwayKeysLend => None,
            ProductMethod::SessionCopiesGet => None,
            ProductMethod::SessionCopiesAdd => None,
            ProductMethod::SessionCopiesOpen => None,
            ProductMethod::SessionCopiesClose => None,
            ProductMethod::SessionCopiesPack => None,
            ProductMethod::SessionCopiesDelete => None,
            ProductMethod::FolderCallsTake => None,
            ProductMethod::FolderCallsAnswer => None,
            ProductMethod::SessionPlacesList => None,
            ProductMethod::SessionPlacesMove => None,
            ProductMethod::HandoversList => None,
            ProductMethod::HandoversListAsks => None,
            ProductMethod::HandoversStart => None,
            ProductMethod::HandoversAccept => None,
            ProductMethod::HandoversDecline => None,
            ProductMethod::HandoversEnd => None,
            ProductMethod::AgentsList => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Agents,
                access: nessa_types::app_rights::AppRightAccess::Read,
                reach: nessa_types::app_rights::AppRightReach::Own,
            }),
            ProductMethod::AgentsListDetails => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Agents,
                access: nessa_types::app_rights::AppRightAccess::Read,
                reach: nessa_types::app_rights::AppRightReach::Own,
            }),
            ProductMethod::AgentsApplyLaunchSources => {
                Some(nessa_types::app_rights::AppMethodRight {
                    group: nessa_types::app_rights::AppRightGroup::Agents,
                    access: nessa_types::app_rights::AppRightAccess::Change,
                    reach: nessa_types::app_rights::AppRightReach::Everywhere,
                })
            }
            ProductMethod::AgentsSetLaunchSource => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Agents,
                access: nessa_types::app_rights::AppRightAccess::Change,
                reach: nessa_types::app_rights::AppRightReach::Everywhere,
            }),
            ProductMethod::AgentsSetNativeHooks => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Agents,
                access: nessa_types::app_rights::AppRightAccess::Change,
                reach: nessa_types::app_rights::AppRightReach::Everywhere,
            }),
            ProductMethod::AgentsFollow => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Agents,
                access: nessa_types::app_rights::AppRightAccess::Read,
                reach: nessa_types::app_rights::AppRightReach::Own,
            }),
            ProductMethod::AgentsListRuntimes => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Agents,
                access: nessa_types::app_rights::AppRightAccess::Read,
                reach: nessa_types::app_rights::AppRightReach::Own,
            }),
            ProductMethod::AgentsCheckRuntimes => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Agents,
                access: nessa_types::app_rights::AppRightAccess::Change,
                reach: nessa_types::app_rights::AppRightReach::Everywhere,
            }),
            ProductMethod::AgentsUpdateRuntimes => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Agents,
                access: nessa_types::app_rights::AppRightAccess::Change,
                reach: nessa_types::app_rights::AppRightReach::Everywhere,
            }),
            ProductMethod::AgentsSetExecutablePath => {
                Some(nessa_types::app_rights::AppMethodRight {
                    group: nessa_types::app_rights::AppRightGroup::Agents,
                    access: nessa_types::app_rights::AppRightAccess::Change,
                    reach: nessa_types::app_rights::AppRightReach::Everywhere,
                })
            }
            ProductMethod::AgentsSetEnabled => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Agents,
                access: nessa_types::app_rights::AppRightAccess::Change,
                reach: nessa_types::app_rights::AppRightReach::Everywhere,
            }),
            ProductMethod::PhonesGetEndpoint => None,
            ProductMethod::PhonesAuthorize => None,
            ProductMethod::PhonesGetAuthorization => None,
            ProductMethod::PhoneAlertsSet => None,
            ProductMethod::PhoneAlertsRemove => None,
            ProductMethod::PairingsCreate => None,
            ProductMethod::PairingsList => None,
            ProductMethod::PairingsGet => None,
            ProductMethod::PairingsApprove => None,
            ProductMethod::PairingsDeny => None,
            ProductMethod::PairingsCancel => None,
            ProductMethod::PairingsSetLinking => None,
            ProductMethod::PairingsSetTunnel => None,
            ProductMethod::PairingsGetTunnel => None,
            ProductMethod::PairingsGetAccountDevices => None,
            ProductMethod::PairingsSetAccountDevices => None,
            ProductMethod::MachinesGetOverview => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Machines,
                access: nessa_types::app_rights::AppRightAccess::Read,
                reach: nessa_types::app_rights::AppRightReach::Everywhere,
            }),
            ProductMethod::PeerGatewaysAdd => None,
            ProductMethod::PeerGatewaysList => None,
            ProductMethod::PeerGatewaysRemove => None,
            ProductMethod::PeerGatewaysSetRelay => None,
            ProductMethod::PeerGatewaysSetCopied => None,
            ProductMethod::RemoteGatewaysList => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Machines,
                access: nessa_types::app_rights::AppRightAccess::Read,
                reach: nessa_types::app_rights::AppRightReach::Everywhere,
            }),
            ProductMethod::RemoteGatewaysAdd => None,
            ProductMethod::RemoteGatewaysRemove => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Machines,
                access: nessa_types::app_rights::AppRightAccess::Change,
                reach: nessa_types::app_rights::AppRightReach::Everywhere,
            }),
            ProductMethod::RemoteGatewaysGetCredential => None,
            ProductMethod::SecretsList => None,
            ProductMethod::SecretsSet => None,
            ProductMethod::SecretsLend => None,
            ProductMethod::SecretsDelete => None,
            ProductMethod::VaultGetStatus => None,
            ProductMethod::VaultCreate => None,
            ProductMethod::VaultUnlock => None,
            ProductMethod::VaultSetPassphrase => None,
            ProductMethod::VaultCreateRecoveryCode => None,
            ProductMethod::VaultConfirmRecoveryCode => None,
            ProductMethod::VaultUnlockWithRecoveryCode => None,
            ProductMethod::VaultLock => None,
            ProductMethod::BoatGetStatus => None,
            ProductMethod::BoatConnect => None,
            ProductMethod::BoatSignIn => None,
            ProductMethod::BoatCancelSignIn => None,
            ProductMethod::BoatDisconnect => None,
            ProductMethod::Agent37GetStatus => None,
            ProductMethod::Agent37Connect => None,
            ProductMethod::Agent37Disconnect => None,
            ProductMethod::BoxesGetProvider => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Machines,
                access: nessa_types::app_rights::AppRightAccess::Read,
                reach: nessa_types::app_rights::AppRightReach::Everywhere,
            }),
            ProductMethod::BoxesSetProvider => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Machines,
                access: nessa_types::app_rights::AppRightAccess::Change,
                reach: nessa_types::app_rights::AppRightReach::Everywhere,
            }),
            ProductMethod::MachineFoldersListPlaces => None,
            ProductMethod::MachineFoldersList => None,
            ProductMethod::MachineFoldersSearch => None,
            ProductMethod::MachineFoldersCreate => None,
            ProductMethod::AwsSetupListProfiles => None,
            ProductMethod::AwsSetupBegin => None,
            ProductMethod::AwsSetupGet => None,
            ProductMethod::AwsSetupPlan => None,
            ProductMethod::AwsSetupGoBack => None,
            ProductMethod::AwsSetupApprove => None,
            ProductMethod::AwsSetupDelete => None,
            ProductMethod::AwsSetupRetry => None,
            ProductMethod::AwsSetupClose => None,
            ProductMethod::AwsSetupGetGateway => None,
            ProductMethod::AwsSetupGetTemplate => None,
            ProductMethod::AwsSignInBegin => None,
            ProductMethod::AwsSignInRenew => None,
            ProductMethod::AwsSignInGet => None,
            ProductMethod::AwsSignInAnswer => None,
            ProductMethod::AwsSignInCancel => None,
            ProductMethod::BoxesList => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Machines,
                access: nessa_types::app_rights::AppRightAccess::Read,
                reach: nessa_types::app_rights::AppRightReach::Everywhere,
            }),
            ProductMethod::BoxesCreate => None,
            ProductMethod::BoxesEnsure => None,
            ProductMethod::BoxesWake => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Machines,
                access: nessa_types::app_rights::AppRightAccess::Change,
                reach: nessa_types::app_rights::AppRightReach::Everywhere,
            }),
            ProductMethod::BoxesSleep => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Machines,
                access: nessa_types::app_rights::AppRightAccess::Change,
                reach: nessa_types::app_rights::AppRightReach::Everywhere,
            }),
            ProductMethod::BoxesRename => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Machines,
                access: nessa_types::app_rights::AppRightAccess::Change,
                reach: nessa_types::app_rights::AppRightReach::Everywhere,
            }),
            ProductMethod::BoxesDelete => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Machines,
                access: nessa_types::app_rights::AppRightAccess::Change,
                reach: nessa_types::app_rights::AppRightReach::Everywhere,
            }),
            ProductMethod::BoxesRemove => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Machines,
                access: nessa_types::app_rights::AppRightAccess::Change,
                reach: nessa_types::app_rights::AppRightReach::Everywhere,
            }),
            ProductMethod::BudgetsList => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Usage,
                access: nessa_types::app_rights::AppRightAccess::Read,
                reach: nessa_types::app_rights::AppRightReach::Everywhere,
            }),
            ProductMethod::BudgetsSet => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Usage,
                access: nessa_types::app_rights::AppRightAccess::Change,
                reach: nessa_types::app_rights::AppRightReach::Everywhere,
            }),
            ProductMethod::BudgetsDelete => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Usage,
                access: nessa_types::app_rights::AppRightAccess::Change,
                reach: nessa_types::app_rights::AppRightReach::Everywhere,
            }),
            ProductMethod::UsageListModelRequests => {
                Some(nessa_types::app_rights::AppMethodRight {
                    group: nessa_types::app_rights::AppRightGroup::Usage,
                    access: nessa_types::app_rights::AppRightAccess::Read,
                    reach: nessa_types::app_rights::AppRightReach::Everywhere,
                })
            }
            ProductMethod::UsageGetSummary => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Usage,
                access: nessa_types::app_rights::AppRightAccess::Read,
                reach: nessa_types::app_rights::AppRightReach::Everywhere,
            }),
            ProductMethod::ModelKeysList => None,
            ProductMethod::ModelKeysSet => None,
            ProductMethod::ModelKeysDelete => None,
            ProductMethod::ComputeAccountsList => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Compute,
                access: nessa_types::app_rights::AppRightAccess::Read,
                reach: nessa_types::app_rights::AppRightReach::Everywhere,
            }),
            ProductMethod::ComputeAccountsConnect => None,
            ProductMethod::ComputeAccountsDisconnect => None,
            ProductMethod::ComputePricesList => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Compute,
                access: nessa_types::app_rights::AppRightAccess::Read,
                reach: nessa_types::app_rights::AppRightReach::Everywhere,
            }),
            ProductMethod::ComputeOffersList => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Compute,
                access: nessa_types::app_rights::AppRightAccess::Read,
                reach: nessa_types::app_rights::AppRightReach::Everywhere,
            }),
            ProductMethod::ComputeGroupsList => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Compute,
                access: nessa_types::app_rights::AppRightAccess::Read,
                reach: nessa_types::app_rights::AppRightReach::Everywhere,
            }),
            ProductMethod::ComputeGroupsGet => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Compute,
                access: nessa_types::app_rights::AppRightAccess::Read,
                reach: nessa_types::app_rights::AppRightReach::Everywhere,
            }),
            ProductMethod::ComputeGroupsStart => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Compute,
                access: nessa_types::app_rights::AppRightAccess::Change,
                reach: nessa_types::app_rights::AppRightReach::Everywhere,
            }),
            ProductMethod::ComputeGroupsStop => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Compute,
                access: nessa_types::app_rights::AppRightAccess::Change,
                reach: nessa_types::app_rights::AppRightReach::Everywhere,
            }),
            ProductMethod::ComputeGroupsListAddresses => {
                Some(nessa_types::app_rights::AppMethodRight {
                    group: nessa_types::app_rights::AppRightGroup::Compute,
                    access: nessa_types::app_rights::AppRightAccess::Read,
                    reach: nessa_types::app_rights::AppRightReach::Everywhere,
                })
            }
            ProductMethod::ComputeGroupsRunScript => {
                Some(nessa_types::app_rights::AppMethodRight {
                    group: nessa_types::app_rights::AppRightGroup::Compute,
                    access: nessa_types::app_rights::AppRightAccess::Change,
                    reach: nessa_types::app_rights::AppRightReach::Everywhere,
                })
            }
            ProductMethod::ComputeJobsStart => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Compute,
                access: nessa_types::app_rights::AppRightAccess::Change,
                reach: nessa_types::app_rights::AppRightReach::Everywhere,
            }),
            ProductMethod::ComputeJobsGet => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Compute,
                access: nessa_types::app_rights::AppRightAccess::Read,
                reach: nessa_types::app_rights::AppRightReach::Everywhere,
            }),
            ProductMethod::ComputeJobsStop => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Compute,
                access: nessa_types::app_rights::AppRightAccess::Change,
                reach: nessa_types::app_rights::AppRightReach::Everywhere,
            }),
            ProductMethod::SimulatorsList => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Simulators,
                access: nessa_types::app_rights::AppRightAccess::Read,
                reach: nessa_types::app_rights::AppRightReach::Everywhere,
            }),
            ProductMethod::SimulatorsGetScreen => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Simulators,
                access: nessa_types::app_rights::AppRightAccess::Read,
                reach: nessa_types::app_rights::AppRightReach::Everywhere,
            }),
            ProductMethod::SimulatorsGetPicture => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Simulators,
                access: nessa_types::app_rights::AppRightAccess::Read,
                reach: nessa_types::app_rights::AppRightReach::Everywhere,
            }),
            ProductMethod::SimulatorsWatch => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Simulators,
                access: nessa_types::app_rights::AppRightAccess::Read,
                reach: nessa_types::app_rights::AppRightReach::Everywhere,
            }),
            ProductMethod::SimulatorsStart => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Simulators,
                access: nessa_types::app_rights::AppRightAccess::Change,
                reach: nessa_types::app_rights::AppRightReach::Everywhere,
            }),
            ProductMethod::SimulatorsStop => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Simulators,
                access: nessa_types::app_rights::AppRightAccess::Change,
                reach: nessa_types::app_rights::AppRightReach::Everywhere,
            }),
            ProductMethod::SimulatorsTap => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Simulators,
                access: nessa_types::app_rights::AppRightAccess::Change,
                reach: nessa_types::app_rights::AppRightReach::Everywhere,
            }),
            ProductMethod::SimulatorsDrag => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Simulators,
                access: nessa_types::app_rights::AppRightAccess::Change,
                reach: nessa_types::app_rights::AppRightReach::Everywhere,
            }),
            ProductMethod::SimulatorsType => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Simulators,
                access: nessa_types::app_rights::AppRightAccess::Change,
                reach: nessa_types::app_rights::AppRightReach::Everywhere,
            }),
            ProductMethod::SimulatorsPress => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Simulators,
                access: nessa_types::app_rights::AppRightAccess::Change,
                reach: nessa_types::app_rights::AppRightReach::Everywhere,
            }),
            ProductMethod::SimulatorsInstall => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Simulators,
                access: nessa_types::app_rights::AppRightAccess::Change,
                reach: nessa_types::app_rights::AppRightReach::Everywhere,
            }),
            ProductMethod::SimulatorsCancelInstall => {
                Some(nessa_types::app_rights::AppMethodRight {
                    group: nessa_types::app_rights::AppRightGroup::Simulators,
                    access: nessa_types::app_rights::AppRightAccess::Change,
                    reach: nessa_types::app_rights::AppRightReach::Everywhere,
                })
            }
            ProductMethod::SessionsCreate => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Sessions,
                access: nessa_types::app_rights::AppRightAccess::Change,
                reach: nessa_types::app_rights::AppRightReach::Own,
            }),
            ProductMethod::SessionsGet => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Sessions,
                access: nessa_types::app_rights::AppRightAccess::Read,
                reach: nessa_types::app_rights::AppRightReach::Own,
            }),
            ProductMethod::SessionsGetRecordsHead => None,
            ProductMethod::SessionsListRecords => None,
            ProductMethod::SessionsList => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Sessions,
                access: nessa_types::app_rights::AppRightAccess::Read,
                reach: nessa_types::app_rights::AppRightReach::Own,
            }),
            ProductMethod::SessionsListAll => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Sessions,
                access: nessa_types::app_rights::AppRightAccess::Read,
                reach: nessa_types::app_rights::AppRightReach::Own,
            }),
            ProductMethod::SessionsSend => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Sessions,
                access: nessa_types::app_rights::AppRightAccess::Change,
                reach: nessa_types::app_rights::AppRightReach::Own,
            }),
            ProductMethod::SessionsSteer => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Sessions,
                access: nessa_types::app_rights::AppRightAccess::Change,
                reach: nessa_types::app_rights::AppRightReach::Own,
            }),
            ProductMethod::TurnsRemove => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Sessions,
                access: nessa_types::app_rights::AppRightAccess::Change,
                reach: nessa_types::app_rights::AppRightReach::Own,
            }),
            ProductMethod::TurnsStop => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Sessions,
                access: nessa_types::app_rights::AppRightAccess::Change,
                reach: nessa_types::app_rights::AppRightReach::Own,
            }),
            ProductMethod::SessionsGetReceipt => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Sessions,
                access: nessa_types::app_rights::AppRightAccess::Read,
                reach: nessa_types::app_rights::AppRightReach::Own,
            }),
            ProductMethod::SessionsAddNote => None,
            ProductMethod::SessionsGetNote => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Sessions,
                access: nessa_types::app_rights::AppRightAccess::Read,
                reach: nessa_types::app_rights::AppRightReach::Own,
            }),
            ProductMethod::ReviewsAnswer => None,
            ProductMethod::ReviewsRead => None,
            ProductMethod::QuestionsRead => None,
            ProductMethod::QuestionsAnswer => None,
            ProductMethod::ReviewsCancel => None,
            ProductMethod::SessionsClose => None,
            ProductMethod::SessionsArchive => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Sessions,
                access: nessa_types::app_rights::AppRightAccess::Change,
                reach: nessa_types::app_rights::AppRightReach::Own,
            }),
            ProductMethod::SessionsUnarchive => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Sessions,
                access: nessa_types::app_rights::AppRightAccess::Change,
                reach: nessa_types::app_rights::AppRightReach::Own,
            }),
            ProductMethod::SessionsSetCompanion => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Sessions,
                access: nessa_types::app_rights::AppRightAccess::Change,
                reach: nessa_types::app_rights::AppRightReach::Own,
            }),
            ProductMethod::SessionsRemoveCompanion => {
                Some(nessa_types::app_rights::AppMethodRight {
                    group: nessa_types::app_rights::AppRightGroup::Sessions,
                    access: nessa_types::app_rights::AppRightAccess::Change,
                    reach: nessa_types::app_rights::AppRightReach::Own,
                })
            }
            ProductMethod::SessionsRename => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Sessions,
                access: nessa_types::app_rights::AppRightAccess::Change,
                reach: nessa_types::app_rights::AppRightReach::Own,
            }),
            ProductMethod::SessionsListDecisions => None,
            ProductMethod::DecisionsSetAutoPick => None,
            ProductMethod::DecisionsExplain => None,
            ProductMethod::DecisionsListSettled => None,
            ProductMethod::DecisionsGetOverview => None,
            ProductMethod::DecisionsGetHelper => None,
            ProductMethod::DecisionsSetHelper => None,
            ProductMethod::DecisionsGetHelperQueue => None,
            ProductMethod::DecisionsShowAnyway => None,
            ProductMethod::DecisionsDeleteHelperNote => None,
            ProductMethod::ProjectsListRules => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Projects,
                access: nessa_types::app_rights::AppRightAccess::Read,
                reach: nessa_types::app_rights::AppRightReach::Own,
            }),
            ProductMethod::ProjectsChangeRule => None,
            ProductMethod::SessionsDelete => None,
            ProductMethod::SessionsReorderTurns => None,
            ProductMethod::AttachmentsBeginUpload => {
                Some(nessa_types::app_rights::AppMethodRight {
                    group: nessa_types::app_rights::AppRightGroup::Artifacts,
                    access: nessa_types::app_rights::AppRightAccess::Change,
                    reach: nessa_types::app_rights::AppRightReach::Own,
                })
            }
            ProductMethod::AttachmentsWriteUpload => {
                Some(nessa_types::app_rights::AppMethodRight {
                    group: nessa_types::app_rights::AppRightGroup::Artifacts,
                    access: nessa_types::app_rights::AppRightAccess::Change,
                    reach: nessa_types::app_rights::AppRightReach::Own,
                })
            }
            ProductMethod::SessionsSetApprovalMode => None,
            ProductMethod::SessionsGetCatalogHead => None,
            ProductMethod::SessionsListCatalog => None,
            ProductMethod::SessionsGetCatalogEntry => None,
            ProductMethod::SessionsFollowView => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Sessions,
                access: nessa_types::app_rights::AppRightAccess::Read,
                reach: nessa_types::app_rights::AppRightReach::Own,
            }),
            ProductMethod::TurnsFollowView => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Sessions,
                access: nessa_types::app_rights::AppRightAccess::Read,
                reach: nessa_types::app_rights::AppRightReach::Own,
            }),
            ProductMethod::SessionsFollowList => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Sessions,
                access: nessa_types::app_rights::AppRightAccess::Read,
                reach: nessa_types::app_rights::AppRightReach::Own,
            }),
            ProductMethod::PermissionRulesList => None,
            ProductMethod::PermissionRulesRevoke => None,
            ProductMethod::ProjectsCreate => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Projects,
                access: nessa_types::app_rights::AppRightAccess::Change,
                reach: nessa_types::app_rights::AppRightReach::Everywhere,
            }),
            ProductMethod::ProjectsList => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Projects,
                access: nessa_types::app_rights::AppRightAccess::Read,
                reach: nessa_types::app_rights::AppRightReach::Own,
            }),
            ProductMethod::ProjectsSetCoordinator => {
                Some(nessa_types::app_rights::AppMethodRight {
                    group: nessa_types::app_rights::AppRightGroup::Projects,
                    access: nessa_types::app_rights::AppRightAccess::Change,
                    reach: nessa_types::app_rights::AppRightReach::Own,
                })
            }
            ProductMethod::ProjectsSetDefaults => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Projects,
                access: nessa_types::app_rights::AppRightAccess::Change,
                reach: nessa_types::app_rights::AppRightReach::Own,
            }),
            ProductMethod::ProjectsSetHome => None,
            ProductMethod::ProjectsPackFolder => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Projects,
                access: nessa_types::app_rights::AppRightAccess::Change,
                reach: nessa_types::app_rights::AppRightReach::Own,
            }),
            ProductMethod::ProjectsReadFolderPack => {
                Some(nessa_types::app_rights::AppMethodRight {
                    group: nessa_types::app_rights::AppRightGroup::Projects,
                    access: nessa_types::app_rights::AppRightAccess::Change,
                    reach: nessa_types::app_rights::AppRightReach::Own,
                })
            }
            ProductMethod::ProjectsGetIcon => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Projects,
                access: nessa_types::app_rights::AppRightAccess::Read,
                reach: nessa_types::app_rights::AppRightReach::Own,
            }),
            ProductMethod::ProjectsWriteFolderPack => None,
            ProductMethod::ReplyStylesGet => None,
            ProductMethod::ReplyStylesSet => None,
            ProductMethod::StepAgentsGet => None,
            ProductMethod::StepAgentsSet => None,
            ProductMethod::SessionsFollow => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Sessions,
                access: nessa_types::app_rights::AppRightAccess::Read,
                reach: nessa_types::app_rights::AppRightReach::Own,
            }),
            ProductMethod::SessionsGetEarlier => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Sessions,
                access: nessa_types::app_rights::AppRightAccess::Read,
                reach: nessa_types::app_rights::AppRightReach::Own,
            }),
            ProductMethod::SessionsGetIdentity => None,
            ProductMethod::SessionsGetTranscript => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Sessions,
                access: nessa_types::app_rights::AppRightAccess::Read,
                reach: nessa_types::app_rights::AppRightReach::Own,
            }),
            ProductMethod::SessionsSearchTranscript => {
                Some(nessa_types::app_rights::AppMethodRight {
                    group: nessa_types::app_rights::AppRightGroup::Sessions,
                    access: nessa_types::app_rights::AppRightAccess::Read,
                    reach: nessa_types::app_rights::AppRightReach::Own,
                })
            }
            ProductMethod::AttachmentsRead => None,
            ProductMethod::SessionsGetActiveTurn => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Sessions,
                access: nessa_types::app_rights::AppRightAccess::Read,
                reach: nessa_types::app_rights::AppRightReach::Own,
            }),
            ProductMethod::SessionsSetModel => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Sessions,
                access: nessa_types::app_rights::AppRightAccess::Change,
                reach: nessa_types::app_rights::AppRightReach::Own,
            }),
            ProductMethod::SessionsSetAgent => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Sessions,
                access: nessa_types::app_rights::AppRightAccess::Change,
                reach: nessa_types::app_rights::AppRightReach::Own,
            }),
            ProductMethod::SessionsStartFresh => None,
            ProductMethod::SessionsFork => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Sessions,
                access: nessa_types::app_rights::AppRightAccess::Change,
                reach: nessa_types::app_rights::AppRightReach::Own,
            }),
            ProductMethod::SessionsGetWebhookCursor => None,
            ProductMethod::SessionsResetWebhookCursor => None,
            ProductMethod::SessionsResetSandbox => None,
            ProductMethod::VoiceGetStatus => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Voice,
                access: nessa_types::app_rights::AppRightAccess::Read,
                reach: nessa_types::app_rights::AppRightReach::Everywhere,
            }),
            ProductMethod::VoiceSetKey => None,
            ProductMethod::VoiceDeleteKey => None,
            ProductMethod::VoiceStartCall => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Voice,
                access: nessa_types::app_rights::AppRightAccess::Change,
                reach: nessa_types::app_rights::AppRightReach::Everywhere,
            }),
            ProductMethod::VoiceCallTool => None,
            ProductMethod::VoiceRenewCall => None,
            ProductMethod::VoiceEndCall => None,
            ProductMethod::ChangesList => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Projects,
                access: nessa_types::app_rights::AppRightAccess::Read,
                reach: nessa_types::app_rights::AppRightReach::Own,
            }),
            ProductMethod::ChangesReadFile => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Projects,
                access: nessa_types::app_rights::AppRightAccess::Read,
                reach: nessa_types::app_rights::AppRightReach::Own,
            }),
            ProductMethod::ChangesGetGuide => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Projects,
                access: nessa_types::app_rights::AppRightAccess::Read,
                reach: nessa_types::app_rights::AppRightReach::Own,
            }),
            ProductMethod::PullGuidesGet => None,
            ProductMethod::ChangesSetGuide => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Projects,
                access: nessa_types::app_rights::AppRightAccess::Change,
                reach: nessa_types::app_rights::AppRightReach::Own,
            }),
            ProductMethod::ProjectFilesList => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Projects,
                access: nessa_types::app_rights::AppRightAccess::Change,
                reach: nessa_types::app_rights::AppRightReach::Own,
            }),
            ProductMethod::ProjectFilesSearch => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Projects,
                access: nessa_types::app_rights::AppRightAccess::Change,
                reach: nessa_types::app_rights::AppRightReach::Own,
            }),
            ProductMethod::ProjectFilesRead => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Projects,
                access: nessa_types::app_rights::AppRightAccess::Change,
                reach: nessa_types::app_rights::AppRightReach::Own,
            }),
            ProductMethod::ProjectFilesGetBranch => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Projects,
                access: nessa_types::app_rights::AppRightAccess::Read,
                reach: nessa_types::app_rights::AppRightReach::Own,
            }),
            ProductMethod::ProjectsListBranches => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Projects,
                access: nessa_types::app_rights::AppRightAccess::Read,
                reach: nessa_types::app_rights::AppRightReach::Own,
            }),
            ProductMethod::SessionsSetProfile => None,
            ProductMethod::IssueProvidersCloseIssue => None,
            ProductMethod::IssueProvidersCheck => None,
            ProductMethod::ArtifactsRead => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Artifacts,
                access: nessa_types::app_rights::AppRightAccess::Read,
                reach: nessa_types::app_rights::AppRightReach::Own,
            }),
            ProductMethod::ArtifactsGet => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Artifacts,
                access: nessa_types::app_rights::AppRightAccess::Read,
                reach: nessa_types::app_rights::AppRightReach::Own,
            }),
            ProductMethod::ArtifactsListVersions => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Artifacts,
                access: nessa_types::app_rights::AppRightAccess::Read,
                reach: nessa_types::app_rights::AppRightReach::Own,
            }),
            ProductMethod::ArtifactsList => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Artifacts,
                access: nessa_types::app_rights::AppRightAccess::Read,
                reach: nessa_types::app_rights::AppRightReach::Own,
            }),
            ProductMethod::ArtifactsMarkOpened => None,
            ProductMethod::ArtifactsAddVersion => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Artifacts,
                access: nessa_types::app_rights::AppRightAccess::Change,
                reach: nessa_types::app_rights::AppRightReach::Own,
            }),
            ProductMethod::ArtifactsCreate => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Artifacts,
                access: nessa_types::app_rights::AppRightAccess::Change,
                reach: nessa_types::app_rights::AppRightReach::Own,
            }),
            ProductMethod::RecordsList => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Records,
                access: nessa_types::app_rights::AppRightAccess::Read,
                reach: nessa_types::app_rights::AppRightReach::Own,
            }),
            ProductMethod::RecordsFollow => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Records,
                access: nessa_types::app_rights::AppRightAccess::Read,
                reach: nessa_types::app_rights::AppRightReach::Own,
            }),
            ProductMethod::RecordsGet => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Records,
                access: nessa_types::app_rights::AppRightAccess::Read,
                reach: nessa_types::app_rights::AppRightReach::Own,
            }),
            ProductMethod::RecordsSet => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Records,
                access: nessa_types::app_rights::AppRightAccess::Change,
                reach: nessa_types::app_rights::AppRightReach::Own,
            }),
            ProductMethod::RecordsDelete => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Records,
                access: nessa_types::app_rights::AppRightAccess::Change,
                reach: nessa_types::app_rights::AppRightReach::Own,
            }),
            ProductMethod::ArtifactsListComments => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Artifacts,
                access: nessa_types::app_rights::AppRightAccess::Read,
                reach: nessa_types::app_rights::AppRightReach::Own,
            }),
            ProductMethod::ArtifactsListReplies => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Artifacts,
                access: nessa_types::app_rights::AppRightAccess::Read,
                reach: nessa_types::app_rights::AppRightReach::Own,
            }),
            ProductMethod::ArtifactsAddComment => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Artifacts,
                access: nessa_types::app_rights::AppRightAccess::Change,
                reach: nessa_types::app_rights::AppRightReach::Own,
            }),
            ProductMethod::ArtifactsAddReply => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Artifacts,
                access: nessa_types::app_rights::AppRightAccess::Change,
                reach: nessa_types::app_rights::AppRightReach::Own,
            }),
            ProductMethod::ArtifactsResolveComment => {
                Some(nessa_types::app_rights::AppMethodRight {
                    group: nessa_types::app_rights::AppRightGroup::Artifacts,
                    access: nessa_types::app_rights::AppRightAccess::Change,
                    reach: nessa_types::app_rights::AppRightReach::Own,
                })
            }
            ProductMethod::McpAppsCallTool => None,
            ProductMethod::McpAppsGetResource => None,
            ProductMethod::McpAppsRelease => None,
            ProductMethod::McpAppsSendMessage => None,
            ProductMethod::McpAppsSetModelContext => None,
            ProductMethod::McpServersList => None,
            ProductMethod::McpServersSave => None,
            ProductMethod::McpServersDelete => None,
            ProductMethod::McpServersCheck => None,
            ProductMethod::McpServersAuthorize => None,
            ProductMethod::McpServersRevoke => None,
            ProductMethod::PluginsListTrusted => None,
            ProductMethod::PluginsRevokeTrust => None,
            ProductMethod::PluginsCreateStarter => None,
            ProductMethod::PluginsReview => None,
            ProductMethod::PluginsInstall => None,
            ProductMethod::PluginsUpdate => None,
            ProductMethod::PluginsList => None,
            ProductMethod::PluginsGetPackage => None,
            ProductMethod::PluginsListCatalog => None,
            ProductMethod::PluginsGetCatalogPackage => None,
            ProductMethod::PluginsUninstall => None,
            ProductMethod::PluginsSetVersionApproved => None,
            ProductMethod::PluginsSetSourceBlocked => None,
            ProductMethod::PluginsSetPinned => None,
            ProductMethod::PluginsGetPermissions => None,
            ProductMethod::PluginsSetPermission => None,
            ProductMethod::PluginsIssueCredential => None,
            ProductMethod::PluginsRevokeCredentials => None,
            ProductMethod::PluginsStopSessions => None,
            ProductMethod::PluginsBeginTransfer => None,
            ProductMethod::PluginsWriteTransfer => None,
            ProductMethod::PluginsReadTransfer => None,
            ProductMethod::GithubSetLiveEvents => None,
            ProductMethod::GithubGetStatus => None,
            ProductMethod::GithubConnect => None,
            ProductMethod::GithubCancelConnect => None,
            ProductMethod::GithubDisconnect => None,
            ProductMethod::GithubListRepositories => None,
            ProductMethod::GithubGetFeed => None,
            ProductMethod::GithubListIssues => None,
            ProductMethod::GithubGetDescription => None,
            ProductMethod::GithubGetPull => None,
            ProductMethod::GithubListPullFiles => None,
            ProductMethod::GithubMergePull => None,
            ProductMethod::GithubCreateIssue => None,
            ProductMethod::GithubListComments => None,
            ProductMethod::GithubAddComment => None,
            ProductMethod::GithubAddReaction => None,
            ProductMethod::GithubRemoveReaction => None,
            ProductMethod::IssuesCreate => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Issues,
                access: nessa_types::app_rights::AppRightAccess::Change,
                reach: nessa_types::app_rights::AppRightReach::Own,
            }),
            ProductMethod::IssuesList => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Issues,
                access: nessa_types::app_rights::AppRightAccess::Read,
                reach: nessa_types::app_rights::AppRightReach::Own,
            }),
            ProductMethod::IssuesGet => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Issues,
                access: nessa_types::app_rights::AppRightAccess::Read,
                reach: nessa_types::app_rights::AppRightReach::Own,
            }),
            ProductMethod::IssuesOpenSlot => None,
            ProductMethod::IssuesCallSlot => None,
            ProductMethod::IssuesCloseSlot => None,
            ProductMethod::IssuesGetText => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Issues,
                access: nessa_types::app_rights::AppRightAccess::Read,
                reach: nessa_types::app_rights::AppRightReach::Own,
            }),
            ProductMethod::IssuesUpdate => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Issues,
                access: nessa_types::app_rights::AppRightAccess::Change,
                reach: nessa_types::app_rights::AppRightReach::Own,
            }),
            ProductMethod::IssuesSetStatus => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Issues,
                access: nessa_types::app_rights::AppRightAccess::Change,
                reach: nessa_types::app_rights::AppRightReach::Own,
            }),
            ProductMethod::IssuesSetLead => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Issues,
                access: nessa_types::app_rights::AppRightAccess::Change,
                reach: nessa_types::app_rights::AppRightReach::Own,
            }),
            ProductMethod::IssuesSetHelper => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Issues,
                access: nessa_types::app_rights::AppRightAccess::Change,
                reach: nessa_types::app_rights::AppRightReach::Own,
            }),
            ProductMethod::IssuesAddComment => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Issues,
                access: nessa_types::app_rights::AppRightAccess::Change,
                reach: nessa_types::app_rights::AppRightReach::Own,
            }),
            ProductMethod::IssuesSetExternalLink => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Issues,
                access: nessa_types::app_rights::AppRightAccess::Change,
                reach: nessa_types::app_rights::AppRightReach::Own,
            }),
            ProductMethod::IssuesGetSource => None,
            ProductMethod::IssuesSetSource => None,
            ProductMethod::IssuesSyncSource => None,
            ProductMethod::IssuesGetGithub => None,
            ProductMethod::IssuesFollow => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Issues,
                access: nessa_types::app_rights::AppRightAccess::Read,
                reach: nessa_types::app_rights::AppRightReach::Own,
            }),
            ProductMethod::IssuesListChildren => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Issues,
                access: nessa_types::app_rights::AppRightAccess::Read,
                reach: nessa_types::app_rights::AppRightReach::Own,
            }),
            ProductMethod::ArtifactsCreateBlank => None,
            ProductMethod::ArtifactsRename => None,
            ProductMethod::ArtifactsMove => None,
            ProductMethod::ArtifactsDelete => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Artifacts,
                access: nessa_types::app_rights::AppRightAccess::Change,
                reach: nessa_types::app_rights::AppRightReach::Own,
            }),
            ProductMethod::ArtifactsListSessions => None,
            ProductMethod::ArtifactsLinkSession => None,
            ProductMethod::ArtifactsUnlinkSession => None,
            ProductMethod::ArtifactsFollow => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Artifacts,
                access: nessa_types::app_rights::AppRightAccess::Read,
                reach: nessa_types::app_rights::AppRightReach::Own,
            }),
            ProductMethod::FoldersList => None,
            ProductMethod::FoldersCreate => None,
            ProductMethod::FoldersRename => None,
            ProductMethod::FoldersMove => None,
            ProductMethod::FoldersDelete => None,
            ProductMethod::WorkflowsList => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Workflows,
                access: nessa_types::app_rights::AppRightAccess::Read,
                reach: nessa_types::app_rights::AppRightReach::Everywhere,
            }),
            ProductMethod::WorkflowsFollowList => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Workflows,
                access: nessa_types::app_rights::AppRightAccess::Read,
                reach: nessa_types::app_rights::AppRightReach::Everywhere,
            }),
            ProductMethod::WorkflowsGet => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Workflows,
                access: nessa_types::app_rights::AppRightAccess::Read,
                reach: nessa_types::app_rights::AppRightReach::Everywhere,
            }),
            ProductMethod::WorkflowsSave => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Workflows,
                access: nessa_types::app_rights::AppRightAccess::Change,
                reach: nessa_types::app_rights::AppRightReach::Everywhere,
            }),
            ProductMethod::WorkflowsDelete => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Workflows,
                access: nessa_types::app_rights::AppRightAccess::Change,
                reach: nessa_types::app_rights::AppRightReach::Everywhere,
            }),
            ProductMethod::WorkflowsRunScript => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Workflows,
                access: nessa_types::app_rights::AppRightAccess::Change,
                reach: nessa_types::app_rights::AppRightReach::Everywhere,
            }),
            ProductMethod::WorkflowRunsList => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Workflows,
                access: nessa_types::app_rights::AppRightAccess::Read,
                reach: nessa_types::app_rights::AppRightReach::Everywhere,
            }),
            ProductMethod::WorkflowRunsFollowList => {
                Some(nessa_types::app_rights::AppMethodRight {
                    group: nessa_types::app_rights::AppRightGroup::Workflows,
                    access: nessa_types::app_rights::AppRightAccess::Read,
                    reach: nessa_types::app_rights::AppRightReach::Everywhere,
                })
            }
            ProductMethod::WorkflowRunsGet => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Workflows,
                access: nessa_types::app_rights::AppRightAccess::Read,
                reach: nessa_types::app_rights::AppRightReach::Everywhere,
            }),
            ProductMethod::WorkflowRunsFollowView => {
                Some(nessa_types::app_rights::AppMethodRight {
                    group: nessa_types::app_rights::AppRightGroup::Workflows,
                    access: nessa_types::app_rights::AppRightAccess::Read,
                    reach: nessa_types::app_rights::AppRightReach::Everywhere,
                })
            }
            ProductMethod::WorkflowRunsGetStep => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Workflows,
                access: nessa_types::app_rights::AppRightAccess::Read,
                reach: nessa_types::app_rights::AppRightReach::Everywhere,
            }),
            ProductMethod::WorkflowRunsStart => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Workflows,
                access: nessa_types::app_rights::AppRightAccess::Change,
                reach: nessa_types::app_rights::AppRightReach::Everywhere,
            }),
            ProductMethod::WorkflowRunsAnswer => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Workflows,
                access: nessa_types::app_rights::AppRightAccess::Change,
                reach: nessa_types::app_rights::AppRightReach::Everywhere,
            }),
            ProductMethod::WorkflowRunsStop => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Workflows,
                access: nessa_types::app_rights::AppRightAccess::Change,
                reach: nessa_types::app_rights::AppRightReach::Everywhere,
            }),
            ProductMethod::WorkflowRunsRetry => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Workflows,
                access: nessa_types::app_rights::AppRightAccess::Change,
                reach: nessa_types::app_rights::AppRightReach::Everywhere,
            }),
            ProductMethod::CloudGetStatus => None,
            ProductMethod::CloudSignIn => None,
            ProductMethod::CloudCancelSignIn => None,
            ProductMethod::CloudDisconnect => None,
            ProductMethod::WebhooksList => None,
            ProductMethod::WebhooksCreate => None,
            ProductMethod::WebhooksSetSigningSecret => None,
            ProductMethod::WebhooksRevoke => None,
            ProductMethod::WebhooksListDeadLetters => None,
            ProductMethod::WebhooksRemoveDeadLetter => None,
            ProductMethod::DocsJoin => None,
            ProductMethod::DocsKeep => None,
            ProductMethod::DocsGetPersonKey => None,
            ProductMethod::DocsGetPart => None,
            ProductMethod::DocsChange => None,
            ProductMethod::DocsSetPresence => None,
            ProductMethod::DocsSaveVersion => None,
            ProductMethod::DocsLeave => None,
            ProductMethod::PagesList => None,
            ProductMethod::PagesFindByArtifact => None,
            ProductMethod::PagesGet => None,
            ProductMethod::PagesListReleases => None,
            ProductMethod::PagesListSaves => None,
            ProductMethod::PagesListVisits => None,
            ProductMethod::PagesPublish => None,
            ProductMethod::PagesRestoreRelease => None,
            ProductMethod::PagesRestoreSave => None,
            ProductMethod::PagesSetAccess => None,
            ProductMethod::PagesReplaceLink => None,
            ProductMethod::PagesSetOptions => None,
            ProductMethod::PagesSetLive => None,
            ProductMethod::PagesSetServerUnlock => None,
            ProductMethod::PagesUnpublish => None,
            ProductMethod::PagesDelete => None,
            ProductMethod::PagesInvite => None,
            ProductMethod::PagesSetRole => None,
            ProductMethod::PagesRemovePerson => None,
            ProductMethod::PagesPublishDraft => None,
            ProductMethod::PagesCloseDraft => None,
            ProductMethod::PagesListPeople => None,
            ProductMethod::PagesCopy => None,
            ProductMethod::PagesCreateArtifact => None,
            ProductMethod::PagesGetStanding => None,
            ProductMethod::CopiesGetStatus => None,
            ProductMethod::CopiesSet => None,
            ProductMethod::CopiesSetArtifact => None,
            ProductMethod::CopiesListComputers => None,
            ProductMethod::CopiesList => None,
            ProductMethod::CopiesFind => None,
            ProductMethod::CopiesRead => None,
            ProductMethod::AccountKeyGetStatus => None,
            ProductMethod::AccountKeyCreate => None,
            ProductMethod::AccountKeyRequestApproval => None,
            ProductMethod::AccountKeyConfirmRequest => None,
            ProductMethod::AccountKeyCancelRequest => None,
            ProductMethod::AccountKeyListApprovals => None,
            ProductMethod::AccountKeyApprove => None,
            ProductMethod::AccountKeyDeny => None,
            ProductMethod::AccountKeyRecover => None,
            ProductMethod::AccountKeyRecoverWithNessa => None,
            ProductMethod::AccountKeyListDevices => None,
            ProductMethod::AccountKeyRemoveDevice => None,
            ProductMethod::AccountKeySignOutDevice => None,
            ProductMethod::AccountKeyReplaceCode => None,
            ProductMethod::AccountKeyAcceptReplaced => None,
            ProductMethod::AccountKeyStartOver => None,
            ProductMethod::AccountKeySetServerAccess => None,
            ProductMethod::AccountKeySetNessaHelp => None,
            ProductMethod::AccountKeyListUnlocks => None,
            ProductMethod::CloudGetUsage => None,
            ProductMethod::ConnectionAuthenticate => None,
            ProductMethod::ConnectionGet => None,
            ProductMethod::ConnectionRefresh => None,
            ProductMethod::GatewayGetHealth => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Machines,
                access: nessa_types::app_rights::AppRightAccess::Read,
                reach: nessa_types::app_rights::AppRightReach::Everywhere,
            }),
            ProductMethod::GatewayGetReach => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Machines,
                access: nessa_types::app_rights::AppRightAccess::Read,
                reach: nessa_types::app_rights::AppRightReach::Everywhere,
            }),
            ProductMethod::GatewayGetActivity => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Machines,
                access: nessa_types::app_rights::AppRightAccess::Read,
                reach: nessa_types::app_rights::AppRightReach::Everywhere,
            }),
            ProductMethod::GatewayDrain => None,
            ProductMethod::GatewayReopen => None,
            ProductMethod::WindowOpenTab => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Window,
                access: nessa_types::app_rights::AppRightAccess::Change,
                reach: nessa_types::app_rights::AppRightReach::Own,
            }),
            ProductMethod::WindowShow => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Window,
                access: nessa_types::app_rights::AppRightAccess::Change,
                reach: nessa_types::app_rights::AppRightReach::Own,
            }),
            ProductMethod::FollowsStop => None,
            ProductMethod::GatewaySetAutoContinue => None,
            ProductMethod::WindowPublish => None,
            ProductMethod::WindowAnswer => None,
            ProductMethod::WindowGet => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Window,
                access: nessa_types::app_rights::AppRightAccess::Read,
                reach: nessa_types::app_rights::AppRightReach::Everywhere,
            }),
            ProductMethod::WindowArrange => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Window,
                access: nessa_types::app_rights::AppRightAccess::Change,
                reach: nessa_types::app_rights::AppRightReach::Everywhere,
            }),
            ProductMethod::WindowClosePane => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Window,
                access: nessa_types::app_rights::AppRightAccess::Change,
                reach: nessa_types::app_rights::AppRightReach::Everywhere,
            }),
            ProductMethod::PreviewsOpen => None,
            ProductMethod::TerminalsOpen => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Terminals,
                access: nessa_types::app_rights::AppRightAccess::Change,
                reach: nessa_types::app_rights::AppRightReach::Everywhere,
            }),
            ProductMethod::TerminalsList => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Terminals,
                access: nessa_types::app_rights::AppRightAccess::Read,
                reach: nessa_types::app_rights::AppRightReach::Everywhere,
            }),
            ProductMethod::TerminalsAttach => None,
            ProductMethod::TerminalsFocus => None,
            ProductMethod::TerminalsFit => None,
            ProductMethod::TerminalsDetach => None,
            ProductMethod::TerminalsWrite => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Terminals,
                access: nessa_types::app_rights::AppRightAccess::Change,
                reach: nessa_types::app_rights::AppRightReach::Everywhere,
            }),
            ProductMethod::TerminalsGetHistory => None,
            ProductMethod::TerminalsGetText => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Terminals,
                access: nessa_types::app_rights::AppRightAccess::Read,
                reach: nessa_types::app_rights::AppRightReach::Everywhere,
            }),
            ProductMethod::TerminalsClose => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Terminals,
                access: nessa_types::app_rights::AppRightAccess::Change,
                reach: nessa_types::app_rights::AppRightReach::Everywhere,
            }),
            ProductMethod::TerminalsRename => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Terminals,
                access: nessa_types::app_rights::AppRightAccess::Change,
                reach: nessa_types::app_rights::AppRightReach::Everywhere,
            }),
            ProductMethod::TerminalsGetResumeSettings => None,
            ProductMethod::TerminalsSetResumeSettings => None,
            ProductMethod::TerminalsDeleteSaved => None,
            ProductMethod::LocalPagesRequest => None,
            ProductMethod::LocalPagesRead => None,
            ProductMethod::WindowPublishBrowserPages => None,
            ProductMethod::BrowserPagesList => None,
            ProductMethod::BookmarksList => None,
            ProductMethod::BookmarksFollow => None,
            ProductMethod::BookmarksChange => None,
        }
    }

    pub const fn every_caller(self) -> bool {
        match self {
            ProductMethod::CredentialsIssue => false,
            ProductMethod::CredentialsIssueForWindow => false,
            ProductMethod::CredentialsList => false,
            ProductMethod::CredentialsRevoke => false,
            ProductMethod::GroupsList => false,
            ProductMethod::GroupsListMembers => false,
            ProductMethod::GroupsCreate => false,
            ProductMethod::PeopleRename => false,
            ProductMethod::OrganizationGetMembershipSource => false,
            ProductMethod::InvitesCreate => false,
            ProductMethod::InvitesList => false,
            ProductMethod::InvitesRevoke => false,
            ProductMethod::PeopleRemove => false,
            ProductMethod::PeopleRestore => false,
            ProductMethod::PeopleSetRole => false,
            ProductMethod::GroupsRename => false,
            ProductMethod::GroupsMove => false,
            ProductMethod::GroupsDelete => false,
            ProductMethod::GroupsAddMember => false,
            ProductMethod::GroupsRemoveMember => false,
            ProductMethod::CredentialsCreateLoginCode => false,
            ProductMethod::GrantsFollow => false,
            ProductMethod::GrantsSet => false,
            ProductMethod::GrantsRevoke => false,
            ProductMethod::GrantsList => false,
            ProductMethod::LinkedFoldersAdd => false,
            ProductMethod::LinkedFoldersRemove => false,
            ProductMethod::LinkedFoldersList => false,
            ProductMethod::FolderAsksAnswer => false,
            ProductMethod::FolderGrantsSet => false,
            ProductMethod::FolderGrantsRevoke => false,
            ProductMethod::FolderGrantsList => false,
            ProductMethod::OwnersSet => false,
            ProductMethod::OwnersList => false,
            ProductMethod::OwnersListPeople => false,
            ProductMethod::SharesSet => false,
            ProductMethod::SharesRevoke => false,
            ProductMethod::SharesList => false,
            ProductMethod::SharesListReceived => false,
            ProductMethod::SharesListSessions => false,
            ProductMethod::SharesGetCandidates => false,
            ProductMethod::OrganizationListKeys => false,
            ProductMethod::OrganizationAttestGateway => false,
            ProductMethod::OrganizationAttestGuest => false,
            ProductMethod::ShareOffersCreate => false,
            ProductMethod::ShareOffersRevoke => false,
            ProductMethod::ShareOffersList => false,
            ProductMethod::OrganizationLink => false,
            ProductMethod::OrganizationProveGateway => false,
            ProductMethod::OrganizationUnlink => false,
            ProductMethod::EnterpriseGet => false,
            ProductMethod::EnterpriseLeave => false,
            ProductMethod::EnterpriseGetInvite => false,
            ProductMethod::EnterpriseGetWaitingInvite => false,
            ProductMethod::EnterpriseJoin => false,
            ProductMethod::EnterpriseRenewLink => false,
            ProductMethod::EnterpriseListInvites => false,
            ProductMethod::EnterpriseListAdmins => false,
            ProductMethod::EnterprisePrepareChange => false,
            ProductMethod::EnterpriseCreateInvite => false,
            ProductMethod::EnterpriseRevokeInvite => false,
            ProductMethod::EnterpriseRemoveOrganization => false,
            ProductMethod::EnterpriseSetPolicy => false,
            ProductMethod::EnterpriseSetIdentity => false,
            ProductMethod::EnterpriseSetAdmins => false,
            ProductMethod::EnterpriseRenamePerson => false,
            ProductMethod::EnterpriseSuspendPerson => false,
            ProductMethod::EnterpriseRemovePerson => false,
            ProductMethod::EnterpriseRestorePerson => false,
            ProductMethod::EnterpriseListPeople => false,
            ProductMethod::OrganizationGetPolicy => false,
            ProductMethod::OrganizationSetPolicy => false,
            ProductMethod::EnterpriseSearchPeople => false,
            ProductMethod::EnterpriseListTeams => false,
            ProductMethod::OrganizationGetLink => false,
            ProductMethod::GuestsRefresh => false,
            ProductMethod::GuestsGetKey => false,
            ProductMethod::GuestsDial => false,
            ProductMethod::GuestsHangUp => false,
            ProductMethod::VisitorsAttest => false,
            ProductMethod::VisitorsListOffers => false,
            ProductMethod::AgentProfilesList => false,
            ProductMethod::AgentProfilesSave => false,
            ProductMethod::AgentProfilesDelete => false,
            ProductMethod::AgentProfilesAddConnector => false,
            ProductMethod::AgentProfilesRemoveConnector => false,
            ProductMethod::ConnectorsList => false,
            ProductMethod::ConnectorsCreate => false,
            ProductMethod::ConnectorsDelete => false,
            ProductMethod::ConnectorsAuthorize => false,
            ProductMethod::ConnectorsRevoke => false,
            ProductMethod::GithubAppGet => false,
            ProductMethod::GithubAppRegister => false,
            ProductMethod::AgentAccountsList => false,
            ProductMethod::AgentAccountsAdd => false,
            ProductMethod::AgentAccountsRename => false,
            ProductMethod::AgentAccountsSetDefault => false,
            ProductMethod::AgentAccountsSetKey => false,
            ProductMethod::AgentAccountsDelete => false,
            ProductMethod::AgentAccountsGetSignInCommand => false,
            ProductMethod::AwayKeysList => false,
            ProductMethod::AwayKeysSet => false,
            ProductMethod::AwayKeysDelete => false,
            ProductMethod::AwayKeysLend => false,
            ProductMethod::SessionCopiesGet => false,
            ProductMethod::SessionCopiesAdd => false,
            ProductMethod::SessionCopiesOpen => false,
            ProductMethod::SessionCopiesClose => false,
            ProductMethod::SessionCopiesPack => false,
            ProductMethod::SessionCopiesDelete => false,
            ProductMethod::FolderCallsTake => false,
            ProductMethod::FolderCallsAnswer => false,
            ProductMethod::SessionPlacesList => false,
            ProductMethod::SessionPlacesMove => false,
            ProductMethod::HandoversList => false,
            ProductMethod::HandoversListAsks => false,
            ProductMethod::HandoversStart => false,
            ProductMethod::HandoversAccept => false,
            ProductMethod::HandoversDecline => false,
            ProductMethod::HandoversEnd => false,
            ProductMethod::AgentsList => false,
            ProductMethod::AgentsListDetails => false,
            ProductMethod::AgentsApplyLaunchSources => false,
            ProductMethod::AgentsSetLaunchSource => false,
            ProductMethod::AgentsSetNativeHooks => false,
            ProductMethod::AgentsFollow => false,
            ProductMethod::AgentsListRuntimes => false,
            ProductMethod::AgentsCheckRuntimes => false,
            ProductMethod::AgentsUpdateRuntimes => false,
            ProductMethod::AgentsSetExecutablePath => false,
            ProductMethod::AgentsSetEnabled => false,
            ProductMethod::PhonesGetEndpoint => false,
            ProductMethod::PhonesAuthorize => false,
            ProductMethod::PhonesGetAuthorization => false,
            ProductMethod::PhoneAlertsSet => false,
            ProductMethod::PhoneAlertsRemove => false,
            ProductMethod::PairingsCreate => false,
            ProductMethod::PairingsList => false,
            ProductMethod::PairingsGet => false,
            ProductMethod::PairingsApprove => false,
            ProductMethod::PairingsDeny => false,
            ProductMethod::PairingsCancel => false,
            ProductMethod::PairingsSetLinking => false,
            ProductMethod::PairingsSetTunnel => false,
            ProductMethod::PairingsGetTunnel => false,
            ProductMethod::PairingsGetAccountDevices => false,
            ProductMethod::PairingsSetAccountDevices => false,
            ProductMethod::MachinesGetOverview => false,
            ProductMethod::PeerGatewaysAdd => false,
            ProductMethod::PeerGatewaysList => false,
            ProductMethod::PeerGatewaysRemove => false,
            ProductMethod::PeerGatewaysSetRelay => false,
            ProductMethod::PeerGatewaysSetCopied => false,
            ProductMethod::RemoteGatewaysList => false,
            ProductMethod::RemoteGatewaysAdd => false,
            ProductMethod::RemoteGatewaysRemove => false,
            ProductMethod::RemoteGatewaysGetCredential => false,
            ProductMethod::SecretsList => false,
            ProductMethod::SecretsSet => false,
            ProductMethod::SecretsLend => false,
            ProductMethod::SecretsDelete => false,
            ProductMethod::VaultGetStatus => false,
            ProductMethod::VaultCreate => false,
            ProductMethod::VaultUnlock => false,
            ProductMethod::VaultSetPassphrase => false,
            ProductMethod::VaultCreateRecoveryCode => false,
            ProductMethod::VaultConfirmRecoveryCode => false,
            ProductMethod::VaultUnlockWithRecoveryCode => false,
            ProductMethod::VaultLock => false,
            ProductMethod::BoatGetStatus => false,
            ProductMethod::BoatConnect => false,
            ProductMethod::BoatSignIn => false,
            ProductMethod::BoatCancelSignIn => false,
            ProductMethod::BoatDisconnect => false,
            ProductMethod::Agent37GetStatus => false,
            ProductMethod::Agent37Connect => false,
            ProductMethod::Agent37Disconnect => false,
            ProductMethod::BoxesGetProvider => false,
            ProductMethod::BoxesSetProvider => false,
            ProductMethod::MachineFoldersListPlaces => false,
            ProductMethod::MachineFoldersList => false,
            ProductMethod::MachineFoldersSearch => false,
            ProductMethod::MachineFoldersCreate => false,
            ProductMethod::AwsSetupListProfiles => false,
            ProductMethod::AwsSetupBegin => false,
            ProductMethod::AwsSetupGet => false,
            ProductMethod::AwsSetupPlan => false,
            ProductMethod::AwsSetupGoBack => false,
            ProductMethod::AwsSetupApprove => false,
            ProductMethod::AwsSetupDelete => false,
            ProductMethod::AwsSetupRetry => false,
            ProductMethod::AwsSetupClose => false,
            ProductMethod::AwsSetupGetGateway => false,
            ProductMethod::AwsSetupGetTemplate => false,
            ProductMethod::AwsSignInBegin => false,
            ProductMethod::AwsSignInRenew => false,
            ProductMethod::AwsSignInGet => false,
            ProductMethod::AwsSignInAnswer => false,
            ProductMethod::AwsSignInCancel => false,
            ProductMethod::BoxesList => false,
            ProductMethod::BoxesCreate => false,
            ProductMethod::BoxesEnsure => false,
            ProductMethod::BoxesWake => false,
            ProductMethod::BoxesSleep => false,
            ProductMethod::BoxesRename => false,
            ProductMethod::BoxesDelete => false,
            ProductMethod::BoxesRemove => false,
            ProductMethod::BudgetsList => false,
            ProductMethod::BudgetsSet => false,
            ProductMethod::BudgetsDelete => false,
            ProductMethod::UsageListModelRequests => false,
            ProductMethod::UsageGetSummary => false,
            ProductMethod::ModelKeysList => false,
            ProductMethod::ModelKeysSet => false,
            ProductMethod::ModelKeysDelete => false,
            ProductMethod::ComputeAccountsList => false,
            ProductMethod::ComputeAccountsConnect => false,
            ProductMethod::ComputeAccountsDisconnect => false,
            ProductMethod::ComputePricesList => false,
            ProductMethod::ComputeOffersList => false,
            ProductMethod::ComputeGroupsList => false,
            ProductMethod::ComputeGroupsGet => false,
            ProductMethod::ComputeGroupsStart => false,
            ProductMethod::ComputeGroupsStop => false,
            ProductMethod::ComputeGroupsListAddresses => false,
            ProductMethod::ComputeGroupsRunScript => false,
            ProductMethod::ComputeJobsStart => false,
            ProductMethod::ComputeJobsGet => false,
            ProductMethod::ComputeJobsStop => false,
            ProductMethod::SimulatorsList => false,
            ProductMethod::SimulatorsGetScreen => false,
            ProductMethod::SimulatorsGetPicture => false,
            ProductMethod::SimulatorsWatch => false,
            ProductMethod::SimulatorsStart => false,
            ProductMethod::SimulatorsStop => false,
            ProductMethod::SimulatorsTap => false,
            ProductMethod::SimulatorsDrag => false,
            ProductMethod::SimulatorsType => false,
            ProductMethod::SimulatorsPress => false,
            ProductMethod::SimulatorsInstall => false,
            ProductMethod::SimulatorsCancelInstall => false,
            ProductMethod::SessionsCreate => false,
            ProductMethod::SessionsGet => false,
            ProductMethod::SessionsGetRecordsHead => false,
            ProductMethod::SessionsListRecords => false,
            ProductMethod::SessionsList => false,
            ProductMethod::SessionsListAll => false,
            ProductMethod::SessionsSend => false,
            ProductMethod::SessionsSteer => false,
            ProductMethod::TurnsRemove => false,
            ProductMethod::TurnsStop => false,
            ProductMethod::SessionsGetReceipt => false,
            ProductMethod::SessionsAddNote => false,
            ProductMethod::SessionsGetNote => false,
            ProductMethod::ReviewsAnswer => false,
            ProductMethod::ReviewsRead => false,
            ProductMethod::QuestionsRead => false,
            ProductMethod::QuestionsAnswer => false,
            ProductMethod::ReviewsCancel => false,
            ProductMethod::SessionsClose => false,
            ProductMethod::SessionsArchive => false,
            ProductMethod::SessionsUnarchive => false,
            ProductMethod::SessionsSetCompanion => false,
            ProductMethod::SessionsRemoveCompanion => false,
            ProductMethod::SessionsRename => false,
            ProductMethod::SessionsListDecisions => false,
            ProductMethod::DecisionsSetAutoPick => false,
            ProductMethod::DecisionsExplain => false,
            ProductMethod::DecisionsListSettled => false,
            ProductMethod::DecisionsGetOverview => false,
            ProductMethod::DecisionsGetHelper => false,
            ProductMethod::DecisionsSetHelper => false,
            ProductMethod::DecisionsGetHelperQueue => false,
            ProductMethod::DecisionsShowAnyway => false,
            ProductMethod::DecisionsDeleteHelperNote => false,
            ProductMethod::ProjectsListRules => false,
            ProductMethod::ProjectsChangeRule => false,
            ProductMethod::SessionsDelete => false,
            ProductMethod::SessionsReorderTurns => false,
            ProductMethod::AttachmentsBeginUpload => false,
            ProductMethod::AttachmentsWriteUpload => false,
            ProductMethod::SessionsSetApprovalMode => false,
            ProductMethod::SessionsGetCatalogHead => false,
            ProductMethod::SessionsListCatalog => false,
            ProductMethod::SessionsGetCatalogEntry => false,
            ProductMethod::SessionsFollowView => false,
            ProductMethod::TurnsFollowView => false,
            ProductMethod::SessionsFollowList => false,
            ProductMethod::PermissionRulesList => false,
            ProductMethod::PermissionRulesRevoke => false,
            ProductMethod::ProjectsCreate => false,
            ProductMethod::ProjectsList => false,
            ProductMethod::ProjectsSetCoordinator => false,
            ProductMethod::ProjectsSetDefaults => false,
            ProductMethod::ProjectsSetHome => false,
            ProductMethod::ProjectsPackFolder => false,
            ProductMethod::ProjectsReadFolderPack => false,
            ProductMethod::ProjectsGetIcon => false,
            ProductMethod::ProjectsWriteFolderPack => false,
            ProductMethod::ReplyStylesGet => false,
            ProductMethod::ReplyStylesSet => false,
            ProductMethod::StepAgentsGet => false,
            ProductMethod::StepAgentsSet => false,
            ProductMethod::SessionsFollow => false,
            ProductMethod::SessionsGetEarlier => false,
            ProductMethod::SessionsGetIdentity => false,
            ProductMethod::SessionsGetTranscript => false,
            ProductMethod::SessionsSearchTranscript => false,
            ProductMethod::AttachmentsRead => false,
            ProductMethod::SessionsGetActiveTurn => false,
            ProductMethod::SessionsSetModel => false,
            ProductMethod::SessionsSetAgent => false,
            ProductMethod::SessionsStartFresh => false,
            ProductMethod::SessionsFork => false,
            ProductMethod::SessionsGetWebhookCursor => false,
            ProductMethod::SessionsResetWebhookCursor => false,
            ProductMethod::SessionsResetSandbox => false,
            ProductMethod::VoiceGetStatus => false,
            ProductMethod::VoiceSetKey => false,
            ProductMethod::VoiceDeleteKey => false,
            ProductMethod::VoiceStartCall => false,
            ProductMethod::VoiceCallTool => false,
            ProductMethod::VoiceRenewCall => false,
            ProductMethod::VoiceEndCall => false,
            ProductMethod::ChangesList => false,
            ProductMethod::ChangesReadFile => false,
            ProductMethod::ChangesGetGuide => false,
            ProductMethod::PullGuidesGet => false,
            ProductMethod::ChangesSetGuide => false,
            ProductMethod::ProjectFilesList => false,
            ProductMethod::ProjectFilesSearch => false,
            ProductMethod::ProjectFilesRead => false,
            ProductMethod::ProjectFilesGetBranch => false,
            ProductMethod::ProjectsListBranches => false,
            ProductMethod::SessionsSetProfile => false,
            ProductMethod::IssueProvidersCloseIssue => false,
            ProductMethod::IssueProvidersCheck => false,
            ProductMethod::ArtifactsRead => false,
            ProductMethod::ArtifactsGet => false,
            ProductMethod::ArtifactsListVersions => false,
            ProductMethod::ArtifactsList => false,
            ProductMethod::ArtifactsMarkOpened => false,
            ProductMethod::ArtifactsAddVersion => false,
            ProductMethod::ArtifactsCreate => false,
            ProductMethod::RecordsList => false,
            ProductMethod::RecordsFollow => false,
            ProductMethod::RecordsGet => false,
            ProductMethod::RecordsSet => false,
            ProductMethod::RecordsDelete => false,
            ProductMethod::ArtifactsListComments => false,
            ProductMethod::ArtifactsListReplies => false,
            ProductMethod::ArtifactsAddComment => false,
            ProductMethod::ArtifactsAddReply => false,
            ProductMethod::ArtifactsResolveComment => false,
            ProductMethod::McpAppsCallTool => false,
            ProductMethod::McpAppsGetResource => false,
            ProductMethod::McpAppsRelease => false,
            ProductMethod::McpAppsSendMessage => false,
            ProductMethod::McpAppsSetModelContext => false,
            ProductMethod::McpServersList => false,
            ProductMethod::McpServersSave => false,
            ProductMethod::McpServersDelete => false,
            ProductMethod::McpServersCheck => false,
            ProductMethod::McpServersAuthorize => false,
            ProductMethod::McpServersRevoke => false,
            ProductMethod::PluginsListTrusted => false,
            ProductMethod::PluginsRevokeTrust => false,
            ProductMethod::PluginsCreateStarter => false,
            ProductMethod::PluginsReview => false,
            ProductMethod::PluginsInstall => false,
            ProductMethod::PluginsUpdate => false,
            ProductMethod::PluginsList => false,
            ProductMethod::PluginsGetPackage => false,
            ProductMethod::PluginsListCatalog => false,
            ProductMethod::PluginsGetCatalogPackage => false,
            ProductMethod::PluginsUninstall => false,
            ProductMethod::PluginsSetVersionApproved => false,
            ProductMethod::PluginsSetSourceBlocked => false,
            ProductMethod::PluginsSetPinned => false,
            ProductMethod::PluginsGetPermissions => false,
            ProductMethod::PluginsSetPermission => false,
            ProductMethod::PluginsIssueCredential => false,
            ProductMethod::PluginsRevokeCredentials => false,
            ProductMethod::PluginsStopSessions => false,
            ProductMethod::PluginsBeginTransfer => false,
            ProductMethod::PluginsWriteTransfer => false,
            ProductMethod::PluginsReadTransfer => false,
            ProductMethod::GithubSetLiveEvents => false,
            ProductMethod::GithubGetStatus => false,
            ProductMethod::GithubConnect => false,
            ProductMethod::GithubCancelConnect => false,
            ProductMethod::GithubDisconnect => false,
            ProductMethod::GithubListRepositories => false,
            ProductMethod::GithubGetFeed => false,
            ProductMethod::GithubListIssues => false,
            ProductMethod::GithubGetDescription => false,
            ProductMethod::GithubGetPull => false,
            ProductMethod::GithubListPullFiles => false,
            ProductMethod::GithubMergePull => false,
            ProductMethod::GithubCreateIssue => false,
            ProductMethod::GithubListComments => false,
            ProductMethod::GithubAddComment => false,
            ProductMethod::GithubAddReaction => false,
            ProductMethod::GithubRemoveReaction => false,
            ProductMethod::IssuesCreate => false,
            ProductMethod::IssuesList => false,
            ProductMethod::IssuesGet => false,
            ProductMethod::IssuesOpenSlot => false,
            ProductMethod::IssuesCallSlot => false,
            ProductMethod::IssuesCloseSlot => false,
            ProductMethod::IssuesGetText => false,
            ProductMethod::IssuesUpdate => false,
            ProductMethod::IssuesSetStatus => false,
            ProductMethod::IssuesSetLead => false,
            ProductMethod::IssuesSetHelper => false,
            ProductMethod::IssuesAddComment => false,
            ProductMethod::IssuesSetExternalLink => false,
            ProductMethod::IssuesGetSource => false,
            ProductMethod::IssuesSetSource => false,
            ProductMethod::IssuesSyncSource => false,
            ProductMethod::IssuesGetGithub => false,
            ProductMethod::IssuesFollow => false,
            ProductMethod::IssuesListChildren => false,
            ProductMethod::ArtifactsCreateBlank => false,
            ProductMethod::ArtifactsRename => false,
            ProductMethod::ArtifactsMove => false,
            ProductMethod::ArtifactsDelete => false,
            ProductMethod::ArtifactsListSessions => false,
            ProductMethod::ArtifactsLinkSession => false,
            ProductMethod::ArtifactsUnlinkSession => false,
            ProductMethod::ArtifactsFollow => false,
            ProductMethod::FoldersList => false,
            ProductMethod::FoldersCreate => false,
            ProductMethod::FoldersRename => false,
            ProductMethod::FoldersMove => false,
            ProductMethod::FoldersDelete => false,
            ProductMethod::WorkflowsList => false,
            ProductMethod::WorkflowsFollowList => false,
            ProductMethod::WorkflowsGet => false,
            ProductMethod::WorkflowsSave => false,
            ProductMethod::WorkflowsDelete => false,
            ProductMethod::WorkflowsRunScript => false,
            ProductMethod::WorkflowRunsList => false,
            ProductMethod::WorkflowRunsFollowList => false,
            ProductMethod::WorkflowRunsGet => false,
            ProductMethod::WorkflowRunsFollowView => false,
            ProductMethod::WorkflowRunsGetStep => false,
            ProductMethod::WorkflowRunsStart => false,
            ProductMethod::WorkflowRunsAnswer => false,
            ProductMethod::WorkflowRunsStop => false,
            ProductMethod::WorkflowRunsRetry => false,
            ProductMethod::CloudGetStatus => false,
            ProductMethod::CloudSignIn => false,
            ProductMethod::CloudCancelSignIn => false,
            ProductMethod::CloudDisconnect => false,
            ProductMethod::WebhooksList => false,
            ProductMethod::WebhooksCreate => false,
            ProductMethod::WebhooksSetSigningSecret => false,
            ProductMethod::WebhooksRevoke => false,
            ProductMethod::WebhooksListDeadLetters => false,
            ProductMethod::WebhooksRemoveDeadLetter => false,
            ProductMethod::DocsJoin => false,
            ProductMethod::DocsKeep => false,
            ProductMethod::DocsGetPersonKey => false,
            ProductMethod::DocsGetPart => false,
            ProductMethod::DocsChange => false,
            ProductMethod::DocsSetPresence => false,
            ProductMethod::DocsSaveVersion => false,
            ProductMethod::DocsLeave => false,
            ProductMethod::PagesList => false,
            ProductMethod::PagesFindByArtifact => false,
            ProductMethod::PagesGet => false,
            ProductMethod::PagesListReleases => false,
            ProductMethod::PagesListSaves => false,
            ProductMethod::PagesListVisits => false,
            ProductMethod::PagesPublish => false,
            ProductMethod::PagesRestoreRelease => false,
            ProductMethod::PagesRestoreSave => false,
            ProductMethod::PagesSetAccess => false,
            ProductMethod::PagesReplaceLink => false,
            ProductMethod::PagesSetOptions => false,
            ProductMethod::PagesSetLive => false,
            ProductMethod::PagesSetServerUnlock => false,
            ProductMethod::PagesUnpublish => false,
            ProductMethod::PagesDelete => false,
            ProductMethod::PagesInvite => false,
            ProductMethod::PagesSetRole => false,
            ProductMethod::PagesRemovePerson => false,
            ProductMethod::PagesPublishDraft => false,
            ProductMethod::PagesCloseDraft => false,
            ProductMethod::PagesListPeople => false,
            ProductMethod::PagesCopy => false,
            ProductMethod::PagesCreateArtifact => false,
            ProductMethod::PagesGetStanding => false,
            ProductMethod::CopiesGetStatus => false,
            ProductMethod::CopiesSet => false,
            ProductMethod::CopiesSetArtifact => false,
            ProductMethod::CopiesListComputers => false,
            ProductMethod::CopiesList => false,
            ProductMethod::CopiesFind => false,
            ProductMethod::CopiesRead => false,
            ProductMethod::AccountKeyGetStatus => false,
            ProductMethod::AccountKeyCreate => false,
            ProductMethod::AccountKeyRequestApproval => false,
            ProductMethod::AccountKeyConfirmRequest => false,
            ProductMethod::AccountKeyCancelRequest => false,
            ProductMethod::AccountKeyListApprovals => false,
            ProductMethod::AccountKeyApprove => false,
            ProductMethod::AccountKeyDeny => false,
            ProductMethod::AccountKeyRecover => false,
            ProductMethod::AccountKeyRecoverWithNessa => false,
            ProductMethod::AccountKeyListDevices => false,
            ProductMethod::AccountKeyRemoveDevice => false,
            ProductMethod::AccountKeySignOutDevice => false,
            ProductMethod::AccountKeyReplaceCode => false,
            ProductMethod::AccountKeyAcceptReplaced => false,
            ProductMethod::AccountKeyStartOver => false,
            ProductMethod::AccountKeySetServerAccess => false,
            ProductMethod::AccountKeySetNessaHelp => false,
            ProductMethod::AccountKeyListUnlocks => false,
            ProductMethod::CloudGetUsage => false,
            ProductMethod::ConnectionAuthenticate => false,
            ProductMethod::ConnectionGet => true,
            ProductMethod::ConnectionRefresh => false,
            ProductMethod::GatewayGetHealth => false,
            ProductMethod::GatewayGetReach => false,
            ProductMethod::GatewayGetActivity => false,
            ProductMethod::GatewayDrain => false,
            ProductMethod::GatewayReopen => false,
            ProductMethod::WindowOpenTab => false,
            ProductMethod::WindowShow => false,
            ProductMethod::FollowsStop => false,
            ProductMethod::GatewaySetAutoContinue => false,
            ProductMethod::WindowPublish => false,
            ProductMethod::WindowAnswer => false,
            ProductMethod::WindowGet => false,
            ProductMethod::WindowArrange => false,
            ProductMethod::WindowClosePane => false,
            ProductMethod::PreviewsOpen => false,
            ProductMethod::TerminalsOpen => false,
            ProductMethod::TerminalsList => false,
            ProductMethod::TerminalsAttach => false,
            ProductMethod::TerminalsFocus => false,
            ProductMethod::TerminalsFit => false,
            ProductMethod::TerminalsDetach => false,
            ProductMethod::TerminalsWrite => false,
            ProductMethod::TerminalsGetHistory => false,
            ProductMethod::TerminalsGetText => false,
            ProductMethod::TerminalsClose => false,
            ProductMethod::TerminalsRename => false,
            ProductMethod::TerminalsGetResumeSettings => false,
            ProductMethod::TerminalsSetResumeSettings => false,
            ProductMethod::TerminalsDeleteSaved => false,
            ProductMethod::LocalPagesRequest => false,
            ProductMethod::LocalPagesRead => false,
            ProductMethod::WindowPublishBrowserPages => false,
            ProductMethod::BrowserPagesList => false,
            ProductMethod::BookmarksList => false,
            ProductMethod::BookmarksFollow => false,
            ProductMethod::BookmarksChange => false,
        }
    }

    pub const fn guest(self) -> bool {
        match self {
            ProductMethod::CredentialsIssue => false,
            ProductMethod::CredentialsIssueForWindow => false,
            ProductMethod::CredentialsList => false,
            ProductMethod::CredentialsRevoke => false,
            ProductMethod::GroupsList => false,
            ProductMethod::GroupsListMembers => false,
            ProductMethod::GroupsCreate => false,
            ProductMethod::PeopleRename => false,
            ProductMethod::OrganizationGetMembershipSource => false,
            ProductMethod::InvitesCreate => false,
            ProductMethod::InvitesList => false,
            ProductMethod::InvitesRevoke => false,
            ProductMethod::PeopleRemove => false,
            ProductMethod::PeopleRestore => false,
            ProductMethod::PeopleSetRole => false,
            ProductMethod::GroupsRename => false,
            ProductMethod::GroupsMove => false,
            ProductMethod::GroupsDelete => false,
            ProductMethod::GroupsAddMember => false,
            ProductMethod::GroupsRemoveMember => false,
            ProductMethod::CredentialsCreateLoginCode => false,
            ProductMethod::GrantsFollow => false,
            ProductMethod::GrantsSet => false,
            ProductMethod::GrantsRevoke => false,
            ProductMethod::GrantsList => false,
            ProductMethod::LinkedFoldersAdd => false,
            ProductMethod::LinkedFoldersRemove => false,
            ProductMethod::LinkedFoldersList => false,
            ProductMethod::FolderAsksAnswer => false,
            ProductMethod::FolderGrantsSet => false,
            ProductMethod::FolderGrantsRevoke => false,
            ProductMethod::FolderGrantsList => false,
            ProductMethod::OwnersSet => false,
            ProductMethod::OwnersList => false,
            ProductMethod::OwnersListPeople => false,
            ProductMethod::SharesSet => false,
            ProductMethod::SharesRevoke => false,
            ProductMethod::SharesList => false,
            ProductMethod::SharesListReceived => true,
            ProductMethod::SharesListSessions => true,
            ProductMethod::SharesGetCandidates => false,
            ProductMethod::OrganizationListKeys => false,
            ProductMethod::OrganizationAttestGateway => false,
            ProductMethod::OrganizationAttestGuest => false,
            ProductMethod::ShareOffersCreate => false,
            ProductMethod::ShareOffersRevoke => false,
            ProductMethod::ShareOffersList => false,
            ProductMethod::OrganizationLink => false,
            ProductMethod::OrganizationProveGateway => false,
            ProductMethod::OrganizationUnlink => false,
            ProductMethod::EnterpriseGet => false,
            ProductMethod::EnterpriseLeave => false,
            ProductMethod::EnterpriseGetInvite => false,
            ProductMethod::EnterpriseGetWaitingInvite => false,
            ProductMethod::EnterpriseJoin => false,
            ProductMethod::EnterpriseRenewLink => false,
            ProductMethod::EnterpriseListInvites => false,
            ProductMethod::EnterpriseListAdmins => false,
            ProductMethod::EnterprisePrepareChange => false,
            ProductMethod::EnterpriseCreateInvite => false,
            ProductMethod::EnterpriseRevokeInvite => false,
            ProductMethod::EnterpriseRemoveOrganization => false,
            ProductMethod::EnterpriseSetPolicy => false,
            ProductMethod::EnterpriseSetIdentity => false,
            ProductMethod::EnterpriseSetAdmins => false,
            ProductMethod::EnterpriseRenamePerson => false,
            ProductMethod::EnterpriseSuspendPerson => false,
            ProductMethod::EnterpriseRemovePerson => false,
            ProductMethod::EnterpriseRestorePerson => false,
            ProductMethod::EnterpriseListPeople => false,
            ProductMethod::OrganizationGetPolicy => false,
            ProductMethod::OrganizationSetPolicy => false,
            ProductMethod::EnterpriseSearchPeople => false,
            ProductMethod::EnterpriseListTeams => false,
            ProductMethod::OrganizationGetLink => false,
            ProductMethod::GuestsRefresh => true,
            ProductMethod::GuestsGetKey => false,
            ProductMethod::GuestsDial => false,
            ProductMethod::GuestsHangUp => false,
            ProductMethod::VisitorsAttest => false,
            ProductMethod::VisitorsListOffers => false,
            ProductMethod::AgentProfilesList => false,
            ProductMethod::AgentProfilesSave => false,
            ProductMethod::AgentProfilesDelete => false,
            ProductMethod::AgentProfilesAddConnector => false,
            ProductMethod::AgentProfilesRemoveConnector => false,
            ProductMethod::ConnectorsList => false,
            ProductMethod::ConnectorsCreate => false,
            ProductMethod::ConnectorsDelete => false,
            ProductMethod::ConnectorsAuthorize => false,
            ProductMethod::ConnectorsRevoke => false,
            ProductMethod::GithubAppGet => false,
            ProductMethod::GithubAppRegister => false,
            ProductMethod::AgentAccountsList => false,
            ProductMethod::AgentAccountsAdd => false,
            ProductMethod::AgentAccountsRename => false,
            ProductMethod::AgentAccountsSetDefault => false,
            ProductMethod::AgentAccountsSetKey => false,
            ProductMethod::AgentAccountsDelete => false,
            ProductMethod::AgentAccountsGetSignInCommand => false,
            ProductMethod::AwayKeysList => false,
            ProductMethod::AwayKeysSet => false,
            ProductMethod::AwayKeysDelete => false,
            ProductMethod::AwayKeysLend => false,
            ProductMethod::SessionCopiesGet => false,
            ProductMethod::SessionCopiesAdd => false,
            ProductMethod::SessionCopiesOpen => false,
            ProductMethod::SessionCopiesClose => false,
            ProductMethod::SessionCopiesPack => false,
            ProductMethod::SessionCopiesDelete => false,
            ProductMethod::FolderCallsTake => false,
            ProductMethod::FolderCallsAnswer => false,
            ProductMethod::SessionPlacesList => false,
            ProductMethod::SessionPlacesMove => false,
            ProductMethod::HandoversList => false,
            ProductMethod::HandoversListAsks => false,
            ProductMethod::HandoversStart => false,
            ProductMethod::HandoversAccept => false,
            ProductMethod::HandoversDecline => false,
            ProductMethod::HandoversEnd => false,
            ProductMethod::AgentsList => false,
            ProductMethod::AgentsListDetails => false,
            ProductMethod::AgentsApplyLaunchSources => false,
            ProductMethod::AgentsSetLaunchSource => false,
            ProductMethod::AgentsSetNativeHooks => false,
            ProductMethod::AgentsFollow => false,
            ProductMethod::AgentsListRuntimes => false,
            ProductMethod::AgentsCheckRuntimes => false,
            ProductMethod::AgentsUpdateRuntimes => false,
            ProductMethod::AgentsSetExecutablePath => false,
            ProductMethod::AgentsSetEnabled => false,
            ProductMethod::PhonesGetEndpoint => false,
            ProductMethod::PhonesAuthorize => false,
            ProductMethod::PhonesGetAuthorization => false,
            ProductMethod::PhoneAlertsSet => false,
            ProductMethod::PhoneAlertsRemove => false,
            ProductMethod::PairingsCreate => false,
            ProductMethod::PairingsList => false,
            ProductMethod::PairingsGet => false,
            ProductMethod::PairingsApprove => false,
            ProductMethod::PairingsDeny => false,
            ProductMethod::PairingsCancel => false,
            ProductMethod::PairingsSetLinking => false,
            ProductMethod::PairingsSetTunnel => false,
            ProductMethod::PairingsGetTunnel => false,
            ProductMethod::PairingsGetAccountDevices => false,
            ProductMethod::PairingsSetAccountDevices => false,
            ProductMethod::MachinesGetOverview => false,
            ProductMethod::PeerGatewaysAdd => false,
            ProductMethod::PeerGatewaysList => false,
            ProductMethod::PeerGatewaysRemove => false,
            ProductMethod::PeerGatewaysSetRelay => false,
            ProductMethod::PeerGatewaysSetCopied => false,
            ProductMethod::RemoteGatewaysList => false,
            ProductMethod::RemoteGatewaysAdd => false,
            ProductMethod::RemoteGatewaysRemove => false,
            ProductMethod::RemoteGatewaysGetCredential => false,
            ProductMethod::SecretsList => false,
            ProductMethod::SecretsSet => false,
            ProductMethod::SecretsLend => false,
            ProductMethod::SecretsDelete => false,
            ProductMethod::VaultGetStatus => false,
            ProductMethod::VaultCreate => false,
            ProductMethod::VaultUnlock => false,
            ProductMethod::VaultSetPassphrase => false,
            ProductMethod::VaultCreateRecoveryCode => false,
            ProductMethod::VaultConfirmRecoveryCode => false,
            ProductMethod::VaultUnlockWithRecoveryCode => false,
            ProductMethod::VaultLock => false,
            ProductMethod::BoatGetStatus => false,
            ProductMethod::BoatConnect => false,
            ProductMethod::BoatSignIn => false,
            ProductMethod::BoatCancelSignIn => false,
            ProductMethod::BoatDisconnect => false,
            ProductMethod::Agent37GetStatus => false,
            ProductMethod::Agent37Connect => false,
            ProductMethod::Agent37Disconnect => false,
            ProductMethod::BoxesGetProvider => false,
            ProductMethod::BoxesSetProvider => false,
            ProductMethod::MachineFoldersListPlaces => false,
            ProductMethod::MachineFoldersList => false,
            ProductMethod::MachineFoldersSearch => false,
            ProductMethod::MachineFoldersCreate => false,
            ProductMethod::AwsSetupListProfiles => false,
            ProductMethod::AwsSetupBegin => false,
            ProductMethod::AwsSetupGet => false,
            ProductMethod::AwsSetupPlan => false,
            ProductMethod::AwsSetupGoBack => false,
            ProductMethod::AwsSetupApprove => false,
            ProductMethod::AwsSetupDelete => false,
            ProductMethod::AwsSetupRetry => false,
            ProductMethod::AwsSetupClose => false,
            ProductMethod::AwsSetupGetGateway => false,
            ProductMethod::AwsSetupGetTemplate => false,
            ProductMethod::AwsSignInBegin => false,
            ProductMethod::AwsSignInRenew => false,
            ProductMethod::AwsSignInGet => false,
            ProductMethod::AwsSignInAnswer => false,
            ProductMethod::AwsSignInCancel => false,
            ProductMethod::BoxesList => false,
            ProductMethod::BoxesCreate => false,
            ProductMethod::BoxesEnsure => false,
            ProductMethod::BoxesWake => false,
            ProductMethod::BoxesSleep => false,
            ProductMethod::BoxesRename => false,
            ProductMethod::BoxesDelete => false,
            ProductMethod::BoxesRemove => false,
            ProductMethod::BudgetsList => false,
            ProductMethod::BudgetsSet => false,
            ProductMethod::BudgetsDelete => false,
            ProductMethod::UsageListModelRequests => false,
            ProductMethod::UsageGetSummary => false,
            ProductMethod::ModelKeysList => false,
            ProductMethod::ModelKeysSet => false,
            ProductMethod::ModelKeysDelete => false,
            ProductMethod::ComputeAccountsList => false,
            ProductMethod::ComputeAccountsConnect => false,
            ProductMethod::ComputeAccountsDisconnect => false,
            ProductMethod::ComputePricesList => false,
            ProductMethod::ComputeOffersList => false,
            ProductMethod::ComputeGroupsList => false,
            ProductMethod::ComputeGroupsGet => false,
            ProductMethod::ComputeGroupsStart => false,
            ProductMethod::ComputeGroupsStop => false,
            ProductMethod::ComputeGroupsListAddresses => false,
            ProductMethod::ComputeGroupsRunScript => false,
            ProductMethod::ComputeJobsStart => false,
            ProductMethod::ComputeJobsGet => false,
            ProductMethod::ComputeJobsStop => false,
            ProductMethod::SimulatorsList => false,
            ProductMethod::SimulatorsGetScreen => false,
            ProductMethod::SimulatorsGetPicture => false,
            ProductMethod::SimulatorsWatch => false,
            ProductMethod::SimulatorsStart => false,
            ProductMethod::SimulatorsStop => false,
            ProductMethod::SimulatorsTap => false,
            ProductMethod::SimulatorsDrag => false,
            ProductMethod::SimulatorsType => false,
            ProductMethod::SimulatorsPress => false,
            ProductMethod::SimulatorsInstall => false,
            ProductMethod::SimulatorsCancelInstall => false,
            ProductMethod::SessionsCreate => false,
            ProductMethod::SessionsGet => true,
            ProductMethod::SessionsGetRecordsHead => false,
            ProductMethod::SessionsListRecords => false,
            ProductMethod::SessionsList => false,
            ProductMethod::SessionsListAll => true,
            ProductMethod::SessionsSend => true,
            ProductMethod::SessionsSteer => true,
            ProductMethod::TurnsRemove => false,
            ProductMethod::TurnsStop => true,
            ProductMethod::SessionsGetReceipt => true,
            ProductMethod::SessionsAddNote => true,
            ProductMethod::SessionsGetNote => true,
            ProductMethod::ReviewsAnswer => true,
            ProductMethod::ReviewsRead => true,
            ProductMethod::QuestionsRead => true,
            ProductMethod::QuestionsAnswer => true,
            ProductMethod::ReviewsCancel => false,
            ProductMethod::SessionsClose => false,
            ProductMethod::SessionsArchive => false,
            ProductMethod::SessionsUnarchive => false,
            ProductMethod::SessionsSetCompanion => false,
            ProductMethod::SessionsRemoveCompanion => false,
            ProductMethod::SessionsRename => false,
            ProductMethod::SessionsListDecisions => true,
            ProductMethod::DecisionsSetAutoPick => false,
            ProductMethod::DecisionsExplain => false,
            ProductMethod::DecisionsListSettled => false,
            ProductMethod::DecisionsGetOverview => false,
            ProductMethod::DecisionsGetHelper => false,
            ProductMethod::DecisionsSetHelper => false,
            ProductMethod::DecisionsGetHelperQueue => false,
            ProductMethod::DecisionsShowAnyway => false,
            ProductMethod::DecisionsDeleteHelperNote => false,
            ProductMethod::ProjectsListRules => false,
            ProductMethod::ProjectsChangeRule => false,
            ProductMethod::SessionsDelete => false,
            ProductMethod::SessionsReorderTurns => false,
            ProductMethod::AttachmentsBeginUpload => false,
            ProductMethod::AttachmentsWriteUpload => false,
            ProductMethod::SessionsSetApprovalMode => false,
            ProductMethod::SessionsGetCatalogHead => false,
            ProductMethod::SessionsListCatalog => false,
            ProductMethod::SessionsGetCatalogEntry => false,
            ProductMethod::SessionsFollowView => true,
            ProductMethod::TurnsFollowView => false,
            ProductMethod::SessionsFollowList => false,
            ProductMethod::PermissionRulesList => false,
            ProductMethod::PermissionRulesRevoke => false,
            ProductMethod::ProjectsCreate => false,
            ProductMethod::ProjectsList => false,
            ProductMethod::ProjectsSetCoordinator => false,
            ProductMethod::ProjectsSetDefaults => false,
            ProductMethod::ProjectsSetHome => false,
            ProductMethod::ProjectsPackFolder => false,
            ProductMethod::ProjectsReadFolderPack => false,
            ProductMethod::ProjectsGetIcon => false,
            ProductMethod::ProjectsWriteFolderPack => false,
            ProductMethod::ReplyStylesGet => false,
            ProductMethod::ReplyStylesSet => false,
            ProductMethod::StepAgentsGet => false,
            ProductMethod::StepAgentsSet => false,
            ProductMethod::SessionsFollow => true,
            ProductMethod::SessionsGetEarlier => true,
            ProductMethod::SessionsGetIdentity => false,
            ProductMethod::SessionsGetTranscript => false,
            ProductMethod::SessionsSearchTranscript => false,
            ProductMethod::AttachmentsRead => false,
            ProductMethod::SessionsGetActiveTurn => true,
            ProductMethod::SessionsSetModel => false,
            ProductMethod::SessionsSetAgent => false,
            ProductMethod::SessionsStartFresh => false,
            ProductMethod::SessionsFork => false,
            ProductMethod::SessionsGetWebhookCursor => false,
            ProductMethod::SessionsResetWebhookCursor => false,
            ProductMethod::SessionsResetSandbox => false,
            ProductMethod::VoiceGetStatus => false,
            ProductMethod::VoiceSetKey => false,
            ProductMethod::VoiceDeleteKey => false,
            ProductMethod::VoiceStartCall => false,
            ProductMethod::VoiceCallTool => false,
            ProductMethod::VoiceRenewCall => false,
            ProductMethod::VoiceEndCall => false,
            ProductMethod::ChangesList => false,
            ProductMethod::ChangesReadFile => false,
            ProductMethod::ChangesGetGuide => false,
            ProductMethod::PullGuidesGet => false,
            ProductMethod::ChangesSetGuide => false,
            ProductMethod::ProjectFilesList => false,
            ProductMethod::ProjectFilesSearch => false,
            ProductMethod::ProjectFilesRead => false,
            ProductMethod::ProjectFilesGetBranch => false,
            ProductMethod::ProjectsListBranches => false,
            ProductMethod::SessionsSetProfile => false,
            ProductMethod::IssueProvidersCloseIssue => false,
            ProductMethod::IssueProvidersCheck => false,
            ProductMethod::ArtifactsRead => true,
            ProductMethod::ArtifactsGet => true,
            ProductMethod::ArtifactsListVersions => true,
            ProductMethod::ArtifactsList => false,
            ProductMethod::ArtifactsMarkOpened => false,
            ProductMethod::ArtifactsAddVersion => false,
            ProductMethod::ArtifactsCreate => false,
            ProductMethod::RecordsList => false,
            ProductMethod::RecordsFollow => false,
            ProductMethod::RecordsGet => false,
            ProductMethod::RecordsSet => false,
            ProductMethod::RecordsDelete => false,
            ProductMethod::ArtifactsListComments => true,
            ProductMethod::ArtifactsListReplies => true,
            ProductMethod::ArtifactsAddComment => true,
            ProductMethod::ArtifactsAddReply => true,
            ProductMethod::ArtifactsResolveComment => true,
            ProductMethod::McpAppsCallTool => false,
            ProductMethod::McpAppsGetResource => false,
            ProductMethod::McpAppsRelease => false,
            ProductMethod::McpAppsSendMessage => false,
            ProductMethod::McpAppsSetModelContext => false,
            ProductMethod::McpServersList => false,
            ProductMethod::McpServersSave => false,
            ProductMethod::McpServersDelete => false,
            ProductMethod::McpServersCheck => false,
            ProductMethod::McpServersAuthorize => false,
            ProductMethod::McpServersRevoke => false,
            ProductMethod::PluginsListTrusted => false,
            ProductMethod::PluginsRevokeTrust => false,
            ProductMethod::PluginsCreateStarter => false,
            ProductMethod::PluginsReview => false,
            ProductMethod::PluginsInstall => false,
            ProductMethod::PluginsUpdate => false,
            ProductMethod::PluginsList => false,
            ProductMethod::PluginsGetPackage => false,
            ProductMethod::PluginsListCatalog => false,
            ProductMethod::PluginsGetCatalogPackage => false,
            ProductMethod::PluginsUninstall => false,
            ProductMethod::PluginsSetVersionApproved => false,
            ProductMethod::PluginsSetSourceBlocked => false,
            ProductMethod::PluginsSetPinned => false,
            ProductMethod::PluginsGetPermissions => false,
            ProductMethod::PluginsSetPermission => false,
            ProductMethod::PluginsIssueCredential => false,
            ProductMethod::PluginsRevokeCredentials => false,
            ProductMethod::PluginsStopSessions => false,
            ProductMethod::PluginsBeginTransfer => false,
            ProductMethod::PluginsWriteTransfer => false,
            ProductMethod::PluginsReadTransfer => false,
            ProductMethod::GithubSetLiveEvents => false,
            ProductMethod::GithubGetStatus => false,
            ProductMethod::GithubConnect => false,
            ProductMethod::GithubCancelConnect => false,
            ProductMethod::GithubDisconnect => false,
            ProductMethod::GithubListRepositories => false,
            ProductMethod::GithubGetFeed => false,
            ProductMethod::GithubListIssues => false,
            ProductMethod::GithubGetDescription => false,
            ProductMethod::GithubGetPull => false,
            ProductMethod::GithubListPullFiles => false,
            ProductMethod::GithubMergePull => false,
            ProductMethod::GithubCreateIssue => false,
            ProductMethod::GithubListComments => false,
            ProductMethod::GithubAddComment => false,
            ProductMethod::GithubAddReaction => false,
            ProductMethod::GithubRemoveReaction => false,
            ProductMethod::IssuesCreate => false,
            ProductMethod::IssuesList => true,
            ProductMethod::IssuesGet => true,
            ProductMethod::IssuesOpenSlot => false,
            ProductMethod::IssuesCallSlot => false,
            ProductMethod::IssuesCloseSlot => false,
            ProductMethod::IssuesGetText => true,
            ProductMethod::IssuesUpdate => false,
            ProductMethod::IssuesSetStatus => false,
            ProductMethod::IssuesSetLead => false,
            ProductMethod::IssuesSetHelper => false,
            ProductMethod::IssuesAddComment => true,
            ProductMethod::IssuesSetExternalLink => false,
            ProductMethod::IssuesGetSource => false,
            ProductMethod::IssuesSetSource => false,
            ProductMethod::IssuesSyncSource => false,
            ProductMethod::IssuesGetGithub => false,
            ProductMethod::IssuesFollow => true,
            ProductMethod::IssuesListChildren => true,
            ProductMethod::ArtifactsCreateBlank => false,
            ProductMethod::ArtifactsRename => false,
            ProductMethod::ArtifactsMove => false,
            ProductMethod::ArtifactsDelete => false,
            ProductMethod::ArtifactsListSessions => false,
            ProductMethod::ArtifactsLinkSession => false,
            ProductMethod::ArtifactsUnlinkSession => false,
            ProductMethod::ArtifactsFollow => true,
            ProductMethod::FoldersList => false,
            ProductMethod::FoldersCreate => false,
            ProductMethod::FoldersRename => false,
            ProductMethod::FoldersMove => false,
            ProductMethod::FoldersDelete => false,
            ProductMethod::WorkflowsList => false,
            ProductMethod::WorkflowsFollowList => false,
            ProductMethod::WorkflowsGet => false,
            ProductMethod::WorkflowsSave => false,
            ProductMethod::WorkflowsDelete => false,
            ProductMethod::WorkflowsRunScript => false,
            ProductMethod::WorkflowRunsList => false,
            ProductMethod::WorkflowRunsFollowList => false,
            ProductMethod::WorkflowRunsGet => false,
            ProductMethod::WorkflowRunsFollowView => false,
            ProductMethod::WorkflowRunsGetStep => false,
            ProductMethod::WorkflowRunsStart => false,
            ProductMethod::WorkflowRunsAnswer => false,
            ProductMethod::WorkflowRunsStop => false,
            ProductMethod::WorkflowRunsRetry => false,
            ProductMethod::CloudGetStatus => false,
            ProductMethod::CloudSignIn => false,
            ProductMethod::CloudCancelSignIn => false,
            ProductMethod::CloudDisconnect => false,
            ProductMethod::WebhooksList => false,
            ProductMethod::WebhooksCreate => false,
            ProductMethod::WebhooksSetSigningSecret => false,
            ProductMethod::WebhooksRevoke => false,
            ProductMethod::WebhooksListDeadLetters => false,
            ProductMethod::WebhooksRemoveDeadLetter => false,
            ProductMethod::DocsJoin => false,
            ProductMethod::DocsKeep => false,
            ProductMethod::DocsGetPersonKey => false,
            ProductMethod::DocsGetPart => false,
            ProductMethod::DocsChange => false,
            ProductMethod::DocsSetPresence => false,
            ProductMethod::DocsSaveVersion => false,
            ProductMethod::DocsLeave => false,
            ProductMethod::PagesList => false,
            ProductMethod::PagesFindByArtifact => false,
            ProductMethod::PagesGet => false,
            ProductMethod::PagesListReleases => false,
            ProductMethod::PagesListSaves => false,
            ProductMethod::PagesListVisits => false,
            ProductMethod::PagesPublish => false,
            ProductMethod::PagesRestoreRelease => false,
            ProductMethod::PagesRestoreSave => false,
            ProductMethod::PagesSetAccess => false,
            ProductMethod::PagesReplaceLink => false,
            ProductMethod::PagesSetOptions => false,
            ProductMethod::PagesSetLive => false,
            ProductMethod::PagesSetServerUnlock => false,
            ProductMethod::PagesUnpublish => false,
            ProductMethod::PagesDelete => false,
            ProductMethod::PagesInvite => false,
            ProductMethod::PagesSetRole => false,
            ProductMethod::PagesRemovePerson => false,
            ProductMethod::PagesPublishDraft => false,
            ProductMethod::PagesCloseDraft => false,
            ProductMethod::PagesListPeople => false,
            ProductMethod::PagesCopy => false,
            ProductMethod::PagesCreateArtifact => false,
            ProductMethod::PagesGetStanding => false,
            ProductMethod::CopiesGetStatus => false,
            ProductMethod::CopiesSet => false,
            ProductMethod::CopiesSetArtifact => false,
            ProductMethod::CopiesListComputers => false,
            ProductMethod::CopiesList => false,
            ProductMethod::CopiesFind => false,
            ProductMethod::CopiesRead => false,
            ProductMethod::AccountKeyGetStatus => false,
            ProductMethod::AccountKeyCreate => false,
            ProductMethod::AccountKeyRequestApproval => false,
            ProductMethod::AccountKeyConfirmRequest => false,
            ProductMethod::AccountKeyCancelRequest => false,
            ProductMethod::AccountKeyListApprovals => false,
            ProductMethod::AccountKeyApprove => false,
            ProductMethod::AccountKeyDeny => false,
            ProductMethod::AccountKeyRecover => false,
            ProductMethod::AccountKeyRecoverWithNessa => false,
            ProductMethod::AccountKeyListDevices => false,
            ProductMethod::AccountKeyRemoveDevice => false,
            ProductMethod::AccountKeySignOutDevice => false,
            ProductMethod::AccountKeyReplaceCode => false,
            ProductMethod::AccountKeyAcceptReplaced => false,
            ProductMethod::AccountKeyStartOver => false,
            ProductMethod::AccountKeySetServerAccess => false,
            ProductMethod::AccountKeySetNessaHelp => false,
            ProductMethod::AccountKeyListUnlocks => false,
            ProductMethod::CloudGetUsage => false,
            ProductMethod::ConnectionAuthenticate => false,
            ProductMethod::ConnectionGet => false,
            ProductMethod::ConnectionRefresh => false,
            ProductMethod::GatewayGetHealth => false,
            ProductMethod::GatewayGetReach => false,
            ProductMethod::GatewayGetActivity => false,
            ProductMethod::GatewayDrain => false,
            ProductMethod::GatewayReopen => false,
            ProductMethod::WindowOpenTab => false,
            ProductMethod::WindowShow => false,
            ProductMethod::FollowsStop => true,
            ProductMethod::GatewaySetAutoContinue => false,
            ProductMethod::WindowPublish => false,
            ProductMethod::WindowAnswer => false,
            ProductMethod::WindowGet => false,
            ProductMethod::WindowArrange => false,
            ProductMethod::WindowClosePane => false,
            ProductMethod::PreviewsOpen => false,
            ProductMethod::TerminalsOpen => false,
            ProductMethod::TerminalsList => false,
            ProductMethod::TerminalsAttach => false,
            ProductMethod::TerminalsFocus => false,
            ProductMethod::TerminalsFit => false,
            ProductMethod::TerminalsDetach => false,
            ProductMethod::TerminalsWrite => false,
            ProductMethod::TerminalsGetHistory => false,
            ProductMethod::TerminalsGetText => false,
            ProductMethod::TerminalsClose => false,
            ProductMethod::TerminalsRename => false,
            ProductMethod::TerminalsGetResumeSettings => false,
            ProductMethod::TerminalsSetResumeSettings => false,
            ProductMethod::TerminalsDeleteSaved => false,
            ProductMethod::LocalPagesRequest => false,
            ProductMethod::LocalPagesRead => false,
            ProductMethod::WindowPublishBrowserPages => false,
            ProductMethod::BrowserPagesList => false,
            ProductMethod::BookmarksList => false,
            ProductMethod::BookmarksFollow => false,
            ProductMethod::BookmarksChange => false,
        }
    }

    pub const fn changes(self) -> bool {
        match self {
            ProductMethod::CredentialsIssue => true,
            ProductMethod::CredentialsIssueForWindow => true,
            ProductMethod::CredentialsList => false,
            ProductMethod::CredentialsRevoke => true,
            ProductMethod::GroupsList => false,
            ProductMethod::GroupsListMembers => false,
            ProductMethod::GroupsCreate => true,
            ProductMethod::PeopleRename => true,
            ProductMethod::OrganizationGetMembershipSource => false,
            ProductMethod::InvitesCreate => true,
            ProductMethod::InvitesList => false,
            ProductMethod::InvitesRevoke => true,
            ProductMethod::PeopleRemove => true,
            ProductMethod::PeopleRestore => true,
            ProductMethod::PeopleSetRole => true,
            ProductMethod::GroupsRename => true,
            ProductMethod::GroupsMove => true,
            ProductMethod::GroupsDelete => true,
            ProductMethod::GroupsAddMember => true,
            ProductMethod::GroupsRemoveMember => true,
            ProductMethod::CredentialsCreateLoginCode => true,
            ProductMethod::GrantsFollow => false,
            ProductMethod::GrantsSet => true,
            ProductMethod::GrantsRevoke => true,
            ProductMethod::GrantsList => false,
            ProductMethod::LinkedFoldersAdd => true,
            ProductMethod::LinkedFoldersRemove => true,
            ProductMethod::LinkedFoldersList => false,
            ProductMethod::FolderAsksAnswer => true,
            ProductMethod::FolderGrantsSet => true,
            ProductMethod::FolderGrantsRevoke => true,
            ProductMethod::FolderGrantsList => false,
            ProductMethod::OwnersSet => true,
            ProductMethod::OwnersList => false,
            ProductMethod::OwnersListPeople => false,
            ProductMethod::SharesSet => true,
            ProductMethod::SharesRevoke => true,
            ProductMethod::SharesList => false,
            ProductMethod::SharesListReceived => false,
            ProductMethod::SharesListSessions => false,
            ProductMethod::SharesGetCandidates => false,
            ProductMethod::OrganizationListKeys => false,
            ProductMethod::OrganizationAttestGateway => true,
            ProductMethod::OrganizationAttestGuest => true,
            ProductMethod::ShareOffersCreate => true,
            ProductMethod::ShareOffersRevoke => true,
            ProductMethod::ShareOffersList => false,
            ProductMethod::OrganizationLink => true,
            ProductMethod::OrganizationProveGateway => false,
            ProductMethod::OrganizationUnlink => true,
            ProductMethod::EnterpriseGet => false,
            ProductMethod::EnterpriseLeave => true,
            ProductMethod::EnterpriseGetInvite => false,
            ProductMethod::EnterpriseGetWaitingInvite => false,
            ProductMethod::EnterpriseJoin => true,
            ProductMethod::EnterpriseRenewLink => true,
            ProductMethod::EnterpriseListInvites => false,
            ProductMethod::EnterpriseListAdmins => false,
            ProductMethod::EnterprisePrepareChange => false,
            ProductMethod::EnterpriseCreateInvite => true,
            ProductMethod::EnterpriseRevokeInvite => true,
            ProductMethod::EnterpriseRemoveOrganization => true,
            ProductMethod::EnterpriseSetPolicy => true,
            ProductMethod::EnterpriseSetIdentity => true,
            ProductMethod::EnterpriseSetAdmins => true,
            ProductMethod::EnterpriseRenamePerson => true,
            ProductMethod::EnterpriseSuspendPerson => true,
            ProductMethod::EnterpriseRemovePerson => true,
            ProductMethod::EnterpriseRestorePerson => true,
            ProductMethod::EnterpriseListPeople => false,
            ProductMethod::OrganizationGetPolicy => false,
            ProductMethod::OrganizationSetPolicy => true,
            ProductMethod::EnterpriseSearchPeople => false,
            ProductMethod::EnterpriseListTeams => false,
            ProductMethod::OrganizationGetLink => false,
            ProductMethod::GuestsRefresh => true,
            ProductMethod::GuestsGetKey => false,
            ProductMethod::GuestsDial => true,
            ProductMethod::GuestsHangUp => true,
            ProductMethod::VisitorsAttest => true,
            ProductMethod::VisitorsListOffers => false,
            ProductMethod::AgentProfilesList => false,
            ProductMethod::AgentProfilesSave => true,
            ProductMethod::AgentProfilesDelete => true,
            ProductMethod::AgentProfilesAddConnector => true,
            ProductMethod::AgentProfilesRemoveConnector => true,
            ProductMethod::ConnectorsList => false,
            ProductMethod::ConnectorsCreate => true,
            ProductMethod::ConnectorsDelete => true,
            ProductMethod::ConnectorsAuthorize => true,
            ProductMethod::ConnectorsRevoke => true,
            ProductMethod::GithubAppGet => false,
            ProductMethod::GithubAppRegister => true,
            ProductMethod::AgentAccountsList => false,
            ProductMethod::AgentAccountsAdd => true,
            ProductMethod::AgentAccountsRename => true,
            ProductMethod::AgentAccountsSetDefault => true,
            ProductMethod::AgentAccountsSetKey => true,
            ProductMethod::AgentAccountsDelete => true,
            ProductMethod::AgentAccountsGetSignInCommand => false,
            ProductMethod::AwayKeysList => false,
            ProductMethod::AwayKeysSet => true,
            ProductMethod::AwayKeysDelete => true,
            ProductMethod::AwayKeysLend => true,
            ProductMethod::SessionCopiesGet => false,
            ProductMethod::SessionCopiesAdd => true,
            ProductMethod::SessionCopiesOpen => true,
            ProductMethod::SessionCopiesClose => true,
            ProductMethod::SessionCopiesPack => true,
            ProductMethod::SessionCopiesDelete => true,
            ProductMethod::FolderCallsTake => true,
            ProductMethod::FolderCallsAnswer => true,
            ProductMethod::SessionPlacesList => false,
            ProductMethod::SessionPlacesMove => true,
            ProductMethod::HandoversList => false,
            ProductMethod::HandoversListAsks => false,
            ProductMethod::HandoversStart => true,
            ProductMethod::HandoversAccept => true,
            ProductMethod::HandoversDecline => true,
            ProductMethod::HandoversEnd => true,
            ProductMethod::AgentsList => false,
            ProductMethod::AgentsListDetails => false,
            ProductMethod::AgentsApplyLaunchSources => true,
            ProductMethod::AgentsSetLaunchSource => true,
            ProductMethod::AgentsSetNativeHooks => true,
            ProductMethod::AgentsFollow => false,
            ProductMethod::AgentsListRuntimes => false,
            ProductMethod::AgentsCheckRuntimes => true,
            ProductMethod::AgentsUpdateRuntimes => true,
            ProductMethod::AgentsSetExecutablePath => true,
            ProductMethod::AgentsSetEnabled => true,
            ProductMethod::PhonesGetEndpoint => false,
            ProductMethod::PhonesAuthorize => true,
            ProductMethod::PhonesGetAuthorization => false,
            ProductMethod::PhoneAlertsSet => true,
            ProductMethod::PhoneAlertsRemove => true,
            ProductMethod::PairingsCreate => true,
            ProductMethod::PairingsList => false,
            ProductMethod::PairingsGet => false,
            ProductMethod::PairingsApprove => true,
            ProductMethod::PairingsDeny => true,
            ProductMethod::PairingsCancel => true,
            ProductMethod::PairingsSetLinking => true,
            ProductMethod::PairingsSetTunnel => true,
            ProductMethod::PairingsGetTunnel => false,
            ProductMethod::PairingsGetAccountDevices => false,
            ProductMethod::PairingsSetAccountDevices => true,
            ProductMethod::MachinesGetOverview => false,
            ProductMethod::PeerGatewaysAdd => true,
            ProductMethod::PeerGatewaysList => false,
            ProductMethod::PeerGatewaysRemove => true,
            ProductMethod::PeerGatewaysSetRelay => true,
            ProductMethod::PeerGatewaysSetCopied => true,
            ProductMethod::RemoteGatewaysList => false,
            ProductMethod::RemoteGatewaysAdd => true,
            ProductMethod::RemoteGatewaysRemove => true,
            ProductMethod::RemoteGatewaysGetCredential => true,
            ProductMethod::SecretsList => false,
            ProductMethod::SecretsSet => true,
            ProductMethod::SecretsLend => true,
            ProductMethod::SecretsDelete => true,
            ProductMethod::VaultGetStatus => false,
            ProductMethod::VaultCreate => true,
            ProductMethod::VaultUnlock => true,
            ProductMethod::VaultSetPassphrase => true,
            ProductMethod::VaultCreateRecoveryCode => true,
            ProductMethod::VaultConfirmRecoveryCode => true,
            ProductMethod::VaultUnlockWithRecoveryCode => true,
            ProductMethod::VaultLock => true,
            ProductMethod::BoatGetStatus => false,
            ProductMethod::BoatConnect => true,
            ProductMethod::BoatSignIn => true,
            ProductMethod::BoatCancelSignIn => true,
            ProductMethod::BoatDisconnect => true,
            ProductMethod::Agent37GetStatus => false,
            ProductMethod::Agent37Connect => true,
            ProductMethod::Agent37Disconnect => true,
            ProductMethod::BoxesGetProvider => false,
            ProductMethod::BoxesSetProvider => true,
            ProductMethod::MachineFoldersListPlaces => false,
            ProductMethod::MachineFoldersList => false,
            ProductMethod::MachineFoldersSearch => false,
            ProductMethod::MachineFoldersCreate => true,
            ProductMethod::AwsSetupListProfiles => false,
            ProductMethod::AwsSetupBegin => true,
            ProductMethod::AwsSetupGet => false,
            ProductMethod::AwsSetupPlan => true,
            ProductMethod::AwsSetupGoBack => true,
            ProductMethod::AwsSetupApprove => true,
            ProductMethod::AwsSetupDelete => true,
            ProductMethod::AwsSetupRetry => true,
            ProductMethod::AwsSetupClose => true,
            ProductMethod::AwsSetupGetGateway => false,
            ProductMethod::AwsSetupGetTemplate => false,
            ProductMethod::AwsSignInBegin => true,
            ProductMethod::AwsSignInRenew => true,
            ProductMethod::AwsSignInGet => false,
            ProductMethod::AwsSignInAnswer => true,
            ProductMethod::AwsSignInCancel => true,
            ProductMethod::BoxesList => false,
            ProductMethod::BoxesCreate => true,
            ProductMethod::BoxesEnsure => true,
            ProductMethod::BoxesWake => true,
            ProductMethod::BoxesSleep => true,
            ProductMethod::BoxesRename => true,
            ProductMethod::BoxesDelete => true,
            ProductMethod::BoxesRemove => true,
            ProductMethod::BudgetsList => false,
            ProductMethod::BudgetsSet => true,
            ProductMethod::BudgetsDelete => true,
            ProductMethod::UsageListModelRequests => false,
            ProductMethod::UsageGetSummary => false,
            ProductMethod::ModelKeysList => false,
            ProductMethod::ModelKeysSet => true,
            ProductMethod::ModelKeysDelete => true,
            ProductMethod::ComputeAccountsList => false,
            ProductMethod::ComputeAccountsConnect => true,
            ProductMethod::ComputeAccountsDisconnect => true,
            ProductMethod::ComputePricesList => false,
            ProductMethod::ComputeOffersList => false,
            ProductMethod::ComputeGroupsList => false,
            ProductMethod::ComputeGroupsGet => false,
            ProductMethod::ComputeGroupsStart => true,
            ProductMethod::ComputeGroupsStop => true,
            ProductMethod::ComputeGroupsListAddresses => false,
            ProductMethod::ComputeGroupsRunScript => true,
            ProductMethod::ComputeJobsStart => true,
            ProductMethod::ComputeJobsGet => false,
            ProductMethod::ComputeJobsStop => true,
            ProductMethod::SimulatorsList => false,
            ProductMethod::SimulatorsGetScreen => false,
            ProductMethod::SimulatorsGetPicture => false,
            ProductMethod::SimulatorsWatch => false,
            ProductMethod::SimulatorsStart => true,
            ProductMethod::SimulatorsStop => true,
            ProductMethod::SimulatorsTap => true,
            ProductMethod::SimulatorsDrag => true,
            ProductMethod::SimulatorsType => true,
            ProductMethod::SimulatorsPress => true,
            ProductMethod::SimulatorsInstall => true,
            ProductMethod::SimulatorsCancelInstall => true,
            ProductMethod::SessionsCreate => true,
            ProductMethod::SessionsGet => false,
            ProductMethod::SessionsGetRecordsHead => false,
            ProductMethod::SessionsListRecords => false,
            ProductMethod::SessionsList => false,
            ProductMethod::SessionsListAll => false,
            ProductMethod::SessionsSend => true,
            ProductMethod::SessionsSteer => true,
            ProductMethod::TurnsRemove => true,
            ProductMethod::TurnsStop => true,
            ProductMethod::SessionsGetReceipt => false,
            ProductMethod::SessionsAddNote => true,
            ProductMethod::SessionsGetNote => false,
            ProductMethod::ReviewsAnswer => true,
            ProductMethod::ReviewsRead => false,
            ProductMethod::QuestionsRead => false,
            ProductMethod::QuestionsAnswer => true,
            ProductMethod::ReviewsCancel => true,
            ProductMethod::SessionsClose => true,
            ProductMethod::SessionsArchive => true,
            ProductMethod::SessionsUnarchive => true,
            ProductMethod::SessionsSetCompanion => true,
            ProductMethod::SessionsRemoveCompanion => true,
            ProductMethod::SessionsRename => true,
            ProductMethod::SessionsListDecisions => false,
            ProductMethod::DecisionsSetAutoPick => true,
            ProductMethod::DecisionsExplain => true,
            ProductMethod::DecisionsListSettled => false,
            ProductMethod::DecisionsGetOverview => false,
            ProductMethod::DecisionsGetHelper => false,
            ProductMethod::DecisionsSetHelper => true,
            ProductMethod::DecisionsGetHelperQueue => false,
            ProductMethod::DecisionsShowAnyway => true,
            ProductMethod::DecisionsDeleteHelperNote => true,
            ProductMethod::ProjectsListRules => false,
            ProductMethod::ProjectsChangeRule => true,
            ProductMethod::SessionsDelete => true,
            ProductMethod::SessionsReorderTurns => true,
            ProductMethod::AttachmentsBeginUpload => true,
            ProductMethod::AttachmentsWriteUpload => true,
            ProductMethod::SessionsSetApprovalMode => true,
            ProductMethod::SessionsGetCatalogHead => false,
            ProductMethod::SessionsListCatalog => false,
            ProductMethod::SessionsGetCatalogEntry => false,
            ProductMethod::SessionsFollowView => false,
            ProductMethod::TurnsFollowView => false,
            ProductMethod::SessionsFollowList => false,
            ProductMethod::PermissionRulesList => false,
            ProductMethod::PermissionRulesRevoke => true,
            ProductMethod::ProjectsCreate => true,
            ProductMethod::ProjectsList => false,
            ProductMethod::ProjectsSetCoordinator => true,
            ProductMethod::ProjectsSetDefaults => true,
            ProductMethod::ProjectsSetHome => true,
            ProductMethod::ProjectsPackFolder => true,
            ProductMethod::ProjectsReadFolderPack => false,
            ProductMethod::ProjectsGetIcon => false,
            ProductMethod::ProjectsWriteFolderPack => true,
            ProductMethod::ReplyStylesGet => false,
            ProductMethod::ReplyStylesSet => true,
            ProductMethod::StepAgentsGet => false,
            ProductMethod::StepAgentsSet => true,
            ProductMethod::SessionsFollow => false,
            ProductMethod::SessionsGetEarlier => false,
            ProductMethod::SessionsGetIdentity => false,
            ProductMethod::SessionsGetTranscript => false,
            ProductMethod::SessionsSearchTranscript => false,
            ProductMethod::AttachmentsRead => false,
            ProductMethod::SessionsGetActiveTurn => false,
            ProductMethod::SessionsSetModel => true,
            ProductMethod::SessionsSetAgent => true,
            ProductMethod::SessionsStartFresh => true,
            ProductMethod::SessionsFork => true,
            ProductMethod::SessionsGetWebhookCursor => true,
            ProductMethod::SessionsResetWebhookCursor => true,
            ProductMethod::SessionsResetSandbox => true,
            ProductMethod::VoiceGetStatus => false,
            ProductMethod::VoiceSetKey => true,
            ProductMethod::VoiceDeleteKey => true,
            ProductMethod::VoiceStartCall => true,
            ProductMethod::VoiceCallTool => false,
            ProductMethod::VoiceRenewCall => true,
            ProductMethod::VoiceEndCall => true,
            ProductMethod::ChangesList => false,
            ProductMethod::ChangesReadFile => false,
            ProductMethod::ChangesGetGuide => false,
            ProductMethod::PullGuidesGet => false,
            ProductMethod::ChangesSetGuide => true,
            ProductMethod::ProjectFilesList => false,
            ProductMethod::ProjectFilesSearch => false,
            ProductMethod::ProjectFilesRead => false,
            ProductMethod::ProjectFilesGetBranch => false,
            ProductMethod::ProjectsListBranches => false,
            ProductMethod::SessionsSetProfile => true,
            ProductMethod::IssueProvidersCloseIssue => true,
            ProductMethod::IssueProvidersCheck => true,
            ProductMethod::ArtifactsRead => false,
            ProductMethod::ArtifactsGet => false,
            ProductMethod::ArtifactsListVersions => false,
            ProductMethod::ArtifactsList => false,
            ProductMethod::ArtifactsMarkOpened => true,
            ProductMethod::ArtifactsAddVersion => true,
            ProductMethod::ArtifactsCreate => true,
            ProductMethod::RecordsList => false,
            ProductMethod::RecordsFollow => false,
            ProductMethod::RecordsGet => false,
            ProductMethod::RecordsSet => true,
            ProductMethod::RecordsDelete => true,
            ProductMethod::ArtifactsListComments => false,
            ProductMethod::ArtifactsListReplies => false,
            ProductMethod::ArtifactsAddComment => true,
            ProductMethod::ArtifactsAddReply => true,
            ProductMethod::ArtifactsResolveComment => true,
            ProductMethod::McpAppsCallTool => true,
            ProductMethod::McpAppsGetResource => true,
            ProductMethod::McpAppsRelease => true,
            ProductMethod::McpAppsSendMessage => true,
            ProductMethod::McpAppsSetModelContext => true,
            ProductMethod::McpServersList => false,
            ProductMethod::McpServersSave => true,
            ProductMethod::McpServersDelete => true,
            ProductMethod::McpServersCheck => true,
            ProductMethod::McpServersAuthorize => true,
            ProductMethod::McpServersRevoke => true,
            ProductMethod::PluginsListTrusted => false,
            ProductMethod::PluginsRevokeTrust => true,
            ProductMethod::PluginsCreateStarter => false,
            ProductMethod::PluginsReview => false,
            ProductMethod::PluginsInstall => true,
            ProductMethod::PluginsUpdate => true,
            ProductMethod::PluginsList => false,
            ProductMethod::PluginsGetPackage => false,
            ProductMethod::PluginsListCatalog => false,
            ProductMethod::PluginsGetCatalogPackage => false,
            ProductMethod::PluginsUninstall => true,
            ProductMethod::PluginsSetVersionApproved => true,
            ProductMethod::PluginsSetSourceBlocked => true,
            ProductMethod::PluginsSetPinned => true,
            ProductMethod::PluginsGetPermissions => false,
            ProductMethod::PluginsSetPermission => true,
            ProductMethod::PluginsIssueCredential => true,
            ProductMethod::PluginsRevokeCredentials => true,
            ProductMethod::PluginsStopSessions => true,
            ProductMethod::PluginsBeginTransfer => true,
            ProductMethod::PluginsWriteTransfer => true,
            ProductMethod::PluginsReadTransfer => true,
            ProductMethod::GithubSetLiveEvents => true,
            ProductMethod::GithubGetStatus => false,
            ProductMethod::GithubConnect => true,
            ProductMethod::GithubCancelConnect => true,
            ProductMethod::GithubDisconnect => true,
            ProductMethod::GithubListRepositories => false,
            ProductMethod::GithubGetFeed => false,
            ProductMethod::GithubListIssues => false,
            ProductMethod::GithubGetDescription => false,
            ProductMethod::GithubGetPull => false,
            ProductMethod::GithubListPullFiles => false,
            ProductMethod::GithubMergePull => true,
            ProductMethod::GithubCreateIssue => true,
            ProductMethod::GithubListComments => false,
            ProductMethod::GithubAddComment => true,
            ProductMethod::GithubAddReaction => true,
            ProductMethod::GithubRemoveReaction => true,
            ProductMethod::IssuesCreate => true,
            ProductMethod::IssuesList => false,
            ProductMethod::IssuesGet => false,
            ProductMethod::IssuesOpenSlot => true,
            ProductMethod::IssuesCallSlot => true,
            ProductMethod::IssuesCloseSlot => true,
            ProductMethod::IssuesGetText => false,
            ProductMethod::IssuesUpdate => true,
            ProductMethod::IssuesSetStatus => true,
            ProductMethod::IssuesSetLead => true,
            ProductMethod::IssuesSetHelper => true,
            ProductMethod::IssuesAddComment => true,
            ProductMethod::IssuesSetExternalLink => true,
            ProductMethod::IssuesGetSource => false,
            ProductMethod::IssuesSetSource => true,
            ProductMethod::IssuesSyncSource => true,
            ProductMethod::IssuesGetGithub => false,
            ProductMethod::IssuesFollow => false,
            ProductMethod::IssuesListChildren => false,
            ProductMethod::ArtifactsCreateBlank => true,
            ProductMethod::ArtifactsRename => true,
            ProductMethod::ArtifactsMove => true,
            ProductMethod::ArtifactsDelete => true,
            ProductMethod::ArtifactsListSessions => false,
            ProductMethod::ArtifactsLinkSession => true,
            ProductMethod::ArtifactsUnlinkSession => true,
            ProductMethod::ArtifactsFollow => false,
            ProductMethod::FoldersList => false,
            ProductMethod::FoldersCreate => true,
            ProductMethod::FoldersRename => true,
            ProductMethod::FoldersMove => true,
            ProductMethod::FoldersDelete => true,
            ProductMethod::WorkflowsList => false,
            ProductMethod::WorkflowsFollowList => false,
            ProductMethod::WorkflowsGet => false,
            ProductMethod::WorkflowsSave => true,
            ProductMethod::WorkflowsDelete => true,
            ProductMethod::WorkflowsRunScript => false,
            ProductMethod::WorkflowRunsList => false,
            ProductMethod::WorkflowRunsFollowList => false,
            ProductMethod::WorkflowRunsGet => false,
            ProductMethod::WorkflowRunsFollowView => false,
            ProductMethod::WorkflowRunsGetStep => false,
            ProductMethod::WorkflowRunsStart => true,
            ProductMethod::WorkflowRunsAnswer => true,
            ProductMethod::WorkflowRunsStop => true,
            ProductMethod::WorkflowRunsRetry => true,
            ProductMethod::CloudGetStatus => false,
            ProductMethod::CloudSignIn => true,
            ProductMethod::CloudCancelSignIn => true,
            ProductMethod::CloudDisconnect => true,
            ProductMethod::WebhooksList => false,
            ProductMethod::WebhooksCreate => true,
            ProductMethod::WebhooksSetSigningSecret => true,
            ProductMethod::WebhooksRevoke => true,
            ProductMethod::WebhooksListDeadLetters => false,
            ProductMethod::WebhooksRemoveDeadLetter => true,
            ProductMethod::DocsJoin => true,
            ProductMethod::DocsKeep => true,
            ProductMethod::DocsGetPersonKey => true,
            ProductMethod::DocsGetPart => false,
            ProductMethod::DocsChange => true,
            ProductMethod::DocsSetPresence => true,
            ProductMethod::DocsSaveVersion => true,
            ProductMethod::DocsLeave => true,
            ProductMethod::PagesList => false,
            ProductMethod::PagesFindByArtifact => false,
            ProductMethod::PagesGet => false,
            ProductMethod::PagesListReleases => false,
            ProductMethod::PagesListSaves => false,
            ProductMethod::PagesListVisits => false,
            ProductMethod::PagesPublish => true,
            ProductMethod::PagesRestoreRelease => true,
            ProductMethod::PagesRestoreSave => true,
            ProductMethod::PagesSetAccess => true,
            ProductMethod::PagesReplaceLink => true,
            ProductMethod::PagesSetOptions => true,
            ProductMethod::PagesSetLive => true,
            ProductMethod::PagesSetServerUnlock => true,
            ProductMethod::PagesUnpublish => true,
            ProductMethod::PagesDelete => true,
            ProductMethod::PagesInvite => true,
            ProductMethod::PagesSetRole => true,
            ProductMethod::PagesRemovePerson => true,
            ProductMethod::PagesPublishDraft => true,
            ProductMethod::PagesCloseDraft => true,
            ProductMethod::PagesListPeople => false,
            ProductMethod::PagesCopy => true,
            ProductMethod::PagesCreateArtifact => true,
            ProductMethod::PagesGetStanding => false,
            ProductMethod::CopiesGetStatus => false,
            ProductMethod::CopiesSet => true,
            ProductMethod::CopiesSetArtifact => true,
            ProductMethod::CopiesListComputers => false,
            ProductMethod::CopiesList => false,
            ProductMethod::CopiesFind => false,
            ProductMethod::CopiesRead => false,
            ProductMethod::AccountKeyGetStatus => false,
            ProductMethod::AccountKeyCreate => true,
            ProductMethod::AccountKeyRequestApproval => true,
            ProductMethod::AccountKeyConfirmRequest => true,
            ProductMethod::AccountKeyCancelRequest => true,
            ProductMethod::AccountKeyListApprovals => false,
            ProductMethod::AccountKeyApprove => true,
            ProductMethod::AccountKeyDeny => true,
            ProductMethod::AccountKeyRecover => true,
            ProductMethod::AccountKeyRecoverWithNessa => true,
            ProductMethod::AccountKeyListDevices => false,
            ProductMethod::AccountKeyRemoveDevice => true,
            ProductMethod::AccountKeySignOutDevice => true,
            ProductMethod::AccountKeyReplaceCode => true,
            ProductMethod::AccountKeyAcceptReplaced => true,
            ProductMethod::AccountKeyStartOver => true,
            ProductMethod::AccountKeySetServerAccess => true,
            ProductMethod::AccountKeySetNessaHelp => true,
            ProductMethod::AccountKeyListUnlocks => false,
            ProductMethod::CloudGetUsage => false,
            ProductMethod::ConnectionAuthenticate => true,
            ProductMethod::ConnectionGet => false,
            ProductMethod::ConnectionRefresh => true,
            ProductMethod::GatewayGetHealth => false,
            ProductMethod::GatewayGetReach => false,
            ProductMethod::GatewayGetActivity => false,
            ProductMethod::GatewayDrain => true,
            ProductMethod::GatewayReopen => true,
            ProductMethod::WindowOpenTab => true,
            ProductMethod::WindowShow => true,
            ProductMethod::FollowsStop => false,
            ProductMethod::GatewaySetAutoContinue => true,
            ProductMethod::WindowPublish => true,
            ProductMethod::WindowAnswer => true,
            ProductMethod::WindowGet => false,
            ProductMethod::WindowArrange => true,
            ProductMethod::WindowClosePane => true,
            ProductMethod::PreviewsOpen => true,
            ProductMethod::TerminalsOpen => true,
            ProductMethod::TerminalsList => false,
            ProductMethod::TerminalsAttach => true,
            ProductMethod::TerminalsFocus => true,
            ProductMethod::TerminalsFit => true,
            ProductMethod::TerminalsDetach => true,
            ProductMethod::TerminalsWrite => true,
            ProductMethod::TerminalsGetHistory => false,
            ProductMethod::TerminalsGetText => false,
            ProductMethod::TerminalsClose => true,
            ProductMethod::TerminalsRename => true,
            ProductMethod::TerminalsGetResumeSettings => false,
            ProductMethod::TerminalsSetResumeSettings => true,
            ProductMethod::TerminalsDeleteSaved => true,
            ProductMethod::LocalPagesRequest => true,
            ProductMethod::LocalPagesRead => false,
            ProductMethod::WindowPublishBrowserPages => true,
            ProductMethod::BrowserPagesList => false,
            ProductMethod::BookmarksList => false,
            ProductMethod::BookmarksFollow => false,
            ProductMethod::BookmarksChange => true,
        }
    }

    pub const fn takes_a_request_id(self) -> bool {
        match self {
            ProductMethod::CredentialsIssue => true,
            ProductMethod::CredentialsIssueForWindow => false,
            ProductMethod::CredentialsList => false,
            ProductMethod::CredentialsRevoke => true,
            ProductMethod::GroupsList => false,
            ProductMethod::GroupsListMembers => false,
            ProductMethod::GroupsCreate => false,
            ProductMethod::PeopleRename => false,
            ProductMethod::OrganizationGetMembershipSource => false,
            ProductMethod::InvitesCreate => false,
            ProductMethod::InvitesList => false,
            ProductMethod::InvitesRevoke => false,
            ProductMethod::PeopleRemove => false,
            ProductMethod::PeopleRestore => false,
            ProductMethod::PeopleSetRole => false,
            ProductMethod::GroupsRename => false,
            ProductMethod::GroupsMove => false,
            ProductMethod::GroupsDelete => false,
            ProductMethod::GroupsAddMember => false,
            ProductMethod::GroupsRemoveMember => false,
            ProductMethod::CredentialsCreateLoginCode => false,
            ProductMethod::GrantsFollow => false,
            ProductMethod::GrantsSet => true,
            ProductMethod::GrantsRevoke => true,
            ProductMethod::GrantsList => false,
            ProductMethod::LinkedFoldersAdd => true,
            ProductMethod::LinkedFoldersRemove => true,
            ProductMethod::LinkedFoldersList => false,
            ProductMethod::FolderAsksAnswer => true,
            ProductMethod::FolderGrantsSet => true,
            ProductMethod::FolderGrantsRevoke => true,
            ProductMethod::FolderGrantsList => false,
            ProductMethod::OwnersSet => true,
            ProductMethod::OwnersList => false,
            ProductMethod::OwnersListPeople => false,
            ProductMethod::SharesSet => true,
            ProductMethod::SharesRevoke => true,
            ProductMethod::SharesList => false,
            ProductMethod::SharesListReceived => false,
            ProductMethod::SharesListSessions => false,
            ProductMethod::SharesGetCandidates => false,
            ProductMethod::OrganizationListKeys => false,
            ProductMethod::OrganizationAttestGateway => false,
            ProductMethod::OrganizationAttestGuest => false,
            ProductMethod::ShareOffersCreate => true,
            ProductMethod::ShareOffersRevoke => false,
            ProductMethod::ShareOffersList => false,
            ProductMethod::OrganizationLink => false,
            ProductMethod::OrganizationProveGateway => false,
            ProductMethod::OrganizationUnlink => false,
            ProductMethod::EnterpriseGet => false,
            ProductMethod::EnterpriseLeave => false,
            ProductMethod::EnterpriseGetInvite => false,
            ProductMethod::EnterpriseGetWaitingInvite => false,
            ProductMethod::EnterpriseJoin => false,
            ProductMethod::EnterpriseRenewLink => false,
            ProductMethod::EnterpriseListInvites => false,
            ProductMethod::EnterpriseListAdmins => false,
            ProductMethod::EnterprisePrepareChange => false,
            ProductMethod::EnterpriseCreateInvite => false,
            ProductMethod::EnterpriseRevokeInvite => false,
            ProductMethod::EnterpriseRemoveOrganization => false,
            ProductMethod::EnterpriseSetPolicy => false,
            ProductMethod::EnterpriseSetIdentity => false,
            ProductMethod::EnterpriseSetAdmins => false,
            ProductMethod::EnterpriseRenamePerson => false,
            ProductMethod::EnterpriseSuspendPerson => false,
            ProductMethod::EnterpriseRemovePerson => false,
            ProductMethod::EnterpriseRestorePerson => false,
            ProductMethod::EnterpriseListPeople => false,
            ProductMethod::OrganizationGetPolicy => false,
            ProductMethod::OrganizationSetPolicy => false,
            ProductMethod::EnterpriseSearchPeople => false,
            ProductMethod::EnterpriseListTeams => false,
            ProductMethod::OrganizationGetLink => false,
            ProductMethod::GuestsRefresh => false,
            ProductMethod::GuestsGetKey => false,
            ProductMethod::GuestsDial => false,
            ProductMethod::GuestsHangUp => false,
            ProductMethod::VisitorsAttest => false,
            ProductMethod::VisitorsListOffers => false,
            ProductMethod::AgentProfilesList => false,
            ProductMethod::AgentProfilesSave => true,
            ProductMethod::AgentProfilesDelete => true,
            ProductMethod::AgentProfilesAddConnector => true,
            ProductMethod::AgentProfilesRemoveConnector => true,
            ProductMethod::ConnectorsList => false,
            ProductMethod::ConnectorsCreate => true,
            ProductMethod::ConnectorsDelete => true,
            ProductMethod::ConnectorsAuthorize => true,
            ProductMethod::ConnectorsRevoke => true,
            ProductMethod::GithubAppGet => false,
            ProductMethod::GithubAppRegister => true,
            ProductMethod::AgentAccountsList => false,
            ProductMethod::AgentAccountsAdd => true,
            ProductMethod::AgentAccountsRename => false,
            ProductMethod::AgentAccountsSetDefault => false,
            ProductMethod::AgentAccountsSetKey => true,
            ProductMethod::AgentAccountsDelete => false,
            ProductMethod::AgentAccountsGetSignInCommand => false,
            ProductMethod::AwayKeysList => false,
            ProductMethod::AwayKeysSet => true,
            ProductMethod::AwayKeysDelete => true,
            ProductMethod::AwayKeysLend => true,
            ProductMethod::SessionCopiesGet => false,
            ProductMethod::SessionCopiesAdd => true,
            ProductMethod::SessionCopiesOpen => true,
            ProductMethod::SessionCopiesClose => true,
            ProductMethod::SessionCopiesPack => true,
            ProductMethod::SessionCopiesDelete => true,
            ProductMethod::FolderCallsTake => true,
            ProductMethod::FolderCallsAnswer => true,
            ProductMethod::SessionPlacesList => false,
            ProductMethod::SessionPlacesMove => true,
            ProductMethod::HandoversList => false,
            ProductMethod::HandoversListAsks => false,
            ProductMethod::HandoversStart => true,
            ProductMethod::HandoversAccept => true,
            ProductMethod::HandoversDecline => true,
            ProductMethod::HandoversEnd => true,
            ProductMethod::AgentsList => false,
            ProductMethod::AgentsListDetails => false,
            ProductMethod::AgentsApplyLaunchSources => true,
            ProductMethod::AgentsSetLaunchSource => true,
            ProductMethod::AgentsSetNativeHooks => true,
            ProductMethod::AgentsFollow => false,
            ProductMethod::AgentsListRuntimes => false,
            ProductMethod::AgentsCheckRuntimes => true,
            ProductMethod::AgentsUpdateRuntimes => true,
            ProductMethod::AgentsSetExecutablePath => true,
            ProductMethod::AgentsSetEnabled => true,
            ProductMethod::PhonesGetEndpoint => false,
            ProductMethod::PhonesAuthorize => false,
            ProductMethod::PhonesGetAuthorization => false,
            ProductMethod::PhoneAlertsSet => true,
            ProductMethod::PhoneAlertsRemove => true,
            ProductMethod::PairingsCreate => false,
            ProductMethod::PairingsList => false,
            ProductMethod::PairingsGet => false,
            ProductMethod::PairingsApprove => false,
            ProductMethod::PairingsDeny => false,
            ProductMethod::PairingsCancel => false,
            ProductMethod::PairingsSetLinking => false,
            ProductMethod::PairingsSetTunnel => false,
            ProductMethod::PairingsGetTunnel => false,
            ProductMethod::PairingsGetAccountDevices => false,
            ProductMethod::PairingsSetAccountDevices => false,
            ProductMethod::MachinesGetOverview => false,
            ProductMethod::PeerGatewaysAdd => false,
            ProductMethod::PeerGatewaysList => false,
            ProductMethod::PeerGatewaysRemove => false,
            ProductMethod::PeerGatewaysSetRelay => false,
            ProductMethod::PeerGatewaysSetCopied => false,
            ProductMethod::RemoteGatewaysList => false,
            ProductMethod::RemoteGatewaysAdd => false,
            ProductMethod::RemoteGatewaysRemove => false,
            ProductMethod::RemoteGatewaysGetCredential => false,
            ProductMethod::SecretsList => false,
            ProductMethod::SecretsSet => true,
            ProductMethod::SecretsLend => true,
            ProductMethod::SecretsDelete => true,
            ProductMethod::VaultGetStatus => false,
            ProductMethod::VaultCreate => false,
            ProductMethod::VaultUnlock => false,
            ProductMethod::VaultSetPassphrase => false,
            ProductMethod::VaultCreateRecoveryCode => false,
            ProductMethod::VaultConfirmRecoveryCode => false,
            ProductMethod::VaultUnlockWithRecoveryCode => false,
            ProductMethod::VaultLock => false,
            ProductMethod::BoatGetStatus => false,
            ProductMethod::BoatConnect => false,
            ProductMethod::BoatSignIn => false,
            ProductMethod::BoatCancelSignIn => false,
            ProductMethod::BoatDisconnect => false,
            ProductMethod::Agent37GetStatus => false,
            ProductMethod::Agent37Connect => false,
            ProductMethod::Agent37Disconnect => false,
            ProductMethod::BoxesGetProvider => false,
            ProductMethod::BoxesSetProvider => false,
            ProductMethod::MachineFoldersListPlaces => false,
            ProductMethod::MachineFoldersList => false,
            ProductMethod::MachineFoldersSearch => false,
            ProductMethod::MachineFoldersCreate => true,
            ProductMethod::AwsSetupListProfiles => false,
            ProductMethod::AwsSetupBegin => false,
            ProductMethod::AwsSetupGet => false,
            ProductMethod::AwsSetupPlan => false,
            ProductMethod::AwsSetupGoBack => false,
            ProductMethod::AwsSetupApprove => false,
            ProductMethod::AwsSetupDelete => false,
            ProductMethod::AwsSetupRetry => false,
            ProductMethod::AwsSetupClose => false,
            ProductMethod::AwsSetupGetGateway => false,
            ProductMethod::AwsSetupGetTemplate => false,
            ProductMethod::AwsSignInBegin => true,
            ProductMethod::AwsSignInRenew => true,
            ProductMethod::AwsSignInGet => false,
            ProductMethod::AwsSignInAnswer => true,
            ProductMethod::AwsSignInCancel => true,
            ProductMethod::BoxesList => false,
            ProductMethod::BoxesCreate => false,
            ProductMethod::BoxesEnsure => false,
            ProductMethod::BoxesWake => false,
            ProductMethod::BoxesSleep => false,
            ProductMethod::BoxesRename => false,
            ProductMethod::BoxesDelete => false,
            ProductMethod::BoxesRemove => true,
            ProductMethod::BudgetsList => false,
            ProductMethod::BudgetsSet => true,
            ProductMethod::BudgetsDelete => true,
            ProductMethod::UsageListModelRequests => false,
            ProductMethod::UsageGetSummary => false,
            ProductMethod::ModelKeysList => false,
            ProductMethod::ModelKeysSet => true,
            ProductMethod::ModelKeysDelete => true,
            ProductMethod::ComputeAccountsList => false,
            ProductMethod::ComputeAccountsConnect => false,
            ProductMethod::ComputeAccountsDisconnect => false,
            ProductMethod::ComputePricesList => false,
            ProductMethod::ComputeOffersList => false,
            ProductMethod::ComputeGroupsList => false,
            ProductMethod::ComputeGroupsGet => false,
            ProductMethod::ComputeGroupsStart => false,
            ProductMethod::ComputeGroupsStop => false,
            ProductMethod::ComputeGroupsListAddresses => false,
            ProductMethod::ComputeGroupsRunScript => false,
            ProductMethod::ComputeJobsStart => false,
            ProductMethod::ComputeJobsGet => false,
            ProductMethod::ComputeJobsStop => false,
            ProductMethod::SimulatorsList => false,
            ProductMethod::SimulatorsGetScreen => false,
            ProductMethod::SimulatorsGetPicture => false,
            ProductMethod::SimulatorsWatch => false,
            ProductMethod::SimulatorsStart => true,
            ProductMethod::SimulatorsStop => true,
            ProductMethod::SimulatorsTap => true,
            ProductMethod::SimulatorsDrag => true,
            ProductMethod::SimulatorsType => true,
            ProductMethod::SimulatorsPress => true,
            ProductMethod::SimulatorsInstall => true,
            ProductMethod::SimulatorsCancelInstall => true,
            ProductMethod::SessionsCreate => true,
            ProductMethod::SessionsGet => false,
            ProductMethod::SessionsGetRecordsHead => false,
            ProductMethod::SessionsListRecords => false,
            ProductMethod::SessionsList => false,
            ProductMethod::SessionsListAll => false,
            ProductMethod::SessionsSend => true,
            ProductMethod::SessionsSteer => true,
            ProductMethod::TurnsRemove => true,
            ProductMethod::TurnsStop => true,
            ProductMethod::SessionsGetReceipt => false,
            ProductMethod::SessionsAddNote => true,
            ProductMethod::SessionsGetNote => false,
            ProductMethod::ReviewsAnswer => true,
            ProductMethod::ReviewsRead => false,
            ProductMethod::QuestionsRead => false,
            ProductMethod::QuestionsAnswer => true,
            ProductMethod::ReviewsCancel => true,
            ProductMethod::SessionsClose => true,
            ProductMethod::SessionsArchive => true,
            ProductMethod::SessionsUnarchive => true,
            ProductMethod::SessionsSetCompanion => true,
            ProductMethod::SessionsRemoveCompanion => true,
            ProductMethod::SessionsRename => true,
            ProductMethod::SessionsListDecisions => false,
            ProductMethod::DecisionsSetAutoPick => false,
            ProductMethod::DecisionsExplain => false,
            ProductMethod::DecisionsListSettled => false,
            ProductMethod::DecisionsGetOverview => false,
            ProductMethod::DecisionsGetHelper => false,
            ProductMethod::DecisionsSetHelper => false,
            ProductMethod::DecisionsGetHelperQueue => false,
            ProductMethod::DecisionsShowAnyway => false,
            ProductMethod::DecisionsDeleteHelperNote => false,
            ProductMethod::ProjectsListRules => false,
            ProductMethod::ProjectsChangeRule => false,
            ProductMethod::SessionsDelete => true,
            ProductMethod::SessionsReorderTurns => true,
            ProductMethod::AttachmentsBeginUpload => true,
            ProductMethod::AttachmentsWriteUpload => false,
            ProductMethod::SessionsSetApprovalMode => true,
            ProductMethod::SessionsGetCatalogHead => false,
            ProductMethod::SessionsListCatalog => false,
            ProductMethod::SessionsGetCatalogEntry => false,
            ProductMethod::SessionsFollowView => false,
            ProductMethod::TurnsFollowView => false,
            ProductMethod::SessionsFollowList => false,
            ProductMethod::PermissionRulesList => false,
            ProductMethod::PermissionRulesRevoke => true,
            ProductMethod::ProjectsCreate => true,
            ProductMethod::ProjectsList => false,
            ProductMethod::ProjectsSetCoordinator => true,
            ProductMethod::ProjectsSetDefaults => true,
            ProductMethod::ProjectsSetHome => true,
            ProductMethod::ProjectsPackFolder => true,
            ProductMethod::ProjectsReadFolderPack => false,
            ProductMethod::ProjectsGetIcon => false,
            ProductMethod::ProjectsWriteFolderPack => true,
            ProductMethod::ReplyStylesGet => false,
            ProductMethod::ReplyStylesSet => false,
            ProductMethod::StepAgentsGet => false,
            ProductMethod::StepAgentsSet => true,
            ProductMethod::SessionsFollow => false,
            ProductMethod::SessionsGetEarlier => false,
            ProductMethod::SessionsGetIdentity => false,
            ProductMethod::SessionsGetTranscript => false,
            ProductMethod::SessionsSearchTranscript => false,
            ProductMethod::AttachmentsRead => false,
            ProductMethod::SessionsGetActiveTurn => false,
            ProductMethod::SessionsSetModel => true,
            ProductMethod::SessionsSetAgent => true,
            ProductMethod::SessionsStartFresh => true,
            ProductMethod::SessionsFork => true,
            ProductMethod::SessionsGetWebhookCursor => false,
            ProductMethod::SessionsResetWebhookCursor => false,
            ProductMethod::SessionsResetSandbox => true,
            ProductMethod::VoiceGetStatus => false,
            ProductMethod::VoiceSetKey => false,
            ProductMethod::VoiceDeleteKey => false,
            ProductMethod::VoiceStartCall => false,
            ProductMethod::VoiceCallTool => false,
            ProductMethod::VoiceRenewCall => false,
            ProductMethod::VoiceEndCall => false,
            ProductMethod::ChangesList => false,
            ProductMethod::ChangesReadFile => false,
            ProductMethod::ChangesGetGuide => false,
            ProductMethod::PullGuidesGet => false,
            ProductMethod::ChangesSetGuide => false,
            ProductMethod::ProjectFilesList => false,
            ProductMethod::ProjectFilesSearch => false,
            ProductMethod::ProjectFilesRead => false,
            ProductMethod::ProjectFilesGetBranch => false,
            ProductMethod::ProjectsListBranches => false,
            ProductMethod::SessionsSetProfile => true,
            ProductMethod::IssueProvidersCloseIssue => false,
            ProductMethod::IssueProvidersCheck => false,
            ProductMethod::ArtifactsRead => false,
            ProductMethod::ArtifactsGet => false,
            ProductMethod::ArtifactsListVersions => false,
            ProductMethod::ArtifactsList => false,
            ProductMethod::ArtifactsMarkOpened => false,
            ProductMethod::ArtifactsAddVersion => true,
            ProductMethod::ArtifactsCreate => true,
            ProductMethod::RecordsList => false,
            ProductMethod::RecordsFollow => false,
            ProductMethod::RecordsGet => false,
            ProductMethod::RecordsSet => false,
            ProductMethod::RecordsDelete => false,
            ProductMethod::ArtifactsListComments => false,
            ProductMethod::ArtifactsListReplies => false,
            ProductMethod::ArtifactsAddComment => true,
            ProductMethod::ArtifactsAddReply => true,
            ProductMethod::ArtifactsResolveComment => true,
            ProductMethod::McpAppsCallTool => true,
            ProductMethod::McpAppsGetResource => true,
            ProductMethod::McpAppsRelease => true,
            ProductMethod::McpAppsSendMessage => true,
            ProductMethod::McpAppsSetModelContext => true,
            ProductMethod::McpServersList => false,
            ProductMethod::McpServersSave => false,
            ProductMethod::McpServersDelete => false,
            ProductMethod::McpServersCheck => false,
            ProductMethod::McpServersAuthorize => false,
            ProductMethod::McpServersRevoke => false,
            ProductMethod::PluginsListTrusted => false,
            ProductMethod::PluginsRevokeTrust => true,
            ProductMethod::PluginsCreateStarter => false,
            ProductMethod::PluginsReview => false,
            ProductMethod::PluginsInstall => true,
            ProductMethod::PluginsUpdate => true,
            ProductMethod::PluginsList => false,
            ProductMethod::PluginsGetPackage => false,
            ProductMethod::PluginsListCatalog => false,
            ProductMethod::PluginsGetCatalogPackage => false,
            ProductMethod::PluginsUninstall => true,
            ProductMethod::PluginsSetVersionApproved => true,
            ProductMethod::PluginsSetSourceBlocked => true,
            ProductMethod::PluginsSetPinned => true,
            ProductMethod::PluginsGetPermissions => false,
            ProductMethod::PluginsSetPermission => true,
            ProductMethod::PluginsIssueCredential => true,
            ProductMethod::PluginsRevokeCredentials => true,
            ProductMethod::PluginsStopSessions => true,
            ProductMethod::PluginsBeginTransfer => false,
            ProductMethod::PluginsWriteTransfer => false,
            ProductMethod::PluginsReadTransfer => false,
            ProductMethod::GithubSetLiveEvents => false,
            ProductMethod::GithubGetStatus => false,
            ProductMethod::GithubConnect => false,
            ProductMethod::GithubCancelConnect => false,
            ProductMethod::GithubDisconnect => false,
            ProductMethod::GithubListRepositories => false,
            ProductMethod::GithubGetFeed => false,
            ProductMethod::GithubListIssues => false,
            ProductMethod::GithubGetDescription => false,
            ProductMethod::GithubGetPull => false,
            ProductMethod::GithubListPullFiles => false,
            ProductMethod::GithubMergePull => true,
            ProductMethod::GithubCreateIssue => true,
            ProductMethod::GithubListComments => false,
            ProductMethod::GithubAddComment => false,
            ProductMethod::GithubAddReaction => false,
            ProductMethod::GithubRemoveReaction => false,
            ProductMethod::IssuesCreate => true,
            ProductMethod::IssuesList => false,
            ProductMethod::IssuesGet => false,
            ProductMethod::IssuesOpenSlot => false,
            ProductMethod::IssuesCallSlot => false,
            ProductMethod::IssuesCloseSlot => false,
            ProductMethod::IssuesGetText => false,
            ProductMethod::IssuesUpdate => false,
            ProductMethod::IssuesSetStatus => false,
            ProductMethod::IssuesSetLead => false,
            ProductMethod::IssuesSetHelper => false,
            ProductMethod::IssuesAddComment => true,
            ProductMethod::IssuesSetExternalLink => false,
            ProductMethod::IssuesGetSource => false,
            ProductMethod::IssuesSetSource => false,
            ProductMethod::IssuesSyncSource => false,
            ProductMethod::IssuesGetGithub => false,
            ProductMethod::IssuesFollow => false,
            ProductMethod::IssuesListChildren => false,
            ProductMethod::ArtifactsCreateBlank => true,
            ProductMethod::ArtifactsRename => true,
            ProductMethod::ArtifactsMove => true,
            ProductMethod::ArtifactsDelete => true,
            ProductMethod::ArtifactsListSessions => false,
            ProductMethod::ArtifactsLinkSession => true,
            ProductMethod::ArtifactsUnlinkSession => true,
            ProductMethod::ArtifactsFollow => false,
            ProductMethod::FoldersList => false,
            ProductMethod::FoldersCreate => true,
            ProductMethod::FoldersRename => true,
            ProductMethod::FoldersMove => true,
            ProductMethod::FoldersDelete => true,
            ProductMethod::WorkflowsList => false,
            ProductMethod::WorkflowsFollowList => false,
            ProductMethod::WorkflowsGet => false,
            ProductMethod::WorkflowsSave => true,
            ProductMethod::WorkflowsDelete => true,
            ProductMethod::WorkflowsRunScript => false,
            ProductMethod::WorkflowRunsList => false,
            ProductMethod::WorkflowRunsFollowList => false,
            ProductMethod::WorkflowRunsGet => false,
            ProductMethod::WorkflowRunsFollowView => false,
            ProductMethod::WorkflowRunsGetStep => false,
            ProductMethod::WorkflowRunsStart => true,
            ProductMethod::WorkflowRunsAnswer => true,
            ProductMethod::WorkflowRunsStop => true,
            ProductMethod::WorkflowRunsRetry => true,
            ProductMethod::CloudGetStatus => false,
            ProductMethod::CloudSignIn => false,
            ProductMethod::CloudCancelSignIn => false,
            ProductMethod::CloudDisconnect => false,
            ProductMethod::WebhooksList => false,
            ProductMethod::WebhooksCreate => false,
            ProductMethod::WebhooksSetSigningSecret => false,
            ProductMethod::WebhooksRevoke => false,
            ProductMethod::WebhooksListDeadLetters => false,
            ProductMethod::WebhooksRemoveDeadLetter => false,
            ProductMethod::DocsJoin => false,
            ProductMethod::DocsKeep => false,
            ProductMethod::DocsGetPersonKey => false,
            ProductMethod::DocsGetPart => false,
            ProductMethod::DocsChange => false,
            ProductMethod::DocsSetPresence => false,
            ProductMethod::DocsSaveVersion => false,
            ProductMethod::DocsLeave => false,
            ProductMethod::PagesList => false,
            ProductMethod::PagesFindByArtifact => false,
            ProductMethod::PagesGet => false,
            ProductMethod::PagesListReleases => false,
            ProductMethod::PagesListSaves => false,
            ProductMethod::PagesListVisits => false,
            ProductMethod::PagesPublish => true,
            ProductMethod::PagesRestoreRelease => true,
            ProductMethod::PagesRestoreSave => true,
            ProductMethod::PagesSetAccess => true,
            ProductMethod::PagesReplaceLink => true,
            ProductMethod::PagesSetOptions => true,
            ProductMethod::PagesSetLive => true,
            ProductMethod::PagesSetServerUnlock => true,
            ProductMethod::PagesUnpublish => true,
            ProductMethod::PagesDelete => true,
            ProductMethod::PagesInvite => true,
            ProductMethod::PagesSetRole => true,
            ProductMethod::PagesRemovePerson => true,
            ProductMethod::PagesPublishDraft => true,
            ProductMethod::PagesCloseDraft => true,
            ProductMethod::PagesListPeople => false,
            ProductMethod::PagesCopy => true,
            ProductMethod::PagesCreateArtifact => true,
            ProductMethod::PagesGetStanding => false,
            ProductMethod::CopiesGetStatus => false,
            ProductMethod::CopiesSet => true,
            ProductMethod::CopiesSetArtifact => true,
            ProductMethod::CopiesListComputers => false,
            ProductMethod::CopiesList => false,
            ProductMethod::CopiesFind => false,
            ProductMethod::CopiesRead => false,
            ProductMethod::AccountKeyGetStatus => false,
            ProductMethod::AccountKeyCreate => true,
            ProductMethod::AccountKeyRequestApproval => true,
            ProductMethod::AccountKeyConfirmRequest => true,
            ProductMethod::AccountKeyCancelRequest => true,
            ProductMethod::AccountKeyListApprovals => false,
            ProductMethod::AccountKeyApprove => true,
            ProductMethod::AccountKeyDeny => true,
            ProductMethod::AccountKeyRecover => true,
            ProductMethod::AccountKeyRecoverWithNessa => true,
            ProductMethod::AccountKeyListDevices => false,
            ProductMethod::AccountKeyRemoveDevice => true,
            ProductMethod::AccountKeySignOutDevice => true,
            ProductMethod::AccountKeyReplaceCode => true,
            ProductMethod::AccountKeyAcceptReplaced => true,
            ProductMethod::AccountKeyStartOver => true,
            ProductMethod::AccountKeySetServerAccess => true,
            ProductMethod::AccountKeySetNessaHelp => true,
            ProductMethod::AccountKeyListUnlocks => false,
            ProductMethod::CloudGetUsage => false,
            ProductMethod::ConnectionAuthenticate => false,
            ProductMethod::ConnectionGet => false,
            ProductMethod::ConnectionRefresh => false,
            ProductMethod::GatewayGetHealth => false,
            ProductMethod::GatewayGetReach => false,
            ProductMethod::GatewayGetActivity => false,
            ProductMethod::GatewayDrain => false,
            ProductMethod::GatewayReopen => false,
            ProductMethod::WindowOpenTab => false,
            ProductMethod::WindowShow => false,
            ProductMethod::FollowsStop => false,
            ProductMethod::GatewaySetAutoContinue => true,
            ProductMethod::WindowPublish => false,
            ProductMethod::WindowAnswer => false,
            ProductMethod::WindowGet => false,
            ProductMethod::WindowArrange => false,
            ProductMethod::WindowClosePane => false,
            ProductMethod::PreviewsOpen => false,
            ProductMethod::TerminalsOpen => true,
            ProductMethod::TerminalsList => false,
            ProductMethod::TerminalsAttach => false,
            ProductMethod::TerminalsFocus => false,
            ProductMethod::TerminalsFit => false,
            ProductMethod::TerminalsDetach => false,
            ProductMethod::TerminalsWrite => false,
            ProductMethod::TerminalsGetHistory => false,
            ProductMethod::TerminalsGetText => false,
            ProductMethod::TerminalsClose => false,
            ProductMethod::TerminalsRename => false,
            ProductMethod::TerminalsGetResumeSettings => false,
            ProductMethod::TerminalsSetResumeSettings => false,
            ProductMethod::TerminalsDeleteSaved => false,
            ProductMethod::LocalPagesRequest => true,
            ProductMethod::LocalPagesRead => false,
            ProductMethod::WindowPublishBrowserPages => true,
            ProductMethod::BrowserPagesList => false,
            ProductMethod::BookmarksList => false,
            ProductMethod::BookmarksFollow => false,
            ProductMethod::BookmarksChange => true,
        }
    }

    pub const fn lane(self) -> ProductLane {
        match self {
            ProductMethod::CredentialsIssue => ProductLane::Requests,
            ProductMethod::CredentialsIssueForWindow => ProductLane::Requests,
            ProductMethod::CredentialsList => ProductLane::Requests,
            ProductMethod::CredentialsRevoke => ProductLane::Requests,
            ProductMethod::GroupsList => ProductLane::Requests,
            ProductMethod::GroupsListMembers => ProductLane::Requests,
            ProductMethod::GroupsCreate => ProductLane::Requests,
            ProductMethod::PeopleRename => ProductLane::Requests,
            ProductMethod::OrganizationGetMembershipSource => ProductLane::Requests,
            ProductMethod::InvitesCreate => ProductLane::Requests,
            ProductMethod::InvitesList => ProductLane::Requests,
            ProductMethod::InvitesRevoke => ProductLane::Requests,
            ProductMethod::PeopleRemove => ProductLane::Requests,
            ProductMethod::PeopleRestore => ProductLane::Requests,
            ProductMethod::PeopleSetRole => ProductLane::Requests,
            ProductMethod::GroupsRename => ProductLane::Requests,
            ProductMethod::GroupsMove => ProductLane::Requests,
            ProductMethod::GroupsDelete => ProductLane::Requests,
            ProductMethod::GroupsAddMember => ProductLane::Requests,
            ProductMethod::GroupsRemoveMember => ProductLane::Requests,
            ProductMethod::CredentialsCreateLoginCode => ProductLane::Requests,
            ProductMethod::GrantsFollow => ProductLane::Requests,
            ProductMethod::GrantsSet => ProductLane::Requests,
            ProductMethod::GrantsRevoke => ProductLane::Requests,
            ProductMethod::GrantsList => ProductLane::Requests,
            ProductMethod::LinkedFoldersAdd => ProductLane::Requests,
            ProductMethod::LinkedFoldersRemove => ProductLane::Requests,
            ProductMethod::LinkedFoldersList => ProductLane::Requests,
            ProductMethod::FolderAsksAnswer => ProductLane::Requests,
            ProductMethod::FolderGrantsSet => ProductLane::Requests,
            ProductMethod::FolderGrantsRevoke => ProductLane::Requests,
            ProductMethod::FolderGrantsList => ProductLane::Requests,
            ProductMethod::OwnersSet => ProductLane::Requests,
            ProductMethod::OwnersList => ProductLane::Requests,
            ProductMethod::OwnersListPeople => ProductLane::Requests,
            ProductMethod::SharesSet => ProductLane::Requests,
            ProductMethod::SharesRevoke => ProductLane::Requests,
            ProductMethod::SharesList => ProductLane::Requests,
            ProductMethod::SharesListReceived => ProductLane::Requests,
            ProductMethod::SharesListSessions => ProductLane::Requests,
            ProductMethod::SharesGetCandidates => ProductLane::Requests,
            ProductMethod::OrganizationListKeys => ProductLane::Requests,
            ProductMethod::OrganizationAttestGateway => ProductLane::Requests,
            ProductMethod::OrganizationAttestGuest => ProductLane::Requests,
            ProductMethod::ShareOffersCreate => ProductLane::Requests,
            ProductMethod::ShareOffersRevoke => ProductLane::Requests,
            ProductMethod::ShareOffersList => ProductLane::Requests,
            ProductMethod::OrganizationLink => ProductLane::Requests,
            ProductMethod::OrganizationProveGateway => ProductLane::Requests,
            ProductMethod::OrganizationUnlink => ProductLane::Requests,
            ProductMethod::EnterpriseGet => ProductLane::Requests,
            ProductMethod::EnterpriseLeave => ProductLane::Requests,
            ProductMethod::EnterpriseGetInvite => ProductLane::Requests,
            ProductMethod::EnterpriseGetWaitingInvite => ProductLane::Requests,
            ProductMethod::EnterpriseJoin => ProductLane::Requests,
            ProductMethod::EnterpriseRenewLink => ProductLane::Requests,
            ProductMethod::EnterpriseListInvites => ProductLane::Requests,
            ProductMethod::EnterpriseListAdmins => ProductLane::Requests,
            ProductMethod::EnterprisePrepareChange => ProductLane::Requests,
            ProductMethod::EnterpriseCreateInvite => ProductLane::Requests,
            ProductMethod::EnterpriseRevokeInvite => ProductLane::Requests,
            ProductMethod::EnterpriseRemoveOrganization => ProductLane::Requests,
            ProductMethod::EnterpriseSetPolicy => ProductLane::Requests,
            ProductMethod::EnterpriseSetIdentity => ProductLane::Requests,
            ProductMethod::EnterpriseSetAdmins => ProductLane::Requests,
            ProductMethod::EnterpriseRenamePerson => ProductLane::Requests,
            ProductMethod::EnterpriseSuspendPerson => ProductLane::Requests,
            ProductMethod::EnterpriseRemovePerson => ProductLane::Requests,
            ProductMethod::EnterpriseRestorePerson => ProductLane::Requests,
            ProductMethod::EnterpriseListPeople => ProductLane::Requests,
            ProductMethod::OrganizationGetPolicy => ProductLane::Requests,
            ProductMethod::OrganizationSetPolicy => ProductLane::Requests,
            ProductMethod::EnterpriseSearchPeople => ProductLane::Requests,
            ProductMethod::EnterpriseListTeams => ProductLane::Requests,
            ProductMethod::OrganizationGetLink => ProductLane::Requests,
            ProductMethod::GuestsRefresh => ProductLane::Requests,
            ProductMethod::GuestsGetKey => ProductLane::Requests,
            ProductMethod::GuestsDial => ProductLane::Requests,
            ProductMethod::GuestsHangUp => ProductLane::Requests,
            ProductMethod::VisitorsAttest => ProductLane::Requests,
            ProductMethod::VisitorsListOffers => ProductLane::Requests,
            ProductMethod::AgentProfilesList => ProductLane::Requests,
            ProductMethod::AgentProfilesSave => ProductLane::Requests,
            ProductMethod::AgentProfilesDelete => ProductLane::Requests,
            ProductMethod::AgentProfilesAddConnector => ProductLane::Requests,
            ProductMethod::AgentProfilesRemoveConnector => ProductLane::Requests,
            ProductMethod::ConnectorsList => ProductLane::Requests,
            ProductMethod::ConnectorsCreate => ProductLane::Requests,
            ProductMethod::ConnectorsDelete => ProductLane::Requests,
            ProductMethod::ConnectorsAuthorize => ProductLane::Requests,
            ProductMethod::ConnectorsRevoke => ProductLane::Requests,
            ProductMethod::GithubAppGet => ProductLane::Requests,
            ProductMethod::GithubAppRegister => ProductLane::Requests,
            ProductMethod::AgentAccountsList => ProductLane::Requests,
            ProductMethod::AgentAccountsAdd => ProductLane::Requests,
            ProductMethod::AgentAccountsRename => ProductLane::Requests,
            ProductMethod::AgentAccountsSetDefault => ProductLane::Requests,
            ProductMethod::AgentAccountsSetKey => ProductLane::Requests,
            ProductMethod::AgentAccountsDelete => ProductLane::Requests,
            ProductMethod::AgentAccountsGetSignInCommand => ProductLane::Requests,
            ProductMethod::AwayKeysList => ProductLane::Requests,
            ProductMethod::AwayKeysSet => ProductLane::Requests,
            ProductMethod::AwayKeysDelete => ProductLane::Requests,
            ProductMethod::AwayKeysLend => ProductLane::Requests,
            ProductMethod::SessionCopiesGet => ProductLane::Requests,
            ProductMethod::SessionCopiesAdd => ProductLane::Requests,
            ProductMethod::SessionCopiesOpen => ProductLane::Requests,
            ProductMethod::SessionCopiesClose => ProductLane::Requests,
            ProductMethod::SessionCopiesPack => ProductLane::Requests,
            ProductMethod::SessionCopiesDelete => ProductLane::Requests,
            ProductMethod::FolderCallsTake => ProductLane::Requests,
            ProductMethod::FolderCallsAnswer => ProductLane::Requests,
            ProductMethod::SessionPlacesList => ProductLane::Requests,
            ProductMethod::SessionPlacesMove => ProductLane::Requests,
            ProductMethod::HandoversList => ProductLane::Requests,
            ProductMethod::HandoversListAsks => ProductLane::Requests,
            ProductMethod::HandoversStart => ProductLane::Requests,
            ProductMethod::HandoversAccept => ProductLane::Requests,
            ProductMethod::HandoversDecline => ProductLane::Requests,
            ProductMethod::HandoversEnd => ProductLane::Requests,
            ProductMethod::AgentsList => ProductLane::Requests,
            ProductMethod::AgentsListDetails => ProductLane::Requests,
            ProductMethod::AgentsApplyLaunchSources => ProductLane::Requests,
            ProductMethod::AgentsSetLaunchSource => ProductLane::Requests,
            ProductMethod::AgentsSetNativeHooks => ProductLane::Requests,
            ProductMethod::AgentsFollow => ProductLane::Requests,
            ProductMethod::AgentsListRuntimes => ProductLane::Requests,
            ProductMethod::AgentsCheckRuntimes => ProductLane::Requests,
            ProductMethod::AgentsUpdateRuntimes => ProductLane::Requests,
            ProductMethod::AgentsSetExecutablePath => ProductLane::Requests,
            ProductMethod::AgentsSetEnabled => ProductLane::Requests,
            ProductMethod::PhonesGetEndpoint => ProductLane::Requests,
            ProductMethod::PhonesAuthorize => ProductLane::Requests,
            ProductMethod::PhonesGetAuthorization => ProductLane::Requests,
            ProductMethod::PhoneAlertsSet => ProductLane::Requests,
            ProductMethod::PhoneAlertsRemove => ProductLane::Requests,
            ProductMethod::PairingsCreate => ProductLane::Requests,
            ProductMethod::PairingsList => ProductLane::Requests,
            ProductMethod::PairingsGet => ProductLane::Requests,
            ProductMethod::PairingsApprove => ProductLane::Requests,
            ProductMethod::PairingsDeny => ProductLane::Controls,
            ProductMethod::PairingsCancel => ProductLane::Controls,
            ProductMethod::PairingsSetLinking => ProductLane::Requests,
            ProductMethod::PairingsSetTunnel => ProductLane::Requests,
            ProductMethod::PairingsGetTunnel => ProductLane::Requests,
            ProductMethod::PairingsGetAccountDevices => ProductLane::Requests,
            ProductMethod::PairingsSetAccountDevices => ProductLane::Requests,
            ProductMethod::MachinesGetOverview => ProductLane::Requests,
            ProductMethod::PeerGatewaysAdd => ProductLane::Requests,
            ProductMethod::PeerGatewaysList => ProductLane::Requests,
            ProductMethod::PeerGatewaysRemove => ProductLane::Requests,
            ProductMethod::PeerGatewaysSetRelay => ProductLane::Requests,
            ProductMethod::PeerGatewaysSetCopied => ProductLane::Requests,
            ProductMethod::RemoteGatewaysList => ProductLane::Requests,
            ProductMethod::RemoteGatewaysAdd => ProductLane::Requests,
            ProductMethod::RemoteGatewaysRemove => ProductLane::Requests,
            ProductMethod::RemoteGatewaysGetCredential => ProductLane::Requests,
            ProductMethod::SecretsList => ProductLane::Requests,
            ProductMethod::SecretsSet => ProductLane::Requests,
            ProductMethod::SecretsLend => ProductLane::Requests,
            ProductMethod::SecretsDelete => ProductLane::Requests,
            ProductMethod::VaultGetStatus => ProductLane::Requests,
            ProductMethod::VaultCreate => ProductLane::Requests,
            ProductMethod::VaultUnlock => ProductLane::Requests,
            ProductMethod::VaultSetPassphrase => ProductLane::Requests,
            ProductMethod::VaultCreateRecoveryCode => ProductLane::Requests,
            ProductMethod::VaultConfirmRecoveryCode => ProductLane::Requests,
            ProductMethod::VaultUnlockWithRecoveryCode => ProductLane::Requests,
            ProductMethod::VaultLock => ProductLane::Requests,
            ProductMethod::BoatGetStatus => ProductLane::Requests,
            ProductMethod::BoatConnect => ProductLane::Requests,
            ProductMethod::BoatSignIn => ProductLane::Requests,
            ProductMethod::BoatCancelSignIn => ProductLane::Requests,
            ProductMethod::BoatDisconnect => ProductLane::Requests,
            ProductMethod::Agent37GetStatus => ProductLane::Requests,
            ProductMethod::Agent37Connect => ProductLane::Requests,
            ProductMethod::Agent37Disconnect => ProductLane::Requests,
            ProductMethod::BoxesGetProvider => ProductLane::Requests,
            ProductMethod::BoxesSetProvider => ProductLane::Requests,
            ProductMethod::MachineFoldersListPlaces => ProductLane::Requests,
            ProductMethod::MachineFoldersList => ProductLane::Requests,
            ProductMethod::MachineFoldersSearch => ProductLane::Requests,
            ProductMethod::MachineFoldersCreate => ProductLane::Requests,
            ProductMethod::AwsSetupListProfiles => ProductLane::Requests,
            ProductMethod::AwsSetupBegin => ProductLane::Requests,
            ProductMethod::AwsSetupGet => ProductLane::Requests,
            ProductMethod::AwsSetupPlan => ProductLane::Requests,
            ProductMethod::AwsSetupGoBack => ProductLane::Requests,
            ProductMethod::AwsSetupApprove => ProductLane::Requests,
            ProductMethod::AwsSetupDelete => ProductLane::Requests,
            ProductMethod::AwsSetupRetry => ProductLane::Requests,
            ProductMethod::AwsSetupClose => ProductLane::Requests,
            ProductMethod::AwsSetupGetGateway => ProductLane::Requests,
            ProductMethod::AwsSetupGetTemplate => ProductLane::Requests,
            ProductMethod::AwsSignInBegin => ProductLane::Requests,
            ProductMethod::AwsSignInRenew => ProductLane::Requests,
            ProductMethod::AwsSignInGet => ProductLane::Requests,
            ProductMethod::AwsSignInAnswer => ProductLane::Requests,
            ProductMethod::AwsSignInCancel => ProductLane::Requests,
            ProductMethod::BoxesList => ProductLane::Requests,
            ProductMethod::BoxesCreate => ProductLane::Requests,
            ProductMethod::BoxesEnsure => ProductLane::Requests,
            ProductMethod::BoxesWake => ProductLane::Requests,
            ProductMethod::BoxesSleep => ProductLane::Requests,
            ProductMethod::BoxesRename => ProductLane::Requests,
            ProductMethod::BoxesDelete => ProductLane::Requests,
            ProductMethod::BoxesRemove => ProductLane::Requests,
            ProductMethod::BudgetsList => ProductLane::Requests,
            ProductMethod::BudgetsSet => ProductLane::Requests,
            ProductMethod::BudgetsDelete => ProductLane::Requests,
            ProductMethod::UsageListModelRequests => ProductLane::Requests,
            ProductMethod::UsageGetSummary => ProductLane::Requests,
            ProductMethod::ModelKeysList => ProductLane::Requests,
            ProductMethod::ModelKeysSet => ProductLane::Requests,
            ProductMethod::ModelKeysDelete => ProductLane::Requests,
            ProductMethod::ComputeAccountsList => ProductLane::Requests,
            ProductMethod::ComputeAccountsConnect => ProductLane::Requests,
            ProductMethod::ComputeAccountsDisconnect => ProductLane::Requests,
            ProductMethod::ComputePricesList => ProductLane::Requests,
            ProductMethod::ComputeOffersList => ProductLane::Requests,
            ProductMethod::ComputeGroupsList => ProductLane::Requests,
            ProductMethod::ComputeGroupsGet => ProductLane::Requests,
            ProductMethod::ComputeGroupsStart => ProductLane::Requests,
            ProductMethod::ComputeGroupsStop => ProductLane::Controls,
            ProductMethod::ComputeGroupsListAddresses => ProductLane::Requests,
            ProductMethod::ComputeGroupsRunScript => ProductLane::Requests,
            ProductMethod::ComputeJobsStart => ProductLane::Requests,
            ProductMethod::ComputeJobsGet => ProductLane::Requests,
            ProductMethod::ComputeJobsStop => ProductLane::Controls,
            ProductMethod::SimulatorsList => ProductLane::Requests,
            ProductMethod::SimulatorsGetScreen => ProductLane::Requests,
            ProductMethod::SimulatorsGetPicture => ProductLane::Requests,
            ProductMethod::SimulatorsWatch => ProductLane::Requests,
            ProductMethod::SimulatorsStart => ProductLane::Requests,
            ProductMethod::SimulatorsStop => ProductLane::Controls,
            ProductMethod::SimulatorsTap => ProductLane::Requests,
            ProductMethod::SimulatorsDrag => ProductLane::Requests,
            ProductMethod::SimulatorsType => ProductLane::Requests,
            ProductMethod::SimulatorsPress => ProductLane::Requests,
            ProductMethod::SimulatorsInstall => ProductLane::Requests,
            ProductMethod::SimulatorsCancelInstall => ProductLane::Requests,
            ProductMethod::SessionsCreate => ProductLane::Requests,
            ProductMethod::SessionsGet => ProductLane::Requests,
            ProductMethod::SessionsGetRecordsHead => ProductLane::RecordReads,
            ProductMethod::SessionsListRecords => ProductLane::RecordReads,
            ProductMethod::SessionsList => ProductLane::Requests,
            ProductMethod::SessionsListAll => ProductLane::Requests,
            ProductMethod::SessionsSend => ProductLane::Requests,
            ProductMethod::SessionsSteer => ProductLane::Requests,
            ProductMethod::TurnsRemove => ProductLane::Controls,
            ProductMethod::TurnsStop => ProductLane::Controls,
            ProductMethod::SessionsGetReceipt => ProductLane::Requests,
            ProductMethod::SessionsAddNote => ProductLane::Requests,
            ProductMethod::SessionsGetNote => ProductLane::Requests,
            ProductMethod::ReviewsAnswer => ProductLane::Controls,
            ProductMethod::ReviewsRead => ProductLane::Controls,
            ProductMethod::QuestionsRead => ProductLane::Controls,
            ProductMethod::QuestionsAnswer => ProductLane::Controls,
            ProductMethod::ReviewsCancel => ProductLane::Controls,
            ProductMethod::SessionsClose => ProductLane::Controls,
            ProductMethod::SessionsArchive => ProductLane::Controls,
            ProductMethod::SessionsUnarchive => ProductLane::Controls,
            ProductMethod::SessionsSetCompanion => ProductLane::Controls,
            ProductMethod::SessionsRemoveCompanion => ProductLane::Controls,
            ProductMethod::SessionsRename => ProductLane::Controls,
            ProductMethod::SessionsListDecisions => ProductLane::Requests,
            ProductMethod::DecisionsSetAutoPick => ProductLane::Requests,
            ProductMethod::DecisionsExplain => ProductLane::Requests,
            ProductMethod::DecisionsListSettled => ProductLane::Requests,
            ProductMethod::DecisionsGetOverview => ProductLane::Requests,
            ProductMethod::DecisionsGetHelper => ProductLane::Requests,
            ProductMethod::DecisionsSetHelper => ProductLane::Requests,
            ProductMethod::DecisionsGetHelperQueue => ProductLane::Requests,
            ProductMethod::DecisionsShowAnyway => ProductLane::Requests,
            ProductMethod::DecisionsDeleteHelperNote => ProductLane::Requests,
            ProductMethod::ProjectsListRules => ProductLane::Requests,
            ProductMethod::ProjectsChangeRule => ProductLane::Requests,
            ProductMethod::SessionsDelete => ProductLane::Deletions,
            ProductMethod::SessionsReorderTurns => ProductLane::Controls,
            ProductMethod::AttachmentsBeginUpload => ProductLane::UploadBegins,
            ProductMethod::AttachmentsWriteUpload => ProductLane::Requests,
            ProductMethod::SessionsSetApprovalMode => ProductLane::Requests,
            ProductMethod::SessionsGetCatalogHead => ProductLane::RecordReads,
            ProductMethod::SessionsListCatalog => ProductLane::RecordReads,
            ProductMethod::SessionsGetCatalogEntry => ProductLane::RecordReads,
            ProductMethod::SessionsFollowView => ProductLane::Requests,
            ProductMethod::TurnsFollowView => ProductLane::Requests,
            ProductMethod::SessionsFollowList => ProductLane::Requests,
            ProductMethod::PermissionRulesList => ProductLane::Requests,
            ProductMethod::PermissionRulesRevoke => ProductLane::Requests,
            ProductMethod::ProjectsCreate => ProductLane::Requests,
            ProductMethod::ProjectsList => ProductLane::Requests,
            ProductMethod::ProjectsSetCoordinator => ProductLane::Requests,
            ProductMethod::ProjectsSetDefaults => ProductLane::Requests,
            ProductMethod::ProjectsSetHome => ProductLane::Requests,
            ProductMethod::ProjectsPackFolder => ProductLane::Requests,
            ProductMethod::ProjectsReadFolderPack => ProductLane::Requests,
            ProductMethod::ProjectsGetIcon => ProductLane::Requests,
            ProductMethod::ProjectsWriteFolderPack => ProductLane::Requests,
            ProductMethod::ReplyStylesGet => ProductLane::Requests,
            ProductMethod::ReplyStylesSet => ProductLane::Requests,
            ProductMethod::StepAgentsGet => ProductLane::Requests,
            ProductMethod::StepAgentsSet => ProductLane::Requests,
            ProductMethod::SessionsFollow => ProductLane::Requests,
            ProductMethod::SessionsGetEarlier => ProductLane::Requests,
            ProductMethod::SessionsGetIdentity => ProductLane::Requests,
            ProductMethod::SessionsGetTranscript => ProductLane::Requests,
            ProductMethod::SessionsSearchTranscript => ProductLane::Requests,
            ProductMethod::AttachmentsRead => ProductLane::ArtifactReads,
            ProductMethod::SessionsGetActiveTurn => ProductLane::Requests,
            ProductMethod::SessionsSetModel => ProductLane::Requests,
            ProductMethod::SessionsSetAgent => ProductLane::Requests,
            ProductMethod::SessionsStartFresh => ProductLane::Requests,
            ProductMethod::SessionsFork => ProductLane::Requests,
            ProductMethod::SessionsGetWebhookCursor => ProductLane::Requests,
            ProductMethod::SessionsResetWebhookCursor => ProductLane::Requests,
            ProductMethod::SessionsResetSandbox => ProductLane::Requests,
            ProductMethod::VoiceGetStatus => ProductLane::Requests,
            ProductMethod::VoiceSetKey => ProductLane::Requests,
            ProductMethod::VoiceDeleteKey => ProductLane::Requests,
            ProductMethod::VoiceStartCall => ProductLane::Requests,
            ProductMethod::VoiceCallTool => ProductLane::Requests,
            ProductMethod::VoiceRenewCall => ProductLane::Requests,
            ProductMethod::VoiceEndCall => ProductLane::Requests,
            ProductMethod::ChangesList => ProductLane::ChangeReads,
            ProductMethod::ChangesReadFile => ProductLane::ChangeReads,
            ProductMethod::ChangesGetGuide => ProductLane::ChangeReads,
            ProductMethod::PullGuidesGet => ProductLane::ChangeReads,
            ProductMethod::ChangesSetGuide => ProductLane::ChangeReads,
            ProductMethod::ProjectFilesList => ProductLane::ChangeReads,
            ProductMethod::ProjectFilesSearch => ProductLane::ChangeReads,
            ProductMethod::ProjectFilesRead => ProductLane::ChangeReads,
            ProductMethod::ProjectFilesGetBranch => ProductLane::ChangeReads,
            ProductMethod::ProjectsListBranches => ProductLane::ChangeReads,
            ProductMethod::SessionsSetProfile => ProductLane::Requests,
            ProductMethod::IssueProvidersCloseIssue => ProductLane::Requests,
            ProductMethod::IssueProvidersCheck => ProductLane::Requests,
            ProductMethod::ArtifactsRead => ProductLane::ArtifactReads,
            ProductMethod::ArtifactsGet => ProductLane::Requests,
            ProductMethod::ArtifactsListVersions => ProductLane::Requests,
            ProductMethod::ArtifactsList => ProductLane::Requests,
            ProductMethod::ArtifactsMarkOpened => ProductLane::Controls,
            ProductMethod::ArtifactsAddVersion => ProductLane::Controls,
            ProductMethod::ArtifactsCreate => ProductLane::Controls,
            ProductMethod::RecordsList => ProductLane::Controls,
            ProductMethod::RecordsFollow => ProductLane::Requests,
            ProductMethod::RecordsGet => ProductLane::Controls,
            ProductMethod::RecordsSet => ProductLane::Controls,
            ProductMethod::RecordsDelete => ProductLane::Controls,
            ProductMethod::ArtifactsListComments => ProductLane::Requests,
            ProductMethod::ArtifactsListReplies => ProductLane::Requests,
            ProductMethod::ArtifactsAddComment => ProductLane::Requests,
            ProductMethod::ArtifactsAddReply => ProductLane::Requests,
            ProductMethod::ArtifactsResolveComment => ProductLane::Requests,
            ProductMethod::McpAppsCallTool => ProductLane::AppCalls,
            ProductMethod::McpAppsGetResource => ProductLane::AppCalls,
            ProductMethod::McpAppsRelease => ProductLane::Controls,
            ProductMethod::McpAppsSendMessage => ProductLane::AppCalls,
            ProductMethod::McpAppsSetModelContext => ProductLane::AppCalls,
            ProductMethod::McpServersList => ProductLane::Requests,
            ProductMethod::McpServersSave => ProductLane::Requests,
            ProductMethod::McpServersDelete => ProductLane::Requests,
            ProductMethod::McpServersCheck => ProductLane::Requests,
            ProductMethod::McpServersAuthorize => ProductLane::Requests,
            ProductMethod::McpServersRevoke => ProductLane::Requests,
            ProductMethod::PluginsListTrusted => ProductLane::Requests,
            ProductMethod::PluginsRevokeTrust => ProductLane::Requests,
            ProductMethod::PluginsCreateStarter => ProductLane::Requests,
            ProductMethod::PluginsReview => ProductLane::Requests,
            ProductMethod::PluginsInstall => ProductLane::Requests,
            ProductMethod::PluginsUpdate => ProductLane::Requests,
            ProductMethod::PluginsList => ProductLane::Requests,
            ProductMethod::PluginsGetPackage => ProductLane::Requests,
            ProductMethod::PluginsListCatalog => ProductLane::Requests,
            ProductMethod::PluginsGetCatalogPackage => ProductLane::Requests,
            ProductMethod::PluginsUninstall => ProductLane::Requests,
            ProductMethod::PluginsSetVersionApproved => ProductLane::Requests,
            ProductMethod::PluginsSetSourceBlocked => ProductLane::Requests,
            ProductMethod::PluginsSetPinned => ProductLane::Requests,
            ProductMethod::PluginsGetPermissions => ProductLane::Requests,
            ProductMethod::PluginsSetPermission => ProductLane::Requests,
            ProductMethod::PluginsIssueCredential => ProductLane::Requests,
            ProductMethod::PluginsRevokeCredentials => ProductLane::Requests,
            ProductMethod::PluginsStopSessions => ProductLane::Requests,
            ProductMethod::PluginsBeginTransfer => ProductLane::Requests,
            ProductMethod::PluginsWriteTransfer => ProductLane::Requests,
            ProductMethod::PluginsReadTransfer => ProductLane::Requests,
            ProductMethod::GithubSetLiveEvents => ProductLane::Requests,
            ProductMethod::GithubGetStatus => ProductLane::Requests,
            ProductMethod::GithubConnect => ProductLane::Requests,
            ProductMethod::GithubCancelConnect => ProductLane::Requests,
            ProductMethod::GithubDisconnect => ProductLane::Requests,
            ProductMethod::GithubListRepositories => ProductLane::Requests,
            ProductMethod::GithubGetFeed => ProductLane::Requests,
            ProductMethod::GithubListIssues => ProductLane::Requests,
            ProductMethod::GithubGetDescription => ProductLane::Requests,
            ProductMethod::GithubGetPull => ProductLane::Requests,
            ProductMethod::GithubListPullFiles => ProductLane::Requests,
            ProductMethod::GithubMergePull => ProductLane::Requests,
            ProductMethod::GithubCreateIssue => ProductLane::Requests,
            ProductMethod::GithubListComments => ProductLane::Requests,
            ProductMethod::GithubAddComment => ProductLane::Requests,
            ProductMethod::GithubAddReaction => ProductLane::Requests,
            ProductMethod::GithubRemoveReaction => ProductLane::Requests,
            ProductMethod::IssuesCreate => ProductLane::Requests,
            ProductMethod::IssuesList => ProductLane::Requests,
            ProductMethod::IssuesGet => ProductLane::Requests,
            ProductMethod::IssuesOpenSlot => ProductLane::Requests,
            ProductMethod::IssuesCallSlot => ProductLane::Requests,
            ProductMethod::IssuesCloseSlot => ProductLane::Requests,
            ProductMethod::IssuesGetText => ProductLane::Requests,
            ProductMethod::IssuesUpdate => ProductLane::Requests,
            ProductMethod::IssuesSetStatus => ProductLane::Requests,
            ProductMethod::IssuesSetLead => ProductLane::Requests,
            ProductMethod::IssuesSetHelper => ProductLane::Requests,
            ProductMethod::IssuesAddComment => ProductLane::Requests,
            ProductMethod::IssuesSetExternalLink => ProductLane::Requests,
            ProductMethod::IssuesGetSource => ProductLane::Requests,
            ProductMethod::IssuesSetSource => ProductLane::Requests,
            ProductMethod::IssuesSyncSource => ProductLane::Requests,
            ProductMethod::IssuesGetGithub => ProductLane::Requests,
            ProductMethod::IssuesFollow => ProductLane::Requests,
            ProductMethod::IssuesListChildren => ProductLane::Requests,
            ProductMethod::ArtifactsCreateBlank => ProductLane::Controls,
            ProductMethod::ArtifactsRename => ProductLane::Controls,
            ProductMethod::ArtifactsMove => ProductLane::Controls,
            ProductMethod::ArtifactsDelete => ProductLane::Controls,
            ProductMethod::ArtifactsListSessions => ProductLane::Requests,
            ProductMethod::ArtifactsLinkSession => ProductLane::Controls,
            ProductMethod::ArtifactsUnlinkSession => ProductLane::Controls,
            ProductMethod::ArtifactsFollow => ProductLane::Requests,
            ProductMethod::FoldersList => ProductLane::Requests,
            ProductMethod::FoldersCreate => ProductLane::Controls,
            ProductMethod::FoldersRename => ProductLane::Controls,
            ProductMethod::FoldersMove => ProductLane::Controls,
            ProductMethod::FoldersDelete => ProductLane::Controls,
            ProductMethod::WorkflowsList => ProductLane::Requests,
            ProductMethod::WorkflowsFollowList => ProductLane::Requests,
            ProductMethod::WorkflowsGet => ProductLane::Requests,
            ProductMethod::WorkflowsSave => ProductLane::Requests,
            ProductMethod::WorkflowsDelete => ProductLane::Requests,
            ProductMethod::WorkflowsRunScript => ProductLane::Requests,
            ProductMethod::WorkflowRunsList => ProductLane::Requests,
            ProductMethod::WorkflowRunsFollowList => ProductLane::Requests,
            ProductMethod::WorkflowRunsGet => ProductLane::Requests,
            ProductMethod::WorkflowRunsFollowView => ProductLane::Requests,
            ProductMethod::WorkflowRunsGetStep => ProductLane::Requests,
            ProductMethod::WorkflowRunsStart => ProductLane::Requests,
            ProductMethod::WorkflowRunsAnswer => ProductLane::Requests,
            ProductMethod::WorkflowRunsStop => ProductLane::Requests,
            ProductMethod::WorkflowRunsRetry => ProductLane::Requests,
            ProductMethod::CloudGetStatus => ProductLane::Requests,
            ProductMethod::CloudSignIn => ProductLane::Requests,
            ProductMethod::CloudCancelSignIn => ProductLane::Requests,
            ProductMethod::CloudDisconnect => ProductLane::Requests,
            ProductMethod::WebhooksList => ProductLane::Requests,
            ProductMethod::WebhooksCreate => ProductLane::Requests,
            ProductMethod::WebhooksSetSigningSecret => ProductLane::Requests,
            ProductMethod::WebhooksRevoke => ProductLane::Requests,
            ProductMethod::WebhooksListDeadLetters => ProductLane::Requests,
            ProductMethod::WebhooksRemoveDeadLetter => ProductLane::Requests,
            ProductMethod::DocsJoin => ProductLane::ArtifactReads,
            ProductMethod::DocsKeep => ProductLane::ArtifactReads,
            ProductMethod::DocsGetPersonKey => ProductLane::Requests,
            ProductMethod::DocsGetPart => ProductLane::ArtifactReads,
            ProductMethod::DocsChange => ProductLane::Requests,
            ProductMethod::DocsSetPresence => ProductLane::Requests,
            ProductMethod::DocsSaveVersion => ProductLane::Requests,
            ProductMethod::DocsLeave => ProductLane::Requests,
            ProductMethod::PagesList => ProductLane::Requests,
            ProductMethod::PagesFindByArtifact => ProductLane::Requests,
            ProductMethod::PagesGet => ProductLane::Requests,
            ProductMethod::PagesListReleases => ProductLane::Requests,
            ProductMethod::PagesListSaves => ProductLane::Requests,
            ProductMethod::PagesListVisits => ProductLane::Requests,
            ProductMethod::PagesPublish => ProductLane::Requests,
            ProductMethod::PagesRestoreRelease => ProductLane::Requests,
            ProductMethod::PagesRestoreSave => ProductLane::Requests,
            ProductMethod::PagesSetAccess => ProductLane::Requests,
            ProductMethod::PagesReplaceLink => ProductLane::Requests,
            ProductMethod::PagesSetOptions => ProductLane::Requests,
            ProductMethod::PagesSetLive => ProductLane::Requests,
            ProductMethod::PagesSetServerUnlock => ProductLane::Requests,
            ProductMethod::PagesUnpublish => ProductLane::Requests,
            ProductMethod::PagesDelete => ProductLane::Requests,
            ProductMethod::PagesInvite => ProductLane::Requests,
            ProductMethod::PagesSetRole => ProductLane::Requests,
            ProductMethod::PagesRemovePerson => ProductLane::Requests,
            ProductMethod::PagesPublishDraft => ProductLane::Requests,
            ProductMethod::PagesCloseDraft => ProductLane::Requests,
            ProductMethod::PagesListPeople => ProductLane::Requests,
            ProductMethod::PagesCopy => ProductLane::Requests,
            ProductMethod::PagesCreateArtifact => ProductLane::Requests,
            ProductMethod::PagesGetStanding => ProductLane::Requests,
            ProductMethod::CopiesGetStatus => ProductLane::Requests,
            ProductMethod::CopiesSet => ProductLane::Requests,
            ProductMethod::CopiesSetArtifact => ProductLane::Requests,
            ProductMethod::CopiesListComputers => ProductLane::Requests,
            ProductMethod::CopiesList => ProductLane::Requests,
            ProductMethod::CopiesFind => ProductLane::Requests,
            ProductMethod::CopiesRead => ProductLane::ArtifactReads,
            ProductMethod::AccountKeyGetStatus => ProductLane::Requests,
            ProductMethod::AccountKeyCreate => ProductLane::Requests,
            ProductMethod::AccountKeyRequestApproval => ProductLane::Requests,
            ProductMethod::AccountKeyConfirmRequest => ProductLane::Requests,
            ProductMethod::AccountKeyCancelRequest => ProductLane::Requests,
            ProductMethod::AccountKeyListApprovals => ProductLane::Requests,
            ProductMethod::AccountKeyApprove => ProductLane::Requests,
            ProductMethod::AccountKeyDeny => ProductLane::Requests,
            ProductMethod::AccountKeyRecover => ProductLane::Requests,
            ProductMethod::AccountKeyRecoverWithNessa => ProductLane::Requests,
            ProductMethod::AccountKeyListDevices => ProductLane::Requests,
            ProductMethod::AccountKeyRemoveDevice => ProductLane::Requests,
            ProductMethod::AccountKeySignOutDevice => ProductLane::Requests,
            ProductMethod::AccountKeyReplaceCode => ProductLane::Requests,
            ProductMethod::AccountKeyAcceptReplaced => ProductLane::Requests,
            ProductMethod::AccountKeyStartOver => ProductLane::Requests,
            ProductMethod::AccountKeySetServerAccess => ProductLane::Requests,
            ProductMethod::AccountKeySetNessaHelp => ProductLane::Requests,
            ProductMethod::AccountKeyListUnlocks => ProductLane::Requests,
            ProductMethod::CloudGetUsage => ProductLane::Requests,
            ProductMethod::ConnectionAuthenticate => ProductLane::Requests,
            ProductMethod::ConnectionGet => ProductLane::Requests,
            ProductMethod::ConnectionRefresh => ProductLane::Requests,
            ProductMethod::GatewayGetHealth => ProductLane::Requests,
            ProductMethod::GatewayGetReach => ProductLane::Requests,
            ProductMethod::GatewayGetActivity => ProductLane::Requests,
            ProductMethod::GatewayDrain => ProductLane::Requests,
            ProductMethod::GatewayReopen => ProductLane::Requests,
            ProductMethod::WindowOpenTab => ProductLane::Controls,
            ProductMethod::WindowShow => ProductLane::Controls,
            ProductMethod::FollowsStop => ProductLane::Requests,
            ProductMethod::GatewaySetAutoContinue => ProductLane::Requests,
            ProductMethod::WindowPublish => ProductLane::Requests,
            ProductMethod::WindowAnswer => ProductLane::Requests,
            ProductMethod::WindowGet => ProductLane::Requests,
            ProductMethod::WindowArrange => ProductLane::Requests,
            ProductMethod::WindowClosePane => ProductLane::Requests,
            ProductMethod::PreviewsOpen => ProductLane::Requests,
            ProductMethod::TerminalsOpen => ProductLane::Requests,
            ProductMethod::TerminalsList => ProductLane::Requests,
            ProductMethod::TerminalsAttach => ProductLane::Requests,
            ProductMethod::TerminalsFocus => ProductLane::Requests,
            ProductMethod::TerminalsFit => ProductLane::Requests,
            ProductMethod::TerminalsDetach => ProductLane::Requests,
            ProductMethod::TerminalsWrite => ProductLane::Requests,
            ProductMethod::TerminalsGetHistory => ProductLane::Requests,
            ProductMethod::TerminalsGetText => ProductLane::Requests,
            ProductMethod::TerminalsClose => ProductLane::Requests,
            ProductMethod::TerminalsRename => ProductLane::Requests,
            ProductMethod::TerminalsGetResumeSettings => ProductLane::Requests,
            ProductMethod::TerminalsSetResumeSettings => ProductLane::Requests,
            ProductMethod::TerminalsDeleteSaved => ProductLane::Requests,
            ProductMethod::LocalPagesRequest => ProductLane::Requests,
            ProductMethod::LocalPagesRead => ProductLane::Requests,
            ProductMethod::WindowPublishBrowserPages => ProductLane::Requests,
            ProductMethod::BrowserPagesList => ProductLane::Requests,
            ProductMethod::BookmarksList => ProductLane::Requests,
            ProductMethod::BookmarksFollow => ProductLane::Requests,
            ProductMethod::BookmarksChange => ProductLane::Requests,
        }
    }

    pub const fn answered_within(self) -> TimeLimit {
        match self {
            ProductMethod::CredentialsIssue => {
                within::<nessa_contract_people::methods::CredentialsIssue>()
            }
            ProductMethod::EnterpriseJoin => {
                within::<nessa_contract_people::methods::EnterpriseJoin>()
            }
            ProductMethod::EnterpriseRenewLink => {
                within::<nessa_contract_people::methods::EnterpriseRenewLink>()
            }
            ProductMethod::ConnectorsCreate => {
                within::<nessa_contract_people::methods::ConnectorsCreate>()
            }
            ProductMethod::ConnectorsDelete => {
                within::<nessa_contract_people::methods::ConnectorsDelete>()
            }
            ProductMethod::ConnectorsAuthorize => {
                within::<nessa_contract_people::methods::ConnectorsAuthorize>()
            }
            ProductMethod::ConnectorsRevoke => {
                within::<nessa_contract_people::methods::ConnectorsRevoke>()
            }
            ProductMethod::SessionCopiesAdd => {
                within::<nessa_contract_machines::methods::SessionCopiesAdd>()
            }
            ProductMethod::SessionCopiesClose => {
                within::<nessa_contract_machines::methods::SessionCopiesClose>()
            }
            ProductMethod::SessionCopiesPack => {
                within::<nessa_contract_machines::methods::SessionCopiesPack>()
            }
            ProductMethod::SessionCopiesDelete => {
                within::<nessa_contract_machines::methods::SessionCopiesDelete>()
            }
            ProductMethod::FolderCallsTake => {
                within::<nessa_contract_machines::methods::FolderCallsTake>()
            }
            ProductMethod::SessionPlacesMove => {
                within::<nessa_contract_machines::methods::SessionPlacesMove>()
            }
            ProductMethod::HandoversListAsks => {
                within::<nessa_contract_machines::methods::HandoversListAsks>()
            }
            ProductMethod::HandoversStart => {
                within::<nessa_contract_machines::methods::HandoversStart>()
            }
            ProductMethod::HandoversAccept => {
                within::<nessa_contract_machines::methods::HandoversAccept>()
            }
            ProductMethod::HandoversDecline => {
                within::<nessa_contract_machines::methods::HandoversDecline>()
            }
            ProductMethod::HandoversEnd => {
                within::<nessa_contract_machines::methods::HandoversEnd>()
            }
            ProductMethod::PeerGatewaysAdd => {
                within::<nessa_contract_machines::methods::PeerGatewaysAdd>()
            }
            ProductMethod::PeerGatewaysRemove => {
                within::<nessa_contract_machines::methods::PeerGatewaysRemove>()
            }
            ProductMethod::PeerGatewaysSetRelay => {
                within::<nessa_contract_machines::methods::PeerGatewaysSetRelay>()
            }
            ProductMethod::PeerGatewaysSetCopied => {
                within::<nessa_contract_machines::methods::PeerGatewaysSetCopied>()
            }
            ProductMethod::VaultCreate => within::<nessa_contract_machines::methods::VaultCreate>(),
            ProductMethod::VaultUnlock => within::<nessa_contract_machines::methods::VaultUnlock>(),
            ProductMethod::VaultSetPassphrase => {
                within::<nessa_contract_machines::methods::VaultSetPassphrase>()
            }
            ProductMethod::VaultUnlockWithRecoveryCode => {
                within::<nessa_contract_machines::methods::VaultUnlockWithRecoveryCode>()
            }
            ProductMethod::BoatGetStatus => {
                within::<nessa_contract_machines::methods::BoatGetStatus>()
            }
            ProductMethod::BoatConnect => within::<nessa_contract_machines::methods::BoatConnect>(),
            ProductMethod::BoatSignIn => within::<nessa_contract_machines::methods::BoatSignIn>(),
            ProductMethod::BoatCancelSignIn => {
                within::<nessa_contract_machines::methods::BoatCancelSignIn>()
            }
            ProductMethod::BoatDisconnect => {
                within::<nessa_contract_machines::methods::BoatDisconnect>()
            }
            ProductMethod::Agent37Connect => {
                within::<nessa_contract_machines::methods::Agent37Connect>()
            }
            ProductMethod::BoxesSetProvider => {
                within::<nessa_contract_machines::methods::BoxesSetProvider>()
            }
            ProductMethod::AwsSetupBegin => {
                within::<nessa_contract_machines::methods::AwsSetupBegin>()
            }
            ProductMethod::AwsSetupGetGateway => {
                within::<nessa_contract_machines::methods::AwsSetupGetGateway>()
            }
            ProductMethod::BoxesCreate => within::<nessa_contract_machines::methods::BoxesCreate>(),
            ProductMethod::BoxesEnsure => within::<nessa_contract_machines::methods::BoxesEnsure>(),
            ProductMethod::BoxesWake => within::<nessa_contract_machines::methods::BoxesWake>(),
            ProductMethod::BoxesSleep => within::<nessa_contract_machines::methods::BoxesSleep>(),
            ProductMethod::BoxesDelete => within::<nessa_contract_machines::methods::BoxesDelete>(),
            ProductMethod::BoxesRemove => within::<nessa_contract_machines::methods::BoxesRemove>(),
            ProductMethod::ModelKeysSet => {
                within::<nessa_contract_machines::methods::ModelKeysSet>()
            }
            ProductMethod::ComputeAccountsList => {
                within::<nessa_contract_machines::methods::ComputeAccountsList>()
            }
            ProductMethod::ComputeAccountsConnect => {
                within::<nessa_contract_machines::methods::ComputeAccountsConnect>()
            }
            ProductMethod::ComputeAccountsDisconnect => {
                within::<nessa_contract_machines::methods::ComputeAccountsDisconnect>()
            }
            ProductMethod::ComputeOffersList => {
                within::<nessa_contract_machines::methods::ComputeOffersList>()
            }
            ProductMethod::ComputeGroupsList => {
                within::<nessa_contract_machines::methods::ComputeGroupsList>()
            }
            ProductMethod::ComputeGroupsGet => {
                within::<nessa_contract_machines::methods::ComputeGroupsGet>()
            }
            ProductMethod::ComputeGroupsStart => {
                within::<nessa_contract_machines::methods::ComputeGroupsStart>()
            }
            ProductMethod::ComputeGroupsStop => {
                within::<nessa_contract_machines::methods::ComputeGroupsStop>()
            }
            ProductMethod::ComputeGroupsListAddresses => {
                within::<nessa_contract_machines::methods::ComputeGroupsListAddresses>()
            }
            ProductMethod::ComputeGroupsRunScript => {
                within::<nessa_contract_machines::methods::ComputeGroupsRunScript>()
            }
            ProductMethod::ComputeJobsStart => {
                within::<nessa_contract_machines::methods::ComputeJobsStart>()
            }
            ProductMethod::ComputeJobsGet => {
                within::<nessa_contract_machines::methods::ComputeJobsGet>()
            }
            ProductMethod::ComputeJobsStop => {
                within::<nessa_contract_machines::methods::ComputeJobsStop>()
            }
            ProductMethod::SimulatorsList => {
                within::<nessa_contract_machines::methods::SimulatorsList>()
            }
            ProductMethod::SimulatorsGetScreen => {
                within::<nessa_contract_machines::methods::SimulatorsGetScreen>()
            }
            ProductMethod::SimulatorsGetPicture => {
                within::<nessa_contract_machines::methods::SimulatorsGetPicture>()
            }
            ProductMethod::SimulatorsWatch => {
                within::<nessa_contract_machines::methods::SimulatorsWatch>()
            }
            ProductMethod::SimulatorsStart => {
                within::<nessa_contract_machines::methods::SimulatorsStart>()
            }
            ProductMethod::SimulatorsStop => {
                within::<nessa_contract_machines::methods::SimulatorsStop>()
            }
            ProductMethod::SimulatorsTap => {
                within::<nessa_contract_machines::methods::SimulatorsTap>()
            }
            ProductMethod::SimulatorsDrag => {
                within::<nessa_contract_machines::methods::SimulatorsDrag>()
            }
            ProductMethod::SimulatorsType => {
                within::<nessa_contract_machines::methods::SimulatorsType>()
            }
            ProductMethod::SimulatorsPress => {
                within::<nessa_contract_machines::methods::SimulatorsPress>()
            }
            ProductMethod::SimulatorsInstall => {
                within::<nessa_contract_machines::methods::SimulatorsInstall>()
            }
            ProductMethod::SimulatorsCancelInstall => {
                within::<nessa_contract_machines::methods::SimulatorsCancelInstall>()
            }
            ProductMethod::SessionsCreate => {
                within::<nessa_contract_sessions::methods::SessionsCreate>()
            }
            ProductMethod::SessionsGetRecordsHead => {
                within::<nessa_contract_sessions::methods::SessionsGetRecordsHead>()
            }
            ProductMethod::SessionsListRecords => {
                within::<nessa_contract_sessions::methods::SessionsListRecords>()
            }
            ProductMethod::SessionsSend => {
                within::<nessa_contract_sessions::methods::SessionsSend>()
            }
            ProductMethod::SessionsSteer => {
                within::<nessa_contract_sessions::methods::SessionsSteer>()
            }
            ProductMethod::TurnsRemove => within::<nessa_contract_sessions::methods::TurnsRemove>(),
            ProductMethod::TurnsStop => within::<nessa_contract_sessions::methods::TurnsStop>(),
            ProductMethod::SessionsAddNote => {
                within::<nessa_contract_sessions::methods::SessionsAddNote>()
            }
            ProductMethod::SessionsClose => {
                within::<nessa_contract_sessions::methods::SessionsClose>()
            }
            ProductMethod::SessionsDelete => {
                within::<nessa_contract_sessions::methods::SessionsDelete>()
            }
            ProductMethod::SessionsReorderTurns => {
                within::<nessa_contract_sessions::methods::SessionsReorderTurns>()
            }
            ProductMethod::AttachmentsBeginUpload => {
                within::<nessa_contract_sessions::methods::AttachmentsBeginUpload>()
            }
            ProductMethod::AttachmentsWriteUpload => {
                within::<nessa_contract_sessions::methods::AttachmentsWriteUpload>()
            }
            ProductMethod::SessionsSetApprovalMode => {
                within::<nessa_contract_sessions::methods::SessionsSetApprovalMode>()
            }
            ProductMethod::SessionsGetCatalogHead => {
                within::<nessa_contract_sessions::methods::SessionsGetCatalogHead>()
            }
            ProductMethod::SessionsListCatalog => {
                within::<nessa_contract_sessions::methods::SessionsListCatalog>()
            }
            ProductMethod::SessionsGetCatalogEntry => {
                within::<nessa_contract_sessions::methods::SessionsGetCatalogEntry>()
            }
            ProductMethod::ProjectsCreate => {
                within::<nessa_contract_sessions::methods::ProjectsCreate>()
            }
            ProductMethod::ProjectsPackFolder => {
                within::<nessa_contract_sessions::methods::ProjectsPackFolder>()
            }
            ProductMethod::ProjectsWriteFolderPack => {
                within::<nessa_contract_sessions::methods::ProjectsWriteFolderPack>()
            }
            ProductMethod::SessionsGetActiveTurn => {
                within::<nessa_contract_sessions::methods::SessionsGetActiveTurn>()
            }
            ProductMethod::SessionsSetModel => {
                within::<nessa_contract_sessions::methods::SessionsSetModel>()
            }
            ProductMethod::SessionsSetAgent => {
                within::<nessa_contract_sessions::methods::SessionsSetAgent>()
            }
            ProductMethod::SessionsStartFresh => {
                within::<nessa_contract_sessions::methods::SessionsStartFresh>()
            }
            ProductMethod::SessionsFork => {
                within::<nessa_contract_sessions::methods::SessionsFork>()
            }
            ProductMethod::SessionsGetWebhookCursor => {
                within::<nessa_contract_sessions::methods::SessionsGetWebhookCursor>()
            }
            ProductMethod::SessionsResetSandbox => {
                within::<nessa_contract_sessions::methods::SessionsResetSandbox>()
            }
            ProductMethod::ChangesList => within::<nessa_contract_sessions::methods::ChangesList>(),
            ProductMethod::ChangesReadFile => {
                within::<nessa_contract_sessions::methods::ChangesReadFile>()
            }
            ProductMethod::ChangesGetGuide => {
                within::<nessa_contract_sessions::methods::ChangesGetGuide>()
            }
            ProductMethod::PullGuidesGet => {
                within::<nessa_contract_sessions::methods::PullGuidesGet>()
            }
            ProductMethod::ChangesSetGuide => {
                within::<nessa_contract_sessions::methods::ChangesSetGuide>()
            }
            ProductMethod::IssueProvidersCloseIssue => {
                within::<nessa_contract_work::methods::IssueProvidersCloseIssue>()
            }
            ProductMethod::IssueProvidersCheck => {
                within::<nessa_contract_work::methods::IssueProvidersCheck>()
            }
            ProductMethod::ArtifactsCreate => {
                within::<nessa_contract_work::methods::ArtifactsCreate>()
            }
            ProductMethod::McpAppsCallTool => {
                within::<nessa_contract_work::methods::McpAppsCallTool>()
            }
            ProductMethod::McpAppsGetResource => {
                within::<nessa_contract_work::methods::McpAppsGetResource>()
            }
            ProductMethod::McpAppsSendMessage => {
                within::<nessa_contract_work::methods::McpAppsSendMessage>()
            }
            ProductMethod::McpAppsSetModelContext => {
                within::<nessa_contract_work::methods::McpAppsSetModelContext>()
            }
            ProductMethod::McpServersSave => {
                within::<nessa_contract_work::methods::McpServersSave>()
            }
            ProductMethod::McpServersDelete => {
                within::<nessa_contract_work::methods::McpServersDelete>()
            }
            ProductMethod::McpServersCheck => {
                within::<nessa_contract_work::methods::McpServersCheck>()
            }
            ProductMethod::McpServersAuthorize => {
                within::<nessa_contract_work::methods::McpServersAuthorize>()
            }
            ProductMethod::McpServersRevoke => {
                within::<nessa_contract_work::methods::McpServersRevoke>()
            }
            ProductMethod::PluginsUpdate => within::<nessa_contract_work::methods::PluginsUpdate>(),
            ProductMethod::PluginsUninstall => {
                within::<nessa_contract_work::methods::PluginsUninstall>()
            }
            ProductMethod::PluginsSetSourceBlocked => {
                within::<nessa_contract_work::methods::PluginsSetSourceBlocked>()
            }
            ProductMethod::PluginsSetPermission => {
                within::<nessa_contract_work::methods::PluginsSetPermission>()
            }
            ProductMethod::PluginsRevokeCredentials => {
                within::<nessa_contract_work::methods::PluginsRevokeCredentials>()
            }
            ProductMethod::PluginsStopSessions => {
                within::<nessa_contract_work::methods::PluginsStopSessions>()
            }
            ProductMethod::GithubSetLiveEvents => {
                within::<nessa_contract_work::methods::GithubSetLiveEvents>()
            }
            ProductMethod::GithubGetStatus => {
                within::<nessa_contract_work::methods::GithubGetStatus>()
            }
            ProductMethod::GithubConnect => within::<nessa_contract_work::methods::GithubConnect>(),
            ProductMethod::GithubCancelConnect => {
                within::<nessa_contract_work::methods::GithubCancelConnect>()
            }
            ProductMethod::GithubDisconnect => {
                within::<nessa_contract_work::methods::GithubDisconnect>()
            }
            ProductMethod::GithubListRepositories => {
                within::<nessa_contract_work::methods::GithubListRepositories>()
            }
            ProductMethod::GithubGetFeed => within::<nessa_contract_work::methods::GithubGetFeed>(),
            ProductMethod::GithubListIssues => {
                within::<nessa_contract_work::methods::GithubListIssues>()
            }
            ProductMethod::GithubGetDescription => {
                within::<nessa_contract_work::methods::GithubGetDescription>()
            }
            ProductMethod::GithubGetPull => within::<nessa_contract_work::methods::GithubGetPull>(),
            ProductMethod::GithubListPullFiles => {
                within::<nessa_contract_work::methods::GithubListPullFiles>()
            }
            ProductMethod::GithubMergePull => {
                within::<nessa_contract_work::methods::GithubMergePull>()
            }
            ProductMethod::GithubCreateIssue => {
                within::<nessa_contract_work::methods::GithubCreateIssue>()
            }
            ProductMethod::GithubListComments => {
                within::<nessa_contract_work::methods::GithubListComments>()
            }
            ProductMethod::GithubAddComment => {
                within::<nessa_contract_work::methods::GithubAddComment>()
            }
            ProductMethod::GithubAddReaction => {
                within::<nessa_contract_work::methods::GithubAddReaction>()
            }
            ProductMethod::GithubRemoveReaction => {
                within::<nessa_contract_work::methods::GithubRemoveReaction>()
            }
            ProductMethod::IssuesCreate => within::<nessa_contract_work::methods::IssuesCreate>(),
            ProductMethod::IssuesOpenSlot => {
                within::<nessa_contract_work::methods::IssuesOpenSlot>()
            }
            ProductMethod::IssuesCallSlot => {
                within::<nessa_contract_work::methods::IssuesCallSlot>()
            }
            ProductMethod::IssuesSetLead => within::<nessa_contract_work::methods::IssuesSetLead>(),
            ProductMethod::IssuesSetSource => {
                within::<nessa_contract_work::methods::IssuesSetSource>()
            }
            ProductMethod::IssuesSyncSource => {
                within::<nessa_contract_work::methods::IssuesSyncSource>()
            }
            ProductMethod::IssuesGetGithub => {
                within::<nessa_contract_work::methods::IssuesGetGithub>()
            }
            ProductMethod::WorkflowsRunScript => {
                within::<nessa_contract_work::methods::WorkflowsRunScript>()
            }
            ProductMethod::PagesPublish => within::<nessa_contract_cloud::methods::PagesPublish>(),
            ProductMethod::PagesSetAccess => {
                within::<nessa_contract_cloud::methods::PagesSetAccess>()
            }
            ProductMethod::PagesPublishDraft => {
                within::<nessa_contract_cloud::methods::PagesPublishDraft>()
            }
            ProductMethod::PagesCopy => within::<nessa_contract_cloud::methods::PagesCopy>(),
            ProductMethod::PagesCreateArtifact => {
                within::<nessa_contract_cloud::methods::PagesCreateArtifact>()
            }
            ProductMethod::LocalPagesRequest => {
                within::<nessa_contract_desk::methods::LocalPagesRequest>()
            }
            _ => TimeLimit::Ordinary,
        }
    }

    #[cfg(test)]
    pub fn takes(self, params: serde_json::Value) -> bool {
        match self {
            ProductMethod::CredentialsIssue => {
                decodes::<nessa_contract_people::methods::CredentialsIssue>(params)
            }
            ProductMethod::CredentialsIssueForWindow => {
                decodes::<nessa_contract_people::methods::CredentialsIssueForWindow>(params)
            }
            ProductMethod::CredentialsList => {
                decodes::<nessa_contract_people::methods::CredentialsList>(params)
            }
            ProductMethod::CredentialsRevoke => {
                decodes::<nessa_contract_people::methods::CredentialsRevoke>(params)
            }
            ProductMethod::GroupsList => {
                decodes::<nessa_contract_people::methods::GroupsList>(params)
            }
            ProductMethod::GroupsListMembers => {
                decodes::<nessa_contract_people::methods::GroupsListMembers>(params)
            }
            ProductMethod::GroupsCreate => {
                decodes::<nessa_contract_people::methods::GroupsCreate>(params)
            }
            ProductMethod::PeopleRename => {
                decodes::<nessa_contract_people::methods::PeopleRename>(params)
            }
            ProductMethod::OrganizationGetMembershipSource => {
                decodes::<nessa_contract_people::methods::OrganizationGetMembershipSource>(params)
            }
            ProductMethod::InvitesCreate => {
                decodes::<nessa_contract_people::methods::InvitesCreate>(params)
            }
            ProductMethod::InvitesList => {
                decodes::<nessa_contract_people::methods::InvitesList>(params)
            }
            ProductMethod::InvitesRevoke => {
                decodes::<nessa_contract_people::methods::InvitesRevoke>(params)
            }
            ProductMethod::PeopleRemove => {
                decodes::<nessa_contract_people::methods::PeopleRemove>(params)
            }
            ProductMethod::PeopleRestore => {
                decodes::<nessa_contract_people::methods::PeopleRestore>(params)
            }
            ProductMethod::PeopleSetRole => {
                decodes::<nessa_contract_people::methods::PeopleSetRole>(params)
            }
            ProductMethod::GroupsRename => {
                decodes::<nessa_contract_people::methods::GroupsRename>(params)
            }
            ProductMethod::GroupsMove => {
                decodes::<nessa_contract_people::methods::GroupsMove>(params)
            }
            ProductMethod::GroupsDelete => {
                decodes::<nessa_contract_people::methods::GroupsDelete>(params)
            }
            ProductMethod::GroupsAddMember => {
                decodes::<nessa_contract_people::methods::GroupsAddMember>(params)
            }
            ProductMethod::GroupsRemoveMember => {
                decodes::<nessa_contract_people::methods::GroupsRemoveMember>(params)
            }
            ProductMethod::CredentialsCreateLoginCode => {
                decodes::<nessa_contract_people::methods::CredentialsCreateLoginCode>(params)
            }
            ProductMethod::GrantsFollow => {
                decodes::<nessa_contract_people::methods::GrantsFollow>(params)
            }
            ProductMethod::GrantsSet => {
                decodes::<nessa_contract_people::methods::GrantsSet>(params)
            }
            ProductMethod::GrantsRevoke => {
                decodes::<nessa_contract_people::methods::GrantsRevoke>(params)
            }
            ProductMethod::GrantsList => {
                decodes::<nessa_contract_people::methods::GrantsList>(params)
            }
            ProductMethod::LinkedFoldersAdd => {
                decodes::<nessa_contract_people::methods::LinkedFoldersAdd>(params)
            }
            ProductMethod::LinkedFoldersRemove => {
                decodes::<nessa_contract_people::methods::LinkedFoldersRemove>(params)
            }
            ProductMethod::LinkedFoldersList => {
                decodes::<nessa_contract_people::methods::LinkedFoldersList>(params)
            }
            ProductMethod::FolderAsksAnswer => {
                decodes::<nessa_contract_people::methods::FolderAsksAnswer>(params)
            }
            ProductMethod::FolderGrantsSet => {
                decodes::<nessa_contract_people::methods::FolderGrantsSet>(params)
            }
            ProductMethod::FolderGrantsRevoke => {
                decodes::<nessa_contract_people::methods::FolderGrantsRevoke>(params)
            }
            ProductMethod::FolderGrantsList => {
                decodes::<nessa_contract_people::methods::FolderGrantsList>(params)
            }
            ProductMethod::OwnersSet => {
                decodes::<nessa_contract_people::methods::OwnersSet>(params)
            }
            ProductMethod::OwnersList => {
                decodes::<nessa_contract_people::methods::OwnersList>(params)
            }
            ProductMethod::OwnersListPeople => {
                decodes::<nessa_contract_people::methods::OwnersListPeople>(params)
            }
            ProductMethod::SharesSet => {
                decodes::<nessa_contract_people::methods::SharesSet>(params)
            }
            ProductMethod::SharesRevoke => {
                decodes::<nessa_contract_people::methods::SharesRevoke>(params)
            }
            ProductMethod::SharesList => {
                decodes::<nessa_contract_people::methods::SharesList>(params)
            }
            ProductMethod::SharesListReceived => {
                decodes::<nessa_contract_people::methods::SharesListReceived>(params)
            }
            ProductMethod::SharesListSessions => {
                decodes::<nessa_contract_people::methods::SharesListSessions>(params)
            }
            ProductMethod::SharesGetCandidates => {
                decodes::<nessa_contract_people::methods::SharesGetCandidates>(params)
            }
            ProductMethod::OrganizationListKeys => {
                decodes::<nessa_contract_people::methods::OrganizationListKeys>(params)
            }
            ProductMethod::OrganizationAttestGateway => {
                decodes::<nessa_contract_people::methods::OrganizationAttestGateway>(params)
            }
            ProductMethod::OrganizationAttestGuest => {
                decodes::<nessa_contract_people::methods::OrganizationAttestGuest>(params)
            }
            ProductMethod::ShareOffersCreate => {
                decodes::<nessa_contract_people::methods::ShareOffersCreate>(params)
            }
            ProductMethod::ShareOffersRevoke => {
                decodes::<nessa_contract_people::methods::ShareOffersRevoke>(params)
            }
            ProductMethod::ShareOffersList => {
                decodes::<nessa_contract_people::methods::ShareOffersList>(params)
            }
            ProductMethod::OrganizationLink => {
                decodes::<nessa_contract_people::methods::OrganizationLink>(params)
            }
            ProductMethod::OrganizationProveGateway => {
                decodes::<nessa_contract_people::methods::OrganizationProveGateway>(params)
            }
            ProductMethod::OrganizationUnlink => {
                decodes::<nessa_contract_people::methods::OrganizationUnlink>(params)
            }
            ProductMethod::EnterpriseGet => {
                decodes::<nessa_contract_people::methods::EnterpriseGet>(params)
            }
            ProductMethod::EnterpriseLeave => {
                decodes::<nessa_contract_people::methods::EnterpriseLeave>(params)
            }
            ProductMethod::EnterpriseGetInvite => {
                decodes::<nessa_contract_people::methods::EnterpriseGetInvite>(params)
            }
            ProductMethod::EnterpriseGetWaitingInvite => {
                decodes::<nessa_contract_people::methods::EnterpriseGetWaitingInvite>(params)
            }
            ProductMethod::EnterpriseJoin => {
                decodes::<nessa_contract_people::methods::EnterpriseJoin>(params)
            }
            ProductMethod::EnterpriseRenewLink => {
                decodes::<nessa_contract_people::methods::EnterpriseRenewLink>(params)
            }
            ProductMethod::EnterpriseListInvites => {
                decodes::<nessa_contract_people::methods::EnterpriseListInvites>(params)
            }
            ProductMethod::EnterpriseListAdmins => {
                decodes::<nessa_contract_people::methods::EnterpriseListAdmins>(params)
            }
            ProductMethod::EnterprisePrepareChange => {
                decodes::<nessa_contract_people::methods::EnterprisePrepareChange>(params)
            }
            ProductMethod::EnterpriseCreateInvite => {
                decodes::<nessa_contract_people::methods::EnterpriseCreateInvite>(params)
            }
            ProductMethod::EnterpriseRevokeInvite => {
                decodes::<nessa_contract_people::methods::EnterpriseRevokeInvite>(params)
            }
            ProductMethod::EnterpriseRemoveOrganization => {
                decodes::<nessa_contract_people::methods::EnterpriseRemoveOrganization>(params)
            }
            ProductMethod::EnterpriseSetPolicy => {
                decodes::<nessa_contract_people::methods::EnterpriseSetPolicy>(params)
            }
            ProductMethod::EnterpriseSetIdentity => {
                decodes::<nessa_contract_people::methods::EnterpriseSetIdentity>(params)
            }
            ProductMethod::EnterpriseSetAdmins => {
                decodes::<nessa_contract_people::methods::EnterpriseSetAdmins>(params)
            }
            ProductMethod::EnterpriseRenamePerson => {
                decodes::<nessa_contract_people::methods::EnterpriseRenamePerson>(params)
            }
            ProductMethod::EnterpriseSuspendPerson => {
                decodes::<nessa_contract_people::methods::EnterpriseSuspendPerson>(params)
            }
            ProductMethod::EnterpriseRemovePerson => {
                decodes::<nessa_contract_people::methods::EnterpriseRemovePerson>(params)
            }
            ProductMethod::EnterpriseRestorePerson => {
                decodes::<nessa_contract_people::methods::EnterpriseRestorePerson>(params)
            }
            ProductMethod::EnterpriseListPeople => {
                decodes::<nessa_contract_people::methods::EnterpriseListPeople>(params)
            }
            ProductMethod::OrganizationGetPolicy => {
                decodes::<nessa_contract_people::methods::OrganizationGetPolicy>(params)
            }
            ProductMethod::OrganizationSetPolicy => {
                decodes::<nessa_contract_people::methods::OrganizationSetPolicy>(params)
            }
            ProductMethod::EnterpriseSearchPeople => {
                decodes::<nessa_contract_people::methods::EnterpriseSearchPeople>(params)
            }
            ProductMethod::EnterpriseListTeams => {
                decodes::<nessa_contract_people::methods::EnterpriseListTeams>(params)
            }
            ProductMethod::OrganizationGetLink => {
                decodes::<nessa_contract_people::methods::OrganizationGetLink>(params)
            }
            ProductMethod::GuestsRefresh => {
                decodes::<nessa_contract_people::methods::GuestsRefresh>(params)
            }
            ProductMethod::GuestsGetKey => {
                decodes::<nessa_contract_people::methods::GuestsGetKey>(params)
            }
            ProductMethod::GuestsDial => {
                decodes::<nessa_contract_people::methods::GuestsDial>(params)
            }
            ProductMethod::GuestsHangUp => {
                decodes::<nessa_contract_people::methods::GuestsHangUp>(params)
            }
            ProductMethod::VisitorsAttest => {
                decodes::<nessa_contract_people::methods::VisitorsAttest>(params)
            }
            ProductMethod::VisitorsListOffers => {
                decodes::<nessa_contract_people::methods::VisitorsListOffers>(params)
            }
            ProductMethod::AgentProfilesList => {
                decodes::<nessa_contract_people::methods::AgentProfilesList>(params)
            }
            ProductMethod::AgentProfilesSave => {
                decodes::<nessa_contract_people::methods::AgentProfilesSave>(params)
            }
            ProductMethod::AgentProfilesDelete => {
                decodes::<nessa_contract_people::methods::AgentProfilesDelete>(params)
            }
            ProductMethod::AgentProfilesAddConnector => {
                decodes::<nessa_contract_people::methods::AgentProfilesAddConnector>(params)
            }
            ProductMethod::AgentProfilesRemoveConnector => {
                decodes::<nessa_contract_people::methods::AgentProfilesRemoveConnector>(params)
            }
            ProductMethod::ConnectorsList => {
                decodes::<nessa_contract_people::methods::ConnectorsList>(params)
            }
            ProductMethod::ConnectorsCreate => {
                decodes::<nessa_contract_people::methods::ConnectorsCreate>(params)
            }
            ProductMethod::ConnectorsDelete => {
                decodes::<nessa_contract_people::methods::ConnectorsDelete>(params)
            }
            ProductMethod::ConnectorsAuthorize => {
                decodes::<nessa_contract_people::methods::ConnectorsAuthorize>(params)
            }
            ProductMethod::ConnectorsRevoke => {
                decodes::<nessa_contract_people::methods::ConnectorsRevoke>(params)
            }
            ProductMethod::GithubAppGet => {
                decodes::<nessa_contract_people::methods::GithubAppGet>(params)
            }
            ProductMethod::GithubAppRegister => {
                decodes::<nessa_contract_people::methods::GithubAppRegister>(params)
            }
            ProductMethod::AgentAccountsList => {
                decodes::<nessa_contract_machines::methods::AgentAccountsList>(params)
            }
            ProductMethod::AgentAccountsAdd => {
                decodes::<nessa_contract_machines::methods::AgentAccountsAdd>(params)
            }
            ProductMethod::AgentAccountsRename => {
                decodes::<nessa_contract_machines::methods::AgentAccountsRename>(params)
            }
            ProductMethod::AgentAccountsSetDefault => {
                decodes::<nessa_contract_machines::methods::AgentAccountsSetDefault>(params)
            }
            ProductMethod::AgentAccountsSetKey => {
                decodes::<nessa_contract_machines::methods::AgentAccountsSetKey>(params)
            }
            ProductMethod::AgentAccountsDelete => {
                decodes::<nessa_contract_machines::methods::AgentAccountsDelete>(params)
            }
            ProductMethod::AgentAccountsGetSignInCommand => {
                decodes::<nessa_contract_machines::methods::AgentAccountsGetSignInCommand>(params)
            }
            ProductMethod::AwayKeysList => {
                decodes::<nessa_contract_machines::methods::AwayKeysList>(params)
            }
            ProductMethod::AwayKeysSet => {
                decodes::<nessa_contract_machines::methods::AwayKeysSet>(params)
            }
            ProductMethod::AwayKeysDelete => {
                decodes::<nessa_contract_machines::methods::AwayKeysDelete>(params)
            }
            ProductMethod::AwayKeysLend => {
                decodes::<nessa_contract_machines::methods::AwayKeysLend>(params)
            }
            ProductMethod::SessionCopiesGet => {
                decodes::<nessa_contract_machines::methods::SessionCopiesGet>(params)
            }
            ProductMethod::SessionCopiesAdd => {
                decodes::<nessa_contract_machines::methods::SessionCopiesAdd>(params)
            }
            ProductMethod::SessionCopiesOpen => {
                decodes::<nessa_contract_machines::methods::SessionCopiesOpen>(params)
            }
            ProductMethod::SessionCopiesClose => {
                decodes::<nessa_contract_machines::methods::SessionCopiesClose>(params)
            }
            ProductMethod::SessionCopiesPack => {
                decodes::<nessa_contract_machines::methods::SessionCopiesPack>(params)
            }
            ProductMethod::SessionCopiesDelete => {
                decodes::<nessa_contract_machines::methods::SessionCopiesDelete>(params)
            }
            ProductMethod::FolderCallsTake => {
                decodes::<nessa_contract_machines::methods::FolderCallsTake>(params)
            }
            ProductMethod::FolderCallsAnswer => {
                decodes::<nessa_contract_machines::methods::FolderCallsAnswer>(params)
            }
            ProductMethod::SessionPlacesList => {
                decodes::<nessa_contract_machines::methods::SessionPlacesList>(params)
            }
            ProductMethod::SessionPlacesMove => {
                decodes::<nessa_contract_machines::methods::SessionPlacesMove>(params)
            }
            ProductMethod::HandoversList => {
                decodes::<nessa_contract_machines::methods::HandoversList>(params)
            }
            ProductMethod::HandoversListAsks => {
                decodes::<nessa_contract_machines::methods::HandoversListAsks>(params)
            }
            ProductMethod::HandoversStart => {
                decodes::<nessa_contract_machines::methods::HandoversStart>(params)
            }
            ProductMethod::HandoversAccept => {
                decodes::<nessa_contract_machines::methods::HandoversAccept>(params)
            }
            ProductMethod::HandoversDecline => {
                decodes::<nessa_contract_machines::methods::HandoversDecline>(params)
            }
            ProductMethod::HandoversEnd => {
                decodes::<nessa_contract_machines::methods::HandoversEnd>(params)
            }
            ProductMethod::AgentsList => {
                decodes::<nessa_contract_machines::methods::AgentsList>(params)
            }
            ProductMethod::AgentsListDetails => {
                decodes::<nessa_contract_machines::methods::AgentsListDetails>(params)
            }
            ProductMethod::AgentsApplyLaunchSources => {
                decodes::<nessa_contract_machines::methods::AgentsApplyLaunchSources>(params)
            }
            ProductMethod::AgentsSetLaunchSource => {
                decodes::<nessa_contract_machines::methods::AgentsSetLaunchSource>(params)
            }
            ProductMethod::AgentsSetNativeHooks => {
                decodes::<nessa_contract_machines::methods::AgentsSetNativeHooks>(params)
            }
            ProductMethod::AgentsFollow => {
                decodes::<nessa_contract_machines::methods::AgentsFollow>(params)
            }
            ProductMethod::AgentsListRuntimes => {
                decodes::<nessa_contract_machines::methods::AgentsListRuntimes>(params)
            }
            ProductMethod::AgentsCheckRuntimes => {
                decodes::<nessa_contract_machines::methods::AgentsCheckRuntimes>(params)
            }
            ProductMethod::AgentsUpdateRuntimes => {
                decodes::<nessa_contract_machines::methods::AgentsUpdateRuntimes>(params)
            }
            ProductMethod::AgentsSetExecutablePath => {
                decodes::<nessa_contract_machines::methods::AgentsSetExecutablePath>(params)
            }
            ProductMethod::AgentsSetEnabled => {
                decodes::<nessa_contract_machines::methods::AgentsSetEnabled>(params)
            }
            ProductMethod::PhonesGetEndpoint => {
                decodes::<nessa_contract_machines::methods::PhonesGetEndpoint>(params)
            }
            ProductMethod::PhonesAuthorize => {
                decodes::<nessa_contract_machines::methods::PhonesAuthorize>(params)
            }
            ProductMethod::PhonesGetAuthorization => {
                decodes::<nessa_contract_machines::methods::PhonesGetAuthorization>(params)
            }
            ProductMethod::PhoneAlertsSet => {
                decodes::<nessa_contract_machines::methods::PhoneAlertsSet>(params)
            }
            ProductMethod::PhoneAlertsRemove => {
                decodes::<nessa_contract_machines::methods::PhoneAlertsRemove>(params)
            }
            ProductMethod::PairingsCreate => {
                decodes::<nessa_contract_machines::methods::PairingsCreate>(params)
            }
            ProductMethod::PairingsList => {
                decodes::<nessa_contract_machines::methods::PairingsList>(params)
            }
            ProductMethod::PairingsGet => {
                decodes::<nessa_contract_machines::methods::PairingsGet>(params)
            }
            ProductMethod::PairingsApprove => {
                decodes::<nessa_contract_machines::methods::PairingsApprove>(params)
            }
            ProductMethod::PairingsDeny => {
                decodes::<nessa_contract_machines::methods::PairingsDeny>(params)
            }
            ProductMethod::PairingsCancel => {
                decodes::<nessa_contract_machines::methods::PairingsCancel>(params)
            }
            ProductMethod::PairingsSetLinking => {
                decodes::<nessa_contract_machines::methods::PairingsSetLinking>(params)
            }
            ProductMethod::PairingsSetTunnel => {
                decodes::<nessa_contract_machines::methods::PairingsSetTunnel>(params)
            }
            ProductMethod::PairingsGetTunnel => {
                decodes::<nessa_contract_machines::methods::PairingsGetTunnel>(params)
            }
            ProductMethod::PairingsGetAccountDevices => {
                decodes::<nessa_contract_machines::methods::PairingsGetAccountDevices>(params)
            }
            ProductMethod::PairingsSetAccountDevices => {
                decodes::<nessa_contract_machines::methods::PairingsSetAccountDevices>(params)
            }
            ProductMethod::MachinesGetOverview => {
                decodes::<nessa_contract_machines::methods::MachinesGetOverview>(params)
            }
            ProductMethod::PeerGatewaysAdd => {
                decodes::<nessa_contract_machines::methods::PeerGatewaysAdd>(params)
            }
            ProductMethod::PeerGatewaysList => {
                decodes::<nessa_contract_machines::methods::PeerGatewaysList>(params)
            }
            ProductMethod::PeerGatewaysRemove => {
                decodes::<nessa_contract_machines::methods::PeerGatewaysRemove>(params)
            }
            ProductMethod::PeerGatewaysSetRelay => {
                decodes::<nessa_contract_machines::methods::PeerGatewaysSetRelay>(params)
            }
            ProductMethod::PeerGatewaysSetCopied => {
                decodes::<nessa_contract_machines::methods::PeerGatewaysSetCopied>(params)
            }
            ProductMethod::RemoteGatewaysList => {
                decodes::<nessa_contract_machines::methods::RemoteGatewaysList>(params)
            }
            ProductMethod::RemoteGatewaysAdd => {
                decodes::<nessa_contract_machines::methods::RemoteGatewaysAdd>(params)
            }
            ProductMethod::RemoteGatewaysRemove => {
                decodes::<nessa_contract_machines::methods::RemoteGatewaysRemove>(params)
            }
            ProductMethod::RemoteGatewaysGetCredential => {
                decodes::<nessa_contract_machines::methods::RemoteGatewaysGetCredential>(params)
            }
            ProductMethod::SecretsList => {
                decodes::<nessa_contract_machines::methods::SecretsList>(params)
            }
            ProductMethod::SecretsSet => {
                decodes::<nessa_contract_machines::methods::SecretsSet>(params)
            }
            ProductMethod::SecretsLend => {
                decodes::<nessa_contract_machines::methods::SecretsLend>(params)
            }
            ProductMethod::SecretsDelete => {
                decodes::<nessa_contract_machines::methods::SecretsDelete>(params)
            }
            ProductMethod::VaultGetStatus => {
                decodes::<nessa_contract_machines::methods::VaultGetStatus>(params)
            }
            ProductMethod::VaultCreate => {
                decodes::<nessa_contract_machines::methods::VaultCreate>(params)
            }
            ProductMethod::VaultUnlock => {
                decodes::<nessa_contract_machines::methods::VaultUnlock>(params)
            }
            ProductMethod::VaultSetPassphrase => {
                decodes::<nessa_contract_machines::methods::VaultSetPassphrase>(params)
            }
            ProductMethod::VaultCreateRecoveryCode => {
                decodes::<nessa_contract_machines::methods::VaultCreateRecoveryCode>(params)
            }
            ProductMethod::VaultConfirmRecoveryCode => {
                decodes::<nessa_contract_machines::methods::VaultConfirmRecoveryCode>(params)
            }
            ProductMethod::VaultUnlockWithRecoveryCode => {
                decodes::<nessa_contract_machines::methods::VaultUnlockWithRecoveryCode>(params)
            }
            ProductMethod::VaultLock => {
                decodes::<nessa_contract_machines::methods::VaultLock>(params)
            }
            ProductMethod::BoatGetStatus => {
                decodes::<nessa_contract_machines::methods::BoatGetStatus>(params)
            }
            ProductMethod::BoatConnect => {
                decodes::<nessa_contract_machines::methods::BoatConnect>(params)
            }
            ProductMethod::BoatSignIn => {
                decodes::<nessa_contract_machines::methods::BoatSignIn>(params)
            }
            ProductMethod::BoatCancelSignIn => {
                decodes::<nessa_contract_machines::methods::BoatCancelSignIn>(params)
            }
            ProductMethod::BoatDisconnect => {
                decodes::<nessa_contract_machines::methods::BoatDisconnect>(params)
            }
            ProductMethod::Agent37GetStatus => {
                decodes::<nessa_contract_machines::methods::Agent37GetStatus>(params)
            }
            ProductMethod::Agent37Connect => {
                decodes::<nessa_contract_machines::methods::Agent37Connect>(params)
            }
            ProductMethod::Agent37Disconnect => {
                decodes::<nessa_contract_machines::methods::Agent37Disconnect>(params)
            }
            ProductMethod::BoxesGetProvider => {
                decodes::<nessa_contract_machines::methods::BoxesGetProvider>(params)
            }
            ProductMethod::BoxesSetProvider => {
                decodes::<nessa_contract_machines::methods::BoxesSetProvider>(params)
            }
            ProductMethod::MachineFoldersListPlaces => {
                decodes::<nessa_contract_machines::methods::MachineFoldersListPlaces>(params)
            }
            ProductMethod::MachineFoldersList => {
                decodes::<nessa_contract_machines::methods::MachineFoldersList>(params)
            }
            ProductMethod::MachineFoldersSearch => {
                decodes::<nessa_contract_machines::methods::MachineFoldersSearch>(params)
            }
            ProductMethod::MachineFoldersCreate => {
                decodes::<nessa_contract_machines::methods::MachineFoldersCreate>(params)
            }
            ProductMethod::AwsSetupListProfiles => {
                decodes::<nessa_contract_machines::methods::AwsSetupListProfiles>(params)
            }
            ProductMethod::AwsSetupBegin => {
                decodes::<nessa_contract_machines::methods::AwsSetupBegin>(params)
            }
            ProductMethod::AwsSetupGet => {
                decodes::<nessa_contract_machines::methods::AwsSetupGet>(params)
            }
            ProductMethod::AwsSetupPlan => {
                decodes::<nessa_contract_machines::methods::AwsSetupPlan>(params)
            }
            ProductMethod::AwsSetupGoBack => {
                decodes::<nessa_contract_machines::methods::AwsSetupGoBack>(params)
            }
            ProductMethod::AwsSetupApprove => {
                decodes::<nessa_contract_machines::methods::AwsSetupApprove>(params)
            }
            ProductMethod::AwsSetupDelete => {
                decodes::<nessa_contract_machines::methods::AwsSetupDelete>(params)
            }
            ProductMethod::AwsSetupRetry => {
                decodes::<nessa_contract_machines::methods::AwsSetupRetry>(params)
            }
            ProductMethod::AwsSetupClose => {
                decodes::<nessa_contract_machines::methods::AwsSetupClose>(params)
            }
            ProductMethod::AwsSetupGetGateway => {
                decodes::<nessa_contract_machines::methods::AwsSetupGetGateway>(params)
            }
            ProductMethod::AwsSetupGetTemplate => {
                decodes::<nessa_contract_machines::methods::AwsSetupGetTemplate>(params)
            }
            ProductMethod::AwsSignInBegin => {
                decodes::<nessa_contract_machines::methods::AwsSignInBegin>(params)
            }
            ProductMethod::AwsSignInRenew => {
                decodes::<nessa_contract_machines::methods::AwsSignInRenew>(params)
            }
            ProductMethod::AwsSignInGet => {
                decodes::<nessa_contract_machines::methods::AwsSignInGet>(params)
            }
            ProductMethod::AwsSignInAnswer => {
                decodes::<nessa_contract_machines::methods::AwsSignInAnswer>(params)
            }
            ProductMethod::AwsSignInCancel => {
                decodes::<nessa_contract_machines::methods::AwsSignInCancel>(params)
            }
            ProductMethod::BoxesList => {
                decodes::<nessa_contract_machines::methods::BoxesList>(params)
            }
            ProductMethod::BoxesCreate => {
                decodes::<nessa_contract_machines::methods::BoxesCreate>(params)
            }
            ProductMethod::BoxesEnsure => {
                decodes::<nessa_contract_machines::methods::BoxesEnsure>(params)
            }
            ProductMethod::BoxesWake => {
                decodes::<nessa_contract_machines::methods::BoxesWake>(params)
            }
            ProductMethod::BoxesSleep => {
                decodes::<nessa_contract_machines::methods::BoxesSleep>(params)
            }
            ProductMethod::BoxesRename => {
                decodes::<nessa_contract_machines::methods::BoxesRename>(params)
            }
            ProductMethod::BoxesDelete => {
                decodes::<nessa_contract_machines::methods::BoxesDelete>(params)
            }
            ProductMethod::BoxesRemove => {
                decodes::<nessa_contract_machines::methods::BoxesRemove>(params)
            }
            ProductMethod::BudgetsList => {
                decodes::<nessa_contract_machines::methods::BudgetsList>(params)
            }
            ProductMethod::BudgetsSet => {
                decodes::<nessa_contract_machines::methods::BudgetsSet>(params)
            }
            ProductMethod::BudgetsDelete => {
                decodes::<nessa_contract_machines::methods::BudgetsDelete>(params)
            }
            ProductMethod::UsageListModelRequests => {
                decodes::<nessa_contract_machines::methods::UsageListModelRequests>(params)
            }
            ProductMethod::UsageGetSummary => {
                decodes::<nessa_contract_machines::methods::UsageGetSummary>(params)
            }
            ProductMethod::ModelKeysList => {
                decodes::<nessa_contract_machines::methods::ModelKeysList>(params)
            }
            ProductMethod::ModelKeysSet => {
                decodes::<nessa_contract_machines::methods::ModelKeysSet>(params)
            }
            ProductMethod::ModelKeysDelete => {
                decodes::<nessa_contract_machines::methods::ModelKeysDelete>(params)
            }
            ProductMethod::ComputeAccountsList => {
                decodes::<nessa_contract_machines::methods::ComputeAccountsList>(params)
            }
            ProductMethod::ComputeAccountsConnect => {
                decodes::<nessa_contract_machines::methods::ComputeAccountsConnect>(params)
            }
            ProductMethod::ComputeAccountsDisconnect => {
                decodes::<nessa_contract_machines::methods::ComputeAccountsDisconnect>(params)
            }
            ProductMethod::ComputePricesList => {
                decodes::<nessa_contract_machines::methods::ComputePricesList>(params)
            }
            ProductMethod::ComputeOffersList => {
                decodes::<nessa_contract_machines::methods::ComputeOffersList>(params)
            }
            ProductMethod::ComputeGroupsList => {
                decodes::<nessa_contract_machines::methods::ComputeGroupsList>(params)
            }
            ProductMethod::ComputeGroupsGet => {
                decodes::<nessa_contract_machines::methods::ComputeGroupsGet>(params)
            }
            ProductMethod::ComputeGroupsStart => {
                decodes::<nessa_contract_machines::methods::ComputeGroupsStart>(params)
            }
            ProductMethod::ComputeGroupsStop => {
                decodes::<nessa_contract_machines::methods::ComputeGroupsStop>(params)
            }
            ProductMethod::ComputeGroupsListAddresses => {
                decodes::<nessa_contract_machines::methods::ComputeGroupsListAddresses>(params)
            }
            ProductMethod::ComputeGroupsRunScript => {
                decodes::<nessa_contract_machines::methods::ComputeGroupsRunScript>(params)
            }
            ProductMethod::ComputeJobsStart => {
                decodes::<nessa_contract_machines::methods::ComputeJobsStart>(params)
            }
            ProductMethod::ComputeJobsGet => {
                decodes::<nessa_contract_machines::methods::ComputeJobsGet>(params)
            }
            ProductMethod::ComputeJobsStop => {
                decodes::<nessa_contract_machines::methods::ComputeJobsStop>(params)
            }
            ProductMethod::SimulatorsList => {
                decodes::<nessa_contract_machines::methods::SimulatorsList>(params)
            }
            ProductMethod::SimulatorsGetScreen => {
                decodes::<nessa_contract_machines::methods::SimulatorsGetScreen>(params)
            }
            ProductMethod::SimulatorsGetPicture => {
                decodes::<nessa_contract_machines::methods::SimulatorsGetPicture>(params)
            }
            ProductMethod::SimulatorsWatch => {
                decodes::<nessa_contract_machines::methods::SimulatorsWatch>(params)
            }
            ProductMethod::SimulatorsStart => {
                decodes::<nessa_contract_machines::methods::SimulatorsStart>(params)
            }
            ProductMethod::SimulatorsStop => {
                decodes::<nessa_contract_machines::methods::SimulatorsStop>(params)
            }
            ProductMethod::SimulatorsTap => {
                decodes::<nessa_contract_machines::methods::SimulatorsTap>(params)
            }
            ProductMethod::SimulatorsDrag => {
                decodes::<nessa_contract_machines::methods::SimulatorsDrag>(params)
            }
            ProductMethod::SimulatorsType => {
                decodes::<nessa_contract_machines::methods::SimulatorsType>(params)
            }
            ProductMethod::SimulatorsPress => {
                decodes::<nessa_contract_machines::methods::SimulatorsPress>(params)
            }
            ProductMethod::SimulatorsInstall => {
                decodes::<nessa_contract_machines::methods::SimulatorsInstall>(params)
            }
            ProductMethod::SimulatorsCancelInstall => {
                decodes::<nessa_contract_machines::methods::SimulatorsCancelInstall>(params)
            }
            ProductMethod::SessionsCreate => {
                decodes::<nessa_contract_sessions::methods::SessionsCreate>(params)
            }
            ProductMethod::SessionsGet => {
                decodes::<nessa_contract_sessions::methods::SessionsGet>(params)
            }
            ProductMethod::SessionsGetRecordsHead => {
                decodes::<nessa_contract_sessions::methods::SessionsGetRecordsHead>(params)
            }
            ProductMethod::SessionsListRecords => {
                decodes::<nessa_contract_sessions::methods::SessionsListRecords>(params)
            }
            ProductMethod::SessionsList => {
                decodes::<nessa_contract_sessions::methods::SessionsList>(params)
            }
            ProductMethod::SessionsListAll => {
                decodes::<nessa_contract_sessions::methods::SessionsListAll>(params)
            }
            ProductMethod::SessionsSend => {
                decodes::<nessa_contract_sessions::methods::SessionsSend>(params)
            }
            ProductMethod::SessionsSteer => {
                decodes::<nessa_contract_sessions::methods::SessionsSteer>(params)
            }
            ProductMethod::TurnsRemove => {
                decodes::<nessa_contract_sessions::methods::TurnsRemove>(params)
            }
            ProductMethod::TurnsStop => {
                decodes::<nessa_contract_sessions::methods::TurnsStop>(params)
            }
            ProductMethod::SessionsGetReceipt => {
                decodes::<nessa_contract_sessions::methods::SessionsGetReceipt>(params)
            }
            ProductMethod::SessionsAddNote => {
                decodes::<nessa_contract_sessions::methods::SessionsAddNote>(params)
            }
            ProductMethod::SessionsGetNote => {
                decodes::<nessa_contract_sessions::methods::SessionsGetNote>(params)
            }
            ProductMethod::ReviewsAnswer => {
                decodes::<nessa_contract_sessions::methods::ReviewsAnswer>(params)
            }
            ProductMethod::ReviewsRead => {
                decodes::<nessa_contract_sessions::methods::ReviewsRead>(params)
            }
            ProductMethod::QuestionsRead => {
                decodes::<nessa_contract_sessions::methods::QuestionsRead>(params)
            }
            ProductMethod::QuestionsAnswer => {
                decodes::<nessa_contract_sessions::methods::QuestionsAnswer>(params)
            }
            ProductMethod::ReviewsCancel => {
                decodes::<nessa_contract_sessions::methods::ReviewsCancel>(params)
            }
            ProductMethod::SessionsClose => {
                decodes::<nessa_contract_sessions::methods::SessionsClose>(params)
            }
            ProductMethod::SessionsArchive => {
                decodes::<nessa_contract_sessions::methods::SessionsArchive>(params)
            }
            ProductMethod::SessionsUnarchive => {
                decodes::<nessa_contract_sessions::methods::SessionsUnarchive>(params)
            }
            ProductMethod::SessionsSetCompanion => {
                decodes::<nessa_contract_sessions::methods::SessionsSetCompanion>(params)
            }
            ProductMethod::SessionsRemoveCompanion => {
                decodes::<nessa_contract_sessions::methods::SessionsRemoveCompanion>(params)
            }
            ProductMethod::SessionsRename => {
                decodes::<nessa_contract_sessions::methods::SessionsRename>(params)
            }
            ProductMethod::SessionsListDecisions => {
                decodes::<nessa_contract_sessions::methods::SessionsListDecisions>(params)
            }
            ProductMethod::DecisionsSetAutoPick => {
                decodes::<nessa_contract_sessions::methods::DecisionsSetAutoPick>(params)
            }
            ProductMethod::DecisionsExplain => {
                decodes::<nessa_contract_sessions::methods::DecisionsExplain>(params)
            }
            ProductMethod::DecisionsListSettled => {
                decodes::<nessa_contract_sessions::methods::DecisionsListSettled>(params)
            }
            ProductMethod::DecisionsGetOverview => {
                decodes::<nessa_contract_sessions::methods::DecisionsGetOverview>(params)
            }
            ProductMethod::DecisionsGetHelper => {
                decodes::<nessa_contract_sessions::methods::DecisionsGetHelper>(params)
            }
            ProductMethod::DecisionsSetHelper => {
                decodes::<nessa_contract_sessions::methods::DecisionsSetHelper>(params)
            }
            ProductMethod::DecisionsGetHelperQueue => {
                decodes::<nessa_contract_sessions::methods::DecisionsGetHelperQueue>(params)
            }
            ProductMethod::DecisionsShowAnyway => {
                decodes::<nessa_contract_sessions::methods::DecisionsShowAnyway>(params)
            }
            ProductMethod::DecisionsDeleteHelperNote => {
                decodes::<nessa_contract_sessions::methods::DecisionsDeleteHelperNote>(params)
            }
            ProductMethod::ProjectsListRules => {
                decodes::<nessa_contract_sessions::methods::ProjectsListRules>(params)
            }
            ProductMethod::ProjectsChangeRule => {
                decodes::<nessa_contract_sessions::methods::ProjectsChangeRule>(params)
            }
            ProductMethod::SessionsDelete => {
                decodes::<nessa_contract_sessions::methods::SessionsDelete>(params)
            }
            ProductMethod::SessionsReorderTurns => {
                decodes::<nessa_contract_sessions::methods::SessionsReorderTurns>(params)
            }
            ProductMethod::AttachmentsBeginUpload => {
                decodes::<nessa_contract_sessions::methods::AttachmentsBeginUpload>(params)
            }
            ProductMethod::AttachmentsWriteUpload => {
                decodes::<nessa_contract_sessions::methods::AttachmentsWriteUpload>(params)
            }
            ProductMethod::SessionsSetApprovalMode => {
                decodes::<nessa_contract_sessions::methods::SessionsSetApprovalMode>(params)
            }
            ProductMethod::SessionsGetCatalogHead => {
                decodes::<nessa_contract_sessions::methods::SessionsGetCatalogHead>(params)
            }
            ProductMethod::SessionsListCatalog => {
                decodes::<nessa_contract_sessions::methods::SessionsListCatalog>(params)
            }
            ProductMethod::SessionsGetCatalogEntry => {
                decodes::<nessa_contract_sessions::methods::SessionsGetCatalogEntry>(params)
            }
            ProductMethod::SessionsFollowView => {
                decodes::<nessa_contract_sessions::methods::SessionsFollowView>(params)
            }
            ProductMethod::TurnsFollowView => {
                decodes::<nessa_contract_sessions::methods::TurnsFollowView>(params)
            }
            ProductMethod::SessionsFollowList => {
                decodes::<nessa_contract_sessions::methods::SessionsFollowList>(params)
            }
            ProductMethod::PermissionRulesList => {
                decodes::<nessa_contract_sessions::methods::PermissionRulesList>(params)
            }
            ProductMethod::PermissionRulesRevoke => {
                decodes::<nessa_contract_sessions::methods::PermissionRulesRevoke>(params)
            }
            ProductMethod::ProjectsCreate => {
                decodes::<nessa_contract_sessions::methods::ProjectsCreate>(params)
            }
            ProductMethod::ProjectsList => {
                decodes::<nessa_contract_sessions::methods::ProjectsList>(params)
            }
            ProductMethod::ProjectsSetCoordinator => {
                decodes::<nessa_contract_sessions::methods::ProjectsSetCoordinator>(params)
            }
            ProductMethod::ProjectsSetDefaults => {
                decodes::<nessa_contract_sessions::methods::ProjectsSetDefaults>(params)
            }
            ProductMethod::ProjectsSetHome => {
                decodes::<nessa_contract_sessions::methods::ProjectsSetHome>(params)
            }
            ProductMethod::ProjectsPackFolder => {
                decodes::<nessa_contract_sessions::methods::ProjectsPackFolder>(params)
            }
            ProductMethod::ProjectsReadFolderPack => {
                decodes::<nessa_contract_sessions::methods::ProjectsReadFolderPack>(params)
            }
            ProductMethod::ProjectsGetIcon => {
                decodes::<nessa_contract_sessions::methods::ProjectsGetIcon>(params)
            }
            ProductMethod::ProjectsWriteFolderPack => {
                decodes::<nessa_contract_sessions::methods::ProjectsWriteFolderPack>(params)
            }
            ProductMethod::ReplyStylesGet => {
                decodes::<nessa_contract_sessions::methods::ReplyStylesGet>(params)
            }
            ProductMethod::ReplyStylesSet => {
                decodes::<nessa_contract_sessions::methods::ReplyStylesSet>(params)
            }
            ProductMethod::StepAgentsGet => {
                decodes::<nessa_contract_sessions::methods::StepAgentsGet>(params)
            }
            ProductMethod::StepAgentsSet => {
                decodes::<nessa_contract_sessions::methods::StepAgentsSet>(params)
            }
            ProductMethod::SessionsFollow => {
                decodes::<nessa_contract_sessions::methods::SessionsFollow>(params)
            }
            ProductMethod::SessionsGetEarlier => {
                decodes::<nessa_contract_sessions::methods::SessionsGetEarlier>(params)
            }
            ProductMethod::SessionsGetIdentity => {
                decodes::<nessa_contract_sessions::methods::SessionsGetIdentity>(params)
            }
            ProductMethod::SessionsGetTranscript => {
                decodes::<nessa_contract_sessions::methods::SessionsGetTranscript>(params)
            }
            ProductMethod::SessionsSearchTranscript => {
                decodes::<nessa_contract_sessions::methods::SessionsSearchTranscript>(params)
            }
            ProductMethod::AttachmentsRead => {
                decodes::<nessa_contract_sessions::methods::AttachmentsRead>(params)
            }
            ProductMethod::SessionsGetActiveTurn => {
                decodes::<nessa_contract_sessions::methods::SessionsGetActiveTurn>(params)
            }
            ProductMethod::SessionsSetModel => {
                decodes::<nessa_contract_sessions::methods::SessionsSetModel>(params)
            }
            ProductMethod::SessionsSetAgent => {
                decodes::<nessa_contract_sessions::methods::SessionsSetAgent>(params)
            }
            ProductMethod::SessionsStartFresh => {
                decodes::<nessa_contract_sessions::methods::SessionsStartFresh>(params)
            }
            ProductMethod::SessionsFork => {
                decodes::<nessa_contract_sessions::methods::SessionsFork>(params)
            }
            ProductMethod::SessionsGetWebhookCursor => {
                decodes::<nessa_contract_sessions::methods::SessionsGetWebhookCursor>(params)
            }
            ProductMethod::SessionsResetWebhookCursor => {
                decodes::<nessa_contract_sessions::methods::SessionsResetWebhookCursor>(params)
            }
            ProductMethod::SessionsResetSandbox => {
                decodes::<nessa_contract_sessions::methods::SessionsResetSandbox>(params)
            }
            ProductMethod::VoiceGetStatus => {
                decodes::<nessa_contract_sessions::methods::VoiceGetStatus>(params)
            }
            ProductMethod::VoiceSetKey => {
                decodes::<nessa_contract_sessions::methods::VoiceSetKey>(params)
            }
            ProductMethod::VoiceDeleteKey => {
                decodes::<nessa_contract_sessions::methods::VoiceDeleteKey>(params)
            }
            ProductMethod::VoiceStartCall => {
                decodes::<nessa_contract_sessions::methods::VoiceStartCall>(params)
            }
            ProductMethod::VoiceCallTool => {
                decodes::<nessa_contract_sessions::methods::VoiceCallTool>(params)
            }
            ProductMethod::VoiceRenewCall => {
                decodes::<nessa_contract_sessions::methods::VoiceRenewCall>(params)
            }
            ProductMethod::VoiceEndCall => {
                decodes::<nessa_contract_sessions::methods::VoiceEndCall>(params)
            }
            ProductMethod::ChangesList => {
                decodes::<nessa_contract_sessions::methods::ChangesList>(params)
            }
            ProductMethod::ChangesReadFile => {
                decodes::<nessa_contract_sessions::methods::ChangesReadFile>(params)
            }
            ProductMethod::ChangesGetGuide => {
                decodes::<nessa_contract_sessions::methods::ChangesGetGuide>(params)
            }
            ProductMethod::PullGuidesGet => {
                decodes::<nessa_contract_sessions::methods::PullGuidesGet>(params)
            }
            ProductMethod::ChangesSetGuide => {
                decodes::<nessa_contract_sessions::methods::ChangesSetGuide>(params)
            }
            ProductMethod::ProjectFilesList => {
                decodes::<nessa_contract_sessions::methods::ProjectFilesList>(params)
            }
            ProductMethod::ProjectFilesSearch => {
                decodes::<nessa_contract_sessions::methods::ProjectFilesSearch>(params)
            }
            ProductMethod::ProjectFilesRead => {
                decodes::<nessa_contract_sessions::methods::ProjectFilesRead>(params)
            }
            ProductMethod::ProjectFilesGetBranch => {
                decodes::<nessa_contract_sessions::methods::ProjectFilesGetBranch>(params)
            }
            ProductMethod::ProjectsListBranches => {
                decodes::<nessa_contract_sessions::methods::ProjectsListBranches>(params)
            }
            ProductMethod::SessionsSetProfile => {
                decodes::<nessa_contract_sessions::methods::SessionsSetProfile>(params)
            }
            ProductMethod::IssueProvidersCloseIssue => {
                decodes::<nessa_contract_work::methods::IssueProvidersCloseIssue>(params)
            }
            ProductMethod::IssueProvidersCheck => {
                decodes::<nessa_contract_work::methods::IssueProvidersCheck>(params)
            }
            ProductMethod::ArtifactsRead => {
                decodes::<nessa_contract_work::methods::ArtifactsRead>(params)
            }
            ProductMethod::ArtifactsGet => {
                decodes::<nessa_contract_work::methods::ArtifactsGet>(params)
            }
            ProductMethod::ArtifactsListVersions => {
                decodes::<nessa_contract_work::methods::ArtifactsListVersions>(params)
            }
            ProductMethod::ArtifactsList => {
                decodes::<nessa_contract_work::methods::ArtifactsList>(params)
            }
            ProductMethod::ArtifactsMarkOpened => {
                decodes::<nessa_contract_work::methods::ArtifactsMarkOpened>(params)
            }
            ProductMethod::ArtifactsAddVersion => {
                decodes::<nessa_contract_work::methods::ArtifactsAddVersion>(params)
            }
            ProductMethod::ArtifactsCreate => {
                decodes::<nessa_contract_work::methods::ArtifactsCreate>(params)
            }
            ProductMethod::RecordsList => {
                decodes::<nessa_contract_work::methods::RecordsList>(params)
            }
            ProductMethod::RecordsFollow => {
                decodes::<nessa_contract_work::methods::RecordsFollow>(params)
            }
            ProductMethod::RecordsGet => {
                decodes::<nessa_contract_work::methods::RecordsGet>(params)
            }
            ProductMethod::RecordsSet => {
                decodes::<nessa_contract_work::methods::RecordsSet>(params)
            }
            ProductMethod::RecordsDelete => {
                decodes::<nessa_contract_work::methods::RecordsDelete>(params)
            }
            ProductMethod::ArtifactsListComments => {
                decodes::<nessa_contract_work::methods::ArtifactsListComments>(params)
            }
            ProductMethod::ArtifactsListReplies => {
                decodes::<nessa_contract_work::methods::ArtifactsListReplies>(params)
            }
            ProductMethod::ArtifactsAddComment => {
                decodes::<nessa_contract_work::methods::ArtifactsAddComment>(params)
            }
            ProductMethod::ArtifactsAddReply => {
                decodes::<nessa_contract_work::methods::ArtifactsAddReply>(params)
            }
            ProductMethod::ArtifactsResolveComment => {
                decodes::<nessa_contract_work::methods::ArtifactsResolveComment>(params)
            }
            ProductMethod::McpAppsCallTool => {
                decodes::<nessa_contract_work::methods::McpAppsCallTool>(params)
            }
            ProductMethod::McpAppsGetResource => {
                decodes::<nessa_contract_work::methods::McpAppsGetResource>(params)
            }
            ProductMethod::McpAppsRelease => {
                decodes::<nessa_contract_work::methods::McpAppsRelease>(params)
            }
            ProductMethod::McpAppsSendMessage => {
                decodes::<nessa_contract_work::methods::McpAppsSendMessage>(params)
            }
            ProductMethod::McpAppsSetModelContext => {
                decodes::<nessa_contract_work::methods::McpAppsSetModelContext>(params)
            }
            ProductMethod::McpServersList => {
                decodes::<nessa_contract_work::methods::McpServersList>(params)
            }
            ProductMethod::McpServersSave => {
                decodes::<nessa_contract_work::methods::McpServersSave>(params)
            }
            ProductMethod::McpServersDelete => {
                decodes::<nessa_contract_work::methods::McpServersDelete>(params)
            }
            ProductMethod::McpServersCheck => {
                decodes::<nessa_contract_work::methods::McpServersCheck>(params)
            }
            ProductMethod::McpServersAuthorize => {
                decodes::<nessa_contract_work::methods::McpServersAuthorize>(params)
            }
            ProductMethod::McpServersRevoke => {
                decodes::<nessa_contract_work::methods::McpServersRevoke>(params)
            }
            ProductMethod::PluginsListTrusted => {
                decodes::<nessa_contract_work::methods::PluginsListTrusted>(params)
            }
            ProductMethod::PluginsRevokeTrust => {
                decodes::<nessa_contract_work::methods::PluginsRevokeTrust>(params)
            }
            ProductMethod::PluginsCreateStarter => {
                decodes::<nessa_contract_work::methods::PluginsCreateStarter>(params)
            }
            ProductMethod::PluginsReview => {
                decodes::<nessa_contract_work::methods::PluginsReview>(params)
            }
            ProductMethod::PluginsInstall => {
                decodes::<nessa_contract_work::methods::PluginsInstall>(params)
            }
            ProductMethod::PluginsUpdate => {
                decodes::<nessa_contract_work::methods::PluginsUpdate>(params)
            }
            ProductMethod::PluginsList => {
                decodes::<nessa_contract_work::methods::PluginsList>(params)
            }
            ProductMethod::PluginsGetPackage => {
                decodes::<nessa_contract_work::methods::PluginsGetPackage>(params)
            }
            ProductMethod::PluginsListCatalog => {
                decodes::<nessa_contract_work::methods::PluginsListCatalog>(params)
            }
            ProductMethod::PluginsGetCatalogPackage => {
                decodes::<nessa_contract_work::methods::PluginsGetCatalogPackage>(params)
            }
            ProductMethod::PluginsUninstall => {
                decodes::<nessa_contract_work::methods::PluginsUninstall>(params)
            }
            ProductMethod::PluginsSetVersionApproved => {
                decodes::<nessa_contract_work::methods::PluginsSetVersionApproved>(params)
            }
            ProductMethod::PluginsSetSourceBlocked => {
                decodes::<nessa_contract_work::methods::PluginsSetSourceBlocked>(params)
            }
            ProductMethod::PluginsSetPinned => {
                decodes::<nessa_contract_work::methods::PluginsSetPinned>(params)
            }
            ProductMethod::PluginsGetPermissions => {
                decodes::<nessa_contract_work::methods::PluginsGetPermissions>(params)
            }
            ProductMethod::PluginsSetPermission => {
                decodes::<nessa_contract_work::methods::PluginsSetPermission>(params)
            }
            ProductMethod::PluginsIssueCredential => {
                decodes::<nessa_contract_work::methods::PluginsIssueCredential>(params)
            }
            ProductMethod::PluginsRevokeCredentials => {
                decodes::<nessa_contract_work::methods::PluginsRevokeCredentials>(params)
            }
            ProductMethod::PluginsStopSessions => {
                decodes::<nessa_contract_work::methods::PluginsStopSessions>(params)
            }
            ProductMethod::PluginsBeginTransfer => {
                decodes::<nessa_contract_work::methods::PluginsBeginTransfer>(params)
            }
            ProductMethod::PluginsWriteTransfer => {
                decodes::<nessa_contract_work::methods::PluginsWriteTransfer>(params)
            }
            ProductMethod::PluginsReadTransfer => {
                decodes::<nessa_contract_work::methods::PluginsReadTransfer>(params)
            }
            ProductMethod::GithubSetLiveEvents => {
                decodes::<nessa_contract_work::methods::GithubSetLiveEvents>(params)
            }
            ProductMethod::GithubGetStatus => {
                decodes::<nessa_contract_work::methods::GithubGetStatus>(params)
            }
            ProductMethod::GithubConnect => {
                decodes::<nessa_contract_work::methods::GithubConnect>(params)
            }
            ProductMethod::GithubCancelConnect => {
                decodes::<nessa_contract_work::methods::GithubCancelConnect>(params)
            }
            ProductMethod::GithubDisconnect => {
                decodes::<nessa_contract_work::methods::GithubDisconnect>(params)
            }
            ProductMethod::GithubListRepositories => {
                decodes::<nessa_contract_work::methods::GithubListRepositories>(params)
            }
            ProductMethod::GithubGetFeed => {
                decodes::<nessa_contract_work::methods::GithubGetFeed>(params)
            }
            ProductMethod::GithubListIssues => {
                decodes::<nessa_contract_work::methods::GithubListIssues>(params)
            }
            ProductMethod::GithubGetDescription => {
                decodes::<nessa_contract_work::methods::GithubGetDescription>(params)
            }
            ProductMethod::GithubGetPull => {
                decodes::<nessa_contract_work::methods::GithubGetPull>(params)
            }
            ProductMethod::GithubListPullFiles => {
                decodes::<nessa_contract_work::methods::GithubListPullFiles>(params)
            }
            ProductMethod::GithubMergePull => {
                decodes::<nessa_contract_work::methods::GithubMergePull>(params)
            }
            ProductMethod::GithubCreateIssue => {
                decodes::<nessa_contract_work::methods::GithubCreateIssue>(params)
            }
            ProductMethod::GithubListComments => {
                decodes::<nessa_contract_work::methods::GithubListComments>(params)
            }
            ProductMethod::GithubAddComment => {
                decodes::<nessa_contract_work::methods::GithubAddComment>(params)
            }
            ProductMethod::GithubAddReaction => {
                decodes::<nessa_contract_work::methods::GithubAddReaction>(params)
            }
            ProductMethod::GithubRemoveReaction => {
                decodes::<nessa_contract_work::methods::GithubRemoveReaction>(params)
            }
            ProductMethod::IssuesCreate => {
                decodes::<nessa_contract_work::methods::IssuesCreate>(params)
            }
            ProductMethod::IssuesList => {
                decodes::<nessa_contract_work::methods::IssuesList>(params)
            }
            ProductMethod::IssuesGet => decodes::<nessa_contract_work::methods::IssuesGet>(params),
            ProductMethod::IssuesOpenSlot => {
                decodes::<nessa_contract_work::methods::IssuesOpenSlot>(params)
            }
            ProductMethod::IssuesCallSlot => {
                decodes::<nessa_contract_work::methods::IssuesCallSlot>(params)
            }
            ProductMethod::IssuesCloseSlot => {
                decodes::<nessa_contract_work::methods::IssuesCloseSlot>(params)
            }
            ProductMethod::IssuesGetText => {
                decodes::<nessa_contract_work::methods::IssuesGetText>(params)
            }
            ProductMethod::IssuesUpdate => {
                decodes::<nessa_contract_work::methods::IssuesUpdate>(params)
            }
            ProductMethod::IssuesSetStatus => {
                decodes::<nessa_contract_work::methods::IssuesSetStatus>(params)
            }
            ProductMethod::IssuesSetLead => {
                decodes::<nessa_contract_work::methods::IssuesSetLead>(params)
            }
            ProductMethod::IssuesSetHelper => {
                decodes::<nessa_contract_work::methods::IssuesSetHelper>(params)
            }
            ProductMethod::IssuesAddComment => {
                decodes::<nessa_contract_work::methods::IssuesAddComment>(params)
            }
            ProductMethod::IssuesSetExternalLink => {
                decodes::<nessa_contract_work::methods::IssuesSetExternalLink>(params)
            }
            ProductMethod::IssuesGetSource => {
                decodes::<nessa_contract_work::methods::IssuesGetSource>(params)
            }
            ProductMethod::IssuesSetSource => {
                decodes::<nessa_contract_work::methods::IssuesSetSource>(params)
            }
            ProductMethod::IssuesSyncSource => {
                decodes::<nessa_contract_work::methods::IssuesSyncSource>(params)
            }
            ProductMethod::IssuesGetGithub => {
                decodes::<nessa_contract_work::methods::IssuesGetGithub>(params)
            }
            ProductMethod::IssuesFollow => {
                decodes::<nessa_contract_work::methods::IssuesFollow>(params)
            }
            ProductMethod::IssuesListChildren => {
                decodes::<nessa_contract_work::methods::IssuesListChildren>(params)
            }
            ProductMethod::ArtifactsCreateBlank => {
                decodes::<nessa_contract_work::methods::ArtifactsCreateBlank>(params)
            }
            ProductMethod::ArtifactsRename => {
                decodes::<nessa_contract_work::methods::ArtifactsRename>(params)
            }
            ProductMethod::ArtifactsMove => {
                decodes::<nessa_contract_work::methods::ArtifactsMove>(params)
            }
            ProductMethod::ArtifactsDelete => {
                decodes::<nessa_contract_work::methods::ArtifactsDelete>(params)
            }
            ProductMethod::ArtifactsListSessions => {
                decodes::<nessa_contract_work::methods::ArtifactsListSessions>(params)
            }
            ProductMethod::ArtifactsLinkSession => {
                decodes::<nessa_contract_work::methods::ArtifactsLinkSession>(params)
            }
            ProductMethod::ArtifactsUnlinkSession => {
                decodes::<nessa_contract_work::methods::ArtifactsUnlinkSession>(params)
            }
            ProductMethod::ArtifactsFollow => {
                decodes::<nessa_contract_work::methods::ArtifactsFollow>(params)
            }
            ProductMethod::FoldersList => {
                decodes::<nessa_contract_work::methods::FoldersList>(params)
            }
            ProductMethod::FoldersCreate => {
                decodes::<nessa_contract_work::methods::FoldersCreate>(params)
            }
            ProductMethod::FoldersRename => {
                decodes::<nessa_contract_work::methods::FoldersRename>(params)
            }
            ProductMethod::FoldersMove => {
                decodes::<nessa_contract_work::methods::FoldersMove>(params)
            }
            ProductMethod::FoldersDelete => {
                decodes::<nessa_contract_work::methods::FoldersDelete>(params)
            }
            ProductMethod::WorkflowsList => {
                decodes::<nessa_contract_work::methods::WorkflowsList>(params)
            }
            ProductMethod::WorkflowsFollowList => {
                decodes::<nessa_contract_work::methods::WorkflowsFollowList>(params)
            }
            ProductMethod::WorkflowsGet => {
                decodes::<nessa_contract_work::methods::WorkflowsGet>(params)
            }
            ProductMethod::WorkflowsSave => {
                decodes::<nessa_contract_work::methods::WorkflowsSave>(params)
            }
            ProductMethod::WorkflowsDelete => {
                decodes::<nessa_contract_work::methods::WorkflowsDelete>(params)
            }
            ProductMethod::WorkflowsRunScript => {
                decodes::<nessa_contract_work::methods::WorkflowsRunScript>(params)
            }
            ProductMethod::WorkflowRunsList => {
                decodes::<nessa_contract_work::methods::WorkflowRunsList>(params)
            }
            ProductMethod::WorkflowRunsFollowList => {
                decodes::<nessa_contract_work::methods::WorkflowRunsFollowList>(params)
            }
            ProductMethod::WorkflowRunsGet => {
                decodes::<nessa_contract_work::methods::WorkflowRunsGet>(params)
            }
            ProductMethod::WorkflowRunsFollowView => {
                decodes::<nessa_contract_work::methods::WorkflowRunsFollowView>(params)
            }
            ProductMethod::WorkflowRunsGetStep => {
                decodes::<nessa_contract_work::methods::WorkflowRunsGetStep>(params)
            }
            ProductMethod::WorkflowRunsStart => {
                decodes::<nessa_contract_work::methods::WorkflowRunsStart>(params)
            }
            ProductMethod::WorkflowRunsAnswer => {
                decodes::<nessa_contract_work::methods::WorkflowRunsAnswer>(params)
            }
            ProductMethod::WorkflowRunsStop => {
                decodes::<nessa_contract_work::methods::WorkflowRunsStop>(params)
            }
            ProductMethod::WorkflowRunsRetry => {
                decodes::<nessa_contract_work::methods::WorkflowRunsRetry>(params)
            }
            ProductMethod::CloudGetStatus => {
                decodes::<nessa_contract_cloud::methods::CloudGetStatus>(params)
            }
            ProductMethod::CloudSignIn => {
                decodes::<nessa_contract_cloud::methods::CloudSignIn>(params)
            }
            ProductMethod::CloudCancelSignIn => {
                decodes::<nessa_contract_cloud::methods::CloudCancelSignIn>(params)
            }
            ProductMethod::CloudDisconnect => {
                decodes::<nessa_contract_cloud::methods::CloudDisconnect>(params)
            }
            ProductMethod::WebhooksList => {
                decodes::<nessa_contract_cloud::methods::WebhooksList>(params)
            }
            ProductMethod::WebhooksCreate => {
                decodes::<nessa_contract_cloud::methods::WebhooksCreate>(params)
            }
            ProductMethod::WebhooksSetSigningSecret => {
                decodes::<nessa_contract_cloud::methods::WebhooksSetSigningSecret>(params)
            }
            ProductMethod::WebhooksRevoke => {
                decodes::<nessa_contract_cloud::methods::WebhooksRevoke>(params)
            }
            ProductMethod::WebhooksListDeadLetters => {
                decodes::<nessa_contract_cloud::methods::WebhooksListDeadLetters>(params)
            }
            ProductMethod::WebhooksRemoveDeadLetter => {
                decodes::<nessa_contract_cloud::methods::WebhooksRemoveDeadLetter>(params)
            }
            ProductMethod::DocsJoin => decodes::<nessa_contract_cloud::methods::DocsJoin>(params),
            ProductMethod::DocsKeep => decodes::<nessa_contract_cloud::methods::DocsKeep>(params),
            ProductMethod::DocsGetPersonKey => {
                decodes::<nessa_contract_cloud::methods::DocsGetPersonKey>(params)
            }
            ProductMethod::DocsGetPart => {
                decodes::<nessa_contract_cloud::methods::DocsGetPart>(params)
            }
            ProductMethod::DocsChange => {
                decodes::<nessa_contract_cloud::methods::DocsChange>(params)
            }
            ProductMethod::DocsSetPresence => {
                decodes::<nessa_contract_cloud::methods::DocsSetPresence>(params)
            }
            ProductMethod::DocsSaveVersion => {
                decodes::<nessa_contract_cloud::methods::DocsSaveVersion>(params)
            }
            ProductMethod::DocsLeave => decodes::<nessa_contract_cloud::methods::DocsLeave>(params),
            ProductMethod::PagesList => decodes::<nessa_contract_cloud::methods::PagesList>(params),
            ProductMethod::PagesFindByArtifact => {
                decodes::<nessa_contract_cloud::methods::PagesFindByArtifact>(params)
            }
            ProductMethod::PagesGet => decodes::<nessa_contract_cloud::methods::PagesGet>(params),
            ProductMethod::PagesListReleases => {
                decodes::<nessa_contract_cloud::methods::PagesListReleases>(params)
            }
            ProductMethod::PagesListSaves => {
                decodes::<nessa_contract_cloud::methods::PagesListSaves>(params)
            }
            ProductMethod::PagesListVisits => {
                decodes::<nessa_contract_cloud::methods::PagesListVisits>(params)
            }
            ProductMethod::PagesPublish => {
                decodes::<nessa_contract_cloud::methods::PagesPublish>(params)
            }
            ProductMethod::PagesRestoreRelease => {
                decodes::<nessa_contract_cloud::methods::PagesRestoreRelease>(params)
            }
            ProductMethod::PagesRestoreSave => {
                decodes::<nessa_contract_cloud::methods::PagesRestoreSave>(params)
            }
            ProductMethod::PagesSetAccess => {
                decodes::<nessa_contract_cloud::methods::PagesSetAccess>(params)
            }
            ProductMethod::PagesReplaceLink => {
                decodes::<nessa_contract_cloud::methods::PagesReplaceLink>(params)
            }
            ProductMethod::PagesSetOptions => {
                decodes::<nessa_contract_cloud::methods::PagesSetOptions>(params)
            }
            ProductMethod::PagesSetLive => {
                decodes::<nessa_contract_cloud::methods::PagesSetLive>(params)
            }
            ProductMethod::PagesSetServerUnlock => {
                decodes::<nessa_contract_cloud::methods::PagesSetServerUnlock>(params)
            }
            ProductMethod::PagesUnpublish => {
                decodes::<nessa_contract_cloud::methods::PagesUnpublish>(params)
            }
            ProductMethod::PagesDelete => {
                decodes::<nessa_contract_cloud::methods::PagesDelete>(params)
            }
            ProductMethod::PagesInvite => {
                decodes::<nessa_contract_cloud::methods::PagesInvite>(params)
            }
            ProductMethod::PagesSetRole => {
                decodes::<nessa_contract_cloud::methods::PagesSetRole>(params)
            }
            ProductMethod::PagesRemovePerson => {
                decodes::<nessa_contract_cloud::methods::PagesRemovePerson>(params)
            }
            ProductMethod::PagesPublishDraft => {
                decodes::<nessa_contract_cloud::methods::PagesPublishDraft>(params)
            }
            ProductMethod::PagesCloseDraft => {
                decodes::<nessa_contract_cloud::methods::PagesCloseDraft>(params)
            }
            ProductMethod::PagesListPeople => {
                decodes::<nessa_contract_cloud::methods::PagesListPeople>(params)
            }
            ProductMethod::PagesCopy => decodes::<nessa_contract_cloud::methods::PagesCopy>(params),
            ProductMethod::PagesCreateArtifact => {
                decodes::<nessa_contract_cloud::methods::PagesCreateArtifact>(params)
            }
            ProductMethod::PagesGetStanding => {
                decodes::<nessa_contract_cloud::methods::PagesGetStanding>(params)
            }
            ProductMethod::CopiesGetStatus => {
                decodes::<nessa_contract_cloud::methods::CopiesGetStatus>(params)
            }
            ProductMethod::CopiesSet => decodes::<nessa_contract_cloud::methods::CopiesSet>(params),
            ProductMethod::CopiesSetArtifact => {
                decodes::<nessa_contract_cloud::methods::CopiesSetArtifact>(params)
            }
            ProductMethod::CopiesListComputers => {
                decodes::<nessa_contract_cloud::methods::CopiesListComputers>(params)
            }
            ProductMethod::CopiesList => {
                decodes::<nessa_contract_cloud::methods::CopiesList>(params)
            }
            ProductMethod::CopiesFind => {
                decodes::<nessa_contract_cloud::methods::CopiesFind>(params)
            }
            ProductMethod::CopiesRead => {
                decodes::<nessa_contract_cloud::methods::CopiesRead>(params)
            }
            ProductMethod::AccountKeyGetStatus => {
                decodes::<nessa_contract_cloud::methods::AccountKeyGetStatus>(params)
            }
            ProductMethod::AccountKeyCreate => {
                decodes::<nessa_contract_cloud::methods::AccountKeyCreate>(params)
            }
            ProductMethod::AccountKeyRequestApproval => {
                decodes::<nessa_contract_cloud::methods::AccountKeyRequestApproval>(params)
            }
            ProductMethod::AccountKeyConfirmRequest => {
                decodes::<nessa_contract_cloud::methods::AccountKeyConfirmRequest>(params)
            }
            ProductMethod::AccountKeyCancelRequest => {
                decodes::<nessa_contract_cloud::methods::AccountKeyCancelRequest>(params)
            }
            ProductMethod::AccountKeyListApprovals => {
                decodes::<nessa_contract_cloud::methods::AccountKeyListApprovals>(params)
            }
            ProductMethod::AccountKeyApprove => {
                decodes::<nessa_contract_cloud::methods::AccountKeyApprove>(params)
            }
            ProductMethod::AccountKeyDeny => {
                decodes::<nessa_contract_cloud::methods::AccountKeyDeny>(params)
            }
            ProductMethod::AccountKeyRecover => {
                decodes::<nessa_contract_cloud::methods::AccountKeyRecover>(params)
            }
            ProductMethod::AccountKeyRecoverWithNessa => {
                decodes::<nessa_contract_cloud::methods::AccountKeyRecoverWithNessa>(params)
            }
            ProductMethod::AccountKeyListDevices => {
                decodes::<nessa_contract_cloud::methods::AccountKeyListDevices>(params)
            }
            ProductMethod::AccountKeyRemoveDevice => {
                decodes::<nessa_contract_cloud::methods::AccountKeyRemoveDevice>(params)
            }
            ProductMethod::AccountKeySignOutDevice => {
                decodes::<nessa_contract_cloud::methods::AccountKeySignOutDevice>(params)
            }
            ProductMethod::AccountKeyReplaceCode => {
                decodes::<nessa_contract_cloud::methods::AccountKeyReplaceCode>(params)
            }
            ProductMethod::AccountKeyAcceptReplaced => {
                decodes::<nessa_contract_cloud::methods::AccountKeyAcceptReplaced>(params)
            }
            ProductMethod::AccountKeyStartOver => {
                decodes::<nessa_contract_cloud::methods::AccountKeyStartOver>(params)
            }
            ProductMethod::AccountKeySetServerAccess => {
                decodes::<nessa_contract_cloud::methods::AccountKeySetServerAccess>(params)
            }
            ProductMethod::AccountKeySetNessaHelp => {
                decodes::<nessa_contract_cloud::methods::AccountKeySetNessaHelp>(params)
            }
            ProductMethod::AccountKeyListUnlocks => {
                decodes::<nessa_contract_cloud::methods::AccountKeyListUnlocks>(params)
            }
            ProductMethod::CloudGetUsage => {
                decodes::<nessa_contract_cloud::methods::CloudGetUsage>(params)
            }
            ProductMethod::ConnectionAuthenticate => {
                decodes::<nessa_contract_desk::methods::ConnectionAuthenticate>(params)
            }
            ProductMethod::ConnectionGet => {
                decodes::<nessa_contract_desk::methods::ConnectionGet>(params)
            }
            ProductMethod::ConnectionRefresh => {
                decodes::<nessa_contract_desk::methods::ConnectionRefresh>(params)
            }
            ProductMethod::GatewayGetHealth => {
                decodes::<nessa_contract_desk::methods::GatewayGetHealth>(params)
            }
            ProductMethod::GatewayGetReach => {
                decodes::<nessa_contract_desk::methods::GatewayGetReach>(params)
            }
            ProductMethod::GatewayGetActivity => {
                decodes::<nessa_contract_desk::methods::GatewayGetActivity>(params)
            }
            ProductMethod::GatewayDrain => {
                decodes::<nessa_contract_desk::methods::GatewayDrain>(params)
            }
            ProductMethod::GatewayReopen => {
                decodes::<nessa_contract_desk::methods::GatewayReopen>(params)
            }
            ProductMethod::WindowOpenTab => {
                decodes::<nessa_contract_desk::methods::WindowOpenTab>(params)
            }
            ProductMethod::WindowShow => {
                decodes::<nessa_contract_desk::methods::WindowShow>(params)
            }
            ProductMethod::FollowsStop => {
                decodes::<nessa_contract_desk::methods::FollowsStop>(params)
            }
            ProductMethod::GatewaySetAutoContinue => {
                decodes::<nessa_contract_desk::methods::GatewaySetAutoContinue>(params)
            }
            ProductMethod::WindowPublish => {
                decodes::<nessa_contract_desk::methods::WindowPublish>(params)
            }
            ProductMethod::WindowAnswer => {
                decodes::<nessa_contract_desk::methods::WindowAnswer>(params)
            }
            ProductMethod::WindowGet => decodes::<nessa_contract_desk::methods::WindowGet>(params),
            ProductMethod::WindowArrange => {
                decodes::<nessa_contract_desk::methods::WindowArrange>(params)
            }
            ProductMethod::WindowClosePane => {
                decodes::<nessa_contract_desk::methods::WindowClosePane>(params)
            }
            ProductMethod::PreviewsOpen => {
                decodes::<nessa_contract_desk::methods::PreviewsOpen>(params)
            }
            ProductMethod::TerminalsOpen => {
                decodes::<nessa_contract_desk::methods::TerminalsOpen>(params)
            }
            ProductMethod::TerminalsList => {
                decodes::<nessa_contract_desk::methods::TerminalsList>(params)
            }
            ProductMethod::TerminalsAttach => {
                decodes::<nessa_contract_desk::methods::TerminalsAttach>(params)
            }
            ProductMethod::TerminalsFocus => {
                decodes::<nessa_contract_desk::methods::TerminalsFocus>(params)
            }
            ProductMethod::TerminalsFit => {
                decodes::<nessa_contract_desk::methods::TerminalsFit>(params)
            }
            ProductMethod::TerminalsDetach => {
                decodes::<nessa_contract_desk::methods::TerminalsDetach>(params)
            }
            ProductMethod::TerminalsWrite => {
                decodes::<nessa_contract_desk::methods::TerminalsWrite>(params)
            }
            ProductMethod::TerminalsGetHistory => {
                decodes::<nessa_contract_desk::methods::TerminalsGetHistory>(params)
            }
            ProductMethod::TerminalsGetText => {
                decodes::<nessa_contract_desk::methods::TerminalsGetText>(params)
            }
            ProductMethod::TerminalsClose => {
                decodes::<nessa_contract_desk::methods::TerminalsClose>(params)
            }
            ProductMethod::TerminalsRename => {
                decodes::<nessa_contract_desk::methods::TerminalsRename>(params)
            }
            ProductMethod::TerminalsGetResumeSettings => {
                decodes::<nessa_contract_desk::methods::TerminalsGetResumeSettings>(params)
            }
            ProductMethod::TerminalsSetResumeSettings => {
                decodes::<nessa_contract_desk::methods::TerminalsSetResumeSettings>(params)
            }
            ProductMethod::TerminalsDeleteSaved => {
                decodes::<nessa_contract_desk::methods::TerminalsDeleteSaved>(params)
            }
            ProductMethod::LocalPagesRequest => {
                decodes::<nessa_contract_desk::methods::LocalPagesRequest>(params)
            }
            ProductMethod::LocalPagesRead => {
                decodes::<nessa_contract_desk::methods::LocalPagesRead>(params)
            }
            ProductMethod::WindowPublishBrowserPages => {
                decodes::<nessa_contract_desk::methods::WindowPublishBrowserPages>(params)
            }
            ProductMethod::BrowserPagesList => {
                decodes::<nessa_contract_desk::methods::BrowserPagesList>(params)
            }
            ProductMethod::BookmarksList => {
                decodes::<nessa_contract_desk::methods::BookmarksList>(params)
            }
            ProductMethod::BookmarksFollow => {
                decodes::<nessa_contract_desk::methods::BookmarksFollow>(params)
            }
            ProductMethod::BookmarksChange => {
                decodes::<nessa_contract_desk::methods::BookmarksChange>(params)
            }
        }
    }
}

const fn within<M: Method>() -> TimeLimit {
    M::ANSWERED_WITHIN
}

#[cfg(test)]
fn decodes<M: Method>(params: serde_json::Value) -> bool {
    serde_json::from_value::<M::Params>(params).is_ok()
}
