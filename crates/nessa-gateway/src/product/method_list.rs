use nessa_product_values::{Method, ProductLane, TimeLimit};

pub const PRODUCT_READY_METHODS: &[&str] = &[
    "auth.session",
    "session.refresh",
    "server.health",
    "server.reach",
    "providers.closeIssue",
    "providers.probe",
    "server.activity",
    "server.drain",
    "server.reopen",
    "credential.issue",
    "credential.issueWindow",
    "credential.list",
    "credential.revoke",
    "group.list",
    "group.members",
    "group.create",
    "person.rename",
    "person.membership",
    "person.invite",
    "person.invites",
    "person.withdrawInvite",
    "person.remove",
    "person.restore",
    "person.setRole",
    "group.rename",
    "group.move",
    "group.delete",
    "group.addMember",
    "group.removeMember",
    "browser.loginCode",
    "conversation.create",
    "conversation.read",
    "conversation.recordsHead",
    "conversation.recordsPage",
    "conversation.list",
    "conversation.observe",
    "conversation.send",
    "conversation.steer",
    "conversation.remove",
    "conversation.stop",
    "conversation.receipt",
    "conversation.message",
    "conversation.messageStatus",
    "conversation.answer",
    "conversation.permissionReview",
    "conversation.questionReview",
    "conversation.answerQuestion",
    "conversation.cancel",
    "conversation.close",
    "conversation.archive",
    "conversation.unarchive",
    "conversation.rename",
    "conversation.decisions",
    "conversation.pauseAutoPick",
    "decision.explain",
    "decision.log",
    "decision.overview",
    "decision.helperSettings",
    "decision.setHelper",
    "decision.helperQueue",
    "decision.showAnyway",
    "decision.forgetNote",
    "project.rules",
    "rule.change",
    "conversation.delete",
    "conversation.reorder",
    "artifact.read",
    "artifact.get",
    "artifact.versions",
    "artifact.library",
    "artifact.opened",
    "artifact.revise",
    "artifact.save",
    "tab.open",
    "record.list",
    "record.read",
    "record.write",
    "record.delete",
    "reference.open",
    "artifact.comments",
    "artifact.replies",
    "artifact.comment",
    "artifact.reply",
    "artifact.resolve",
    "attachment.begin",
    "attachment.write",
    "agentAccount.list",
    "agentAccount.add",
    "agentAccount.rename",
    "agentAccount.setDefault",
    "agentAccount.setKey",
    "agentAccount.remove",
    "agentAccount.signInCommand",
    "awayKey.list",
    "awayKey.save",
    "awayKey.forget",
    "awayKey.lend",
    "agents.list",
    "agents.describe",
    "agents.applyLaunchSources",
    "agents.setLaunchSource",
    "agents.setNativeHooks",
    "agents.follow",
    "follows.stop",
    "agents.runtimeStatus",
    "agents.recheckRuntimes",
    "agents.setExecutablePath",
    "agents.setEnabled",
    "conversation.setApprovalMode",
    "conversation.setUsageLimitAutoContinue",
    "conversation.catalogueHead",
    "conversation.catalogueManifest",
    "conversation.catalogueResolve",
    "mcp.callTool",
    "mcp.readResource",
    "mcp.releaseApp",
    "mcp.sendMessage",
    "mcp.updateModelContext",
    "mcpServers.list",
    "mcpServers.save",
    "mcpServers.remove",
    "mcpServers.inspect",
    "mcpServers.authorize",
    "mcpServers.revoke",
    "apps.trusted",
    "apps.untrust",
    "apps.starter",
    "apps.review",
    "apps.install",
    "apps.update",
    "apps.installed",
    "apps.read",
    "apps.catalogue",
    "apps.catalogueRead",
    "apps.uninstall",
    "apps.approveVersion",
    "apps.blockSource",
    "apps.setMounted",
    "apps.permissions",
    "apps.setPermission",
    "apps.issueCredential",
    "apps.revokeCredentials",
    "apps.stop",
    "apps.transferBegin",
    "apps.transferWrite",
    "apps.transferRead",
    "phone.endpoint",
    "phone.authorize",
    "phone.status",
    "pairing.create",
    "pairing.pending",
    "pairing.status",
    "pairing.approve",
    "pairing.deny",
    "pairing.cancel",
    "pairing.setLinking",
    "pairing.setTunnel",
    "pairing.tunnel",
    "github.liveEvents",
    "github.status",
    "github.connect",
    "devices.list",
    "github.cancel",
    "github.disconnect",
    "github.repositories",
    "github.feed",
    "github.comments",
    "github.addComment",
    "github.reactComment",
    "github.unreactComment",
    "peer.enroll",
    "peer.list",
    "peer.forget",
    "peer.relay",
    "peer.follow",
    "remote.list",
    "remote.add",
    "remote.remove",
    "remote.credential",
    "grants.follow",
    "conversation.subscribe",
    "conversation.followList",
    "conversation.unsubscribe",
    "conversation.share",
    "conversation.unshare",
    "conversation.shares",
    "directory.share",
    "directory.revoke",
    "directory.grants",
    "conversation.permissionRules",
    "conversation.revokePermissionRule",
    "workspace.publish",
    "workspace.answer",
    "workspace.read",
    "workspace.arrange",
    "workspace.closePane",
    "channel.create",
    "owner.transfer",
    "owner.choices",
    "owner.people",
    "channel.list",
    "channel.setCoordinator",
    "channel.setDefaults",
    "channel.setHome",
    "channel.folderPack",
    "channel.folderRead",
    "channel.icon",
    "channel.folderSeed",
    "replyStyle.read",
    "replyStyle.set",
    "conversation.subscribeEvents",
    "conversation.readEarlier",
    "conversation.whoami",
    "conversation.readTranscript",
    "conversation.searchTranscript",
    "conversation.readAttachment",
    "conversation.peek",
    "conversation.setModel",
    "conversation.switchAgent",
    "conversation.startFresh",
    "conversation.fork",
    "vault.status",
    "vault.setup",
    "vault.unlock",
    "vault.changePassphrase",
    "vault.makeRecoveryCode",
    "vault.confirmRecoveryCode",
    "vault.unlockWithRecoveryCode",
    "vault.lock",
    "boat.status",
    "boat.save",
    "boat.signIn",
    "boat.cancelSignIn",
    "boat.disconnect",
    "agent37.status",
    "agent37.save",
    "agent37.disconnect",
    "cloud.read",
    "cloud.choose",
    "preview.open",
    "cloud.aws.profiles",
    "cloud.aws.begin",
    "cloud.aws.read",
    "cloud.aws.plan",
    "cloud.aws.back",
    "cloud.aws.approve",
    "cloud.aws.remove",
    "cloud.aws.again",
    "cloud.aws.close",
    "cloud.aws.gateway",
    "cloud.boxes.list",
    "cloud.boxes.create",
    "cloud.boxes.ensure",
    "cloud.boxes.wake",
    "cloud.boxes.sleep",
    "cloud.boxes.rename",
    "cloud.boxes.delete",
    "cloud.boxes.remove",
    "conversation.webhook.cursor",
    "conversation.webhook.reset",
    "conversation.resetSandbox",
    "voice.status",
    "voice.saveKey",
    "voice.forgetKey",
    "voice.startCall",
    "voice.read",
    "voice.renewCall",
    "voice.endCall",
    "terminal.open",
    "terminal.list",
    "terminal.attach",
    "terminal.focus",
    "terminal.fit",
    "terminal.detach",
    "terminal.input",
    "terminal.history",
    "terminal.read",
    "terminal.close",
    "terminal.rename",
    "terminal.resumeSettings",
    "terminal.setResumeSettings",
    "terminal.forgetSaved",
    "issue.create",
    "issue.list",
    "issue.read",
    "issue.slot",
    "issue.slotCall",
    "issue.slotClose",
    "issue.readText",
    "issue.update",
    "issue.setStatus",
    "issue.handOff",
    "issue.setHelper",
    "issue.comment",
    "issue.linkExternal",
    "changes.read",
    "changes.file",
    "changes.guide.read",
    "changes.guide.set",
    "issue.readSource",
    "issue.setSource",
    "issue.sync",
    "issue.readGithub",
    "issue.follow",
    "issue.children",
    "share.grant",
    "share.revoke",
    "share.list",
    "share.received",
    "share.chats",
    "share.candidates",
    "org.keys",
    "org.attestGateway",
    "org.attestSession",
    "share.offer",
    "share.offerRevoke",
    "share.offers",
    "org.link",
    "org.gatewayProof",
    "org.unlink",
    "enterprise.status",
    "enterprise.leave",
    "enterprise.inspectInvite",
    "enterprise.join",
    "enterprise.repin",
    "enterprise.invites",
    "enterprise.prepareAdmin",
    "enterprise.invite",
    "enterprise.withdrawInvite",
    "enterprise.removeOrg",
    "enterprise.setPolicy",
    "enterprise.setIdentity",
    "enterprise.admins.set",
    "enterprise.person.rename",
    "enterprise.person.suspend",
    "enterprise.person.remove",
    "enterprise.person.restore",
    "enterprise.people",
    "org.policy.get",
    "org.policy.set",
    "directory.search",
    "directory.teams",
    "org.linkStatus",
    "guest.refresh",
    "guest.key",
    "guest.dial",
    "guest.hangUp",
    "visitor.statement",
    "budget.list",
    "budget.set",
    "budget.remove",
    "modelUsage.list",
    "usage.summary",
    "modelAccount.get",
    "modelAccount.setKey",
    "modelAccount.clearKey",
    "profile.list",
    "profile.save",
    "profile.remove",
    "profile.attachConnector",
    "profile.detachConnector",
    "connector.list",
    "connector.create",
    "connector.remove",
    "conversation.setProfile",
    "connector.authorize",
    "connector.revoke",
    "githubApp.read",
    "githubApp.register",
    "nessaCloud.status",
    "nessaCloud.signIn",
    "nessaCloud.cancelSignIn",
    "nessaCloud.disconnect",
    "nessaCloudHooks.list",
    "nessaCloudHooks.create",
    "nessaCloudHooks.setSigningSecret",
    "nessaCloudHooks.revoke",
    "nessaCloudHooks.deadLetters",
    "nessaCloudHooks.dismissDeadLetter",
    "artifact.create",
    "artifact.rename",
    "artifact.move",
    "artifact.delete",
    "artifact.chats",
    "artifact.link",
    "artifact.unlink",
    "artifact.follow",
    "folder.list",
    "folder.create",
    "folder.rename",
    "folder.move",
    "folder.delete",
    "doc.join",
    "doc.keep",
    "doc.personKey",
    "doc.part",
    "doc.change",
    "doc.presence",
    "doc.done",
    "doc.leave",
    "page.list",
    "page.find",
    "page.read",
    "page.releases",
    "page.saves",
    "page.visits",
    "page.publish",
    "page.restore",
    "page.restoreSave",
    "page.setAccess",
    "page.replaceLink",
    "page.setOptions",
    "page.setLive",
    "page.setServerUnlock",
    "page.takeDown",
    "page.delete",
    "page.invite",
    "page.setRole",
    "page.removePerson",
    "page.publishDraft",
    "page.closeDraft",
    "page.people",
    "page.copy",
    "page.checkOut",
    "page.standing",
    "copies.status",
    "copies.set",
    "copies.setArtifact",
    "copies.computers",
    "copies.list",
    "copies.find",
    "copies.read",
    "accountKey.status",
    "accountKey.create",
    "accountKey.requestApproval",
    "accountKey.confirmRequest",
    "accountKey.cancelRequest",
    "accountKey.approvals",
    "accountKey.approve",
    "accountKey.deny",
    "accountKey.recover",
    "accountKey.devices",
    "accountKey.removeDevice",
    "accountKey.signOutDevice",
    "accountKey.replaceCode",
    "accountKey.acceptReplaced",
    "accountKey.setServerAccess",
    "accountKey.unlocks",
    "nessaCloud.usage",
    "compute.accounts",
    "compute.connect",
    "compute.disconnect",
    "compute.prices",
    "compute.offers",
    "compute.groups",
    "compute.group",
    "compute.start",
    "compute.stop",
    "compute.addresses",
    "compute.run",
    "compute.startJob",
    "compute.readJob",
    "compute.stopJob",
];

pub fn action_for_method(method: &str) -> Option<&'static str> {
    ProductMethod::parse(method).and_then(ProductMethod::grant)
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ProductMethod {
    SessionAuthenticate,
    AuthSession,
    SessionRefresh,
    ServerHealth,
    ServerReach,
    ProvidersCloseIssue,
    ProvidersProbe,
    ServerActivity,
    ServerDrain,
    ServerReopen,
    CredentialIssue,
    CredentialIssueWindow,
    CredentialList,
    CredentialRevoke,
    GroupList,
    GroupMembers,
    GroupCreate,
    PersonRename,
    PersonMembership,
    PersonInvite,
    PersonInvites,
    PersonWithdrawInvite,
    PersonRemove,
    PersonRestore,
    PersonSetRole,
    GroupRename,
    GroupMove,
    GroupDelete,
    GroupAddMember,
    GroupRemoveMember,
    BrowserLoginCode,
    ConversationCreate,
    ConversationRead,
    ConversationRecordsHead,
    ConversationRecordsPage,
    ConversationList,
    ConversationObserve,
    ConversationSend,
    ConversationSteer,
    ConversationRemove,
    ConversationStop,
    ConversationReceipt,
    ConversationMessage,
    ConversationMessageStatus,
    ConversationAnswer,
    ConversationPermissionReview,
    ConversationQuestionReview,
    ConversationAnswerQuestion,
    ConversationCancel,
    ConversationClose,
    ConversationArchive,
    ConversationUnarchive,
    ConversationRename,
    ConversationDecisions,
    ConversationPauseAutoPick,
    DecisionExplain,
    DecisionLog,
    DecisionOverview,
    DecisionHelperSettings,
    DecisionSetHelper,
    DecisionHelperQueue,
    DecisionShowAnyway,
    DecisionForgetNote,
    ProjectRules,
    RuleChange,
    ConversationDelete,
    ConversationReorder,
    ArtifactRead,
    ArtifactGet,
    ArtifactVersions,
    ArtifactLibrary,
    ArtifactOpened,
    ArtifactRevise,
    ArtifactSave,
    TabOpen,
    RecordList,
    RecordRead,
    RecordWrite,
    RecordDelete,
    ReferenceOpen,
    ArtifactComments,
    ArtifactReplies,
    ArtifactComment,
    ArtifactReply,
    ArtifactResolve,
    AttachmentBegin,
    AttachmentWrite,
    AgentAccountList,
    AgentAccountAdd,
    AgentAccountRename,
    AgentAccountSetDefault,
    AgentAccountSetKey,
    AgentAccountRemove,
    AgentAccountSignInCommand,
    AwayKeyList,
    AwayKeySave,
    AwayKeyForget,
    AwayKeyLend,
    AgentsList,
    AgentsDescribe,
    AgentsApplyLaunchSources,
    AgentsSetLaunchSource,
    AgentsSetNativeHooks,
    AgentsFollow,
    FollowsStop,
    AgentsRuntimeStatus,
    AgentsRecheckRuntimes,
    AgentsSetExecutablePath,
    AgentsSetEnabled,
    ConversationSetApprovalMode,
    ConversationSetUsageLimitAutoContinue,
    ConversationCatalogueHead,
    ConversationCatalogueManifest,
    ConversationCatalogueResolve,
    McpCallTool,
    McpReadResource,
    McpReleaseApp,
    McpSendMessage,
    McpUpdateModelContext,
    McpServersList,
    McpServersSave,
    McpServersRemove,
    McpServersInspect,
    McpServersAuthorize,
    McpServersRevoke,
    AppsTrusted,
    AppsUntrust,
    AppsStarter,
    AppsReview,
    AppsInstall,
    AppsUpdate,
    AppsInstalled,
    AppsRead,
    AppsCatalogue,
    AppsCatalogueRead,
    AppsUninstall,
    AppsApproveVersion,
    AppsBlockSource,
    AppsSetMounted,
    AppsPermissions,
    AppsSetPermission,
    AppsIssueCredential,
    AppsRevokeCredentials,
    AppsStop,
    AppsTransferBegin,
    AppsTransferWrite,
    AppsTransferRead,
    PhoneEndpoint,
    PhoneAuthorize,
    PhoneStatus,
    PairingCreate,
    PairingPending,
    PairingStatus,
    PairingApprove,
    PairingDeny,
    PairingCancel,
    PairingSetLinking,
    PairingSetTunnel,
    PairingTunnel,
    GithubLiveEvents,
    GithubStatus,
    GithubConnect,
    DevicesList,
    GithubCancel,
    GithubDisconnect,
    GithubRepositories,
    GithubFeed,
    GithubComments,
    GithubAddComment,
    GithubReactComment,
    GithubUnreactComment,
    PeerEnroll,
    PeerList,
    PeerForget,
    PeerRelay,
    PeerFollow,
    RemoteList,
    RemoteAdd,
    RemoteRemove,
    RemoteCredential,
    GrantsFollow,
    ConversationSubscribe,
    ConversationFollowList,
    ConversationUnsubscribe,
    ConversationShare,
    ConversationUnshare,
    ConversationShares,
    DirectoryShare,
    DirectoryRevoke,
    DirectoryGrants,
    ConversationPermissionRules,
    ConversationRevokePermissionRule,
    WorkspacePublish,
    WorkspaceAnswer,
    WorkspaceRead,
    WorkspaceArrange,
    WorkspaceClosePane,
    ChannelCreate,
    OwnerTransfer,
    OwnerChoices,
    OwnerPeople,
    ChannelList,
    ChannelSetCoordinator,
    ChannelSetDefaults,
    ChannelSetHome,
    ChannelFolderPack,
    ChannelFolderRead,
    ChannelIcon,
    ChannelFolderSeed,
    ReplyStyleRead,
    ReplyStyleSet,
    ConversationSubscribeEvents,
    ConversationReadEarlier,
    ConversationWhoami,
    ConversationReadTranscript,
    ConversationSearchTranscript,
    ConversationReadAttachment,
    ConversationPeek,
    ConversationSetModel,
    ConversationSwitchAgent,
    ConversationStartFresh,
    ConversationFork,
    VaultStatus,
    VaultSetup,
    VaultUnlock,
    VaultChangePassphrase,
    VaultMakeRecoveryCode,
    VaultConfirmRecoveryCode,
    VaultUnlockWithRecoveryCode,
    VaultLock,
    BoatStatus,
    BoatSave,
    BoatSignIn,
    BoatCancelSignIn,
    BoatDisconnect,
    Agent37Status,
    Agent37Save,
    Agent37Disconnect,
    CloudRead,
    CloudChoose,
    PreviewOpen,
    CloudAwsProfiles,
    CloudAwsBegin,
    CloudAwsRead,
    CloudAwsPlan,
    CloudAwsBack,
    CloudAwsApprove,
    CloudAwsRemove,
    CloudAwsAgain,
    CloudAwsClose,
    CloudAwsGateway,
    CloudBoxesList,
    CloudBoxesCreate,
    CloudBoxesEnsure,
    CloudBoxesWake,
    CloudBoxesSleep,
    CloudBoxesRename,
    CloudBoxesDelete,
    CloudBoxesRemove,
    ConversationWebhookCursor,
    ConversationWebhookReset,
    ConversationResetSandbox,
    VoiceStatus,
    VoiceSaveKey,
    VoiceForgetKey,
    VoiceStartCall,
    VoiceRead,
    VoiceRenewCall,
    VoiceEndCall,
    TerminalOpen,
    TerminalList,
    TerminalAttach,
    TerminalFocus,
    TerminalFit,
    TerminalDetach,
    TerminalInput,
    TerminalHistory,
    TerminalRead,
    TerminalClose,
    TerminalRename,
    TerminalResumeSettings,
    TerminalSetResumeSettings,
    TerminalForgetSaved,
    IssueCreate,
    IssueList,
    IssueRead,
    IssueSlot,
    IssueSlotCall,
    IssueSlotClose,
    IssueReadText,
    IssueUpdate,
    IssueSetStatus,
    IssueHandOff,
    IssueSetHelper,
    IssueComment,
    IssueLinkExternal,
    ChangesRead,
    ChangesFile,
    ChangesGuideRead,
    ChangesGuideSet,
    IssueReadSource,
    IssueSetSource,
    IssueSync,
    IssueReadGithub,
    IssueFollow,
    IssueChildren,
    ShareGrant,
    ShareRevoke,
    ShareList,
    ShareReceived,
    ShareChats,
    ShareCandidates,
    OrgKeys,
    OrgAttestGateway,
    OrgAttestSession,
    ShareOffer,
    ShareOfferRevoke,
    ShareOffers,
    OrgLink,
    OrgGatewayProof,
    OrgUnlink,
    EnterpriseStatus,
    EnterpriseLeave,
    EnterpriseInspectInvite,
    EnterpriseJoin,
    EnterpriseRepin,
    EnterpriseInvites,
    EnterprisePrepareAdmin,
    EnterpriseInvite,
    EnterpriseWithdrawInvite,
    EnterpriseRemoveOrg,
    EnterpriseSetPolicy,
    EnterpriseSetIdentity,
    EnterpriseAdminsSet,
    EnterprisePersonRename,
    EnterprisePersonSuspend,
    EnterprisePersonRemove,
    EnterprisePersonRestore,
    EnterprisePeople,
    OrgPolicyGet,
    OrgPolicySet,
    DirectorySearch,
    DirectoryTeams,
    OrgLinkStatus,
    GuestRefresh,
    GuestKey,
    GuestDial,
    GuestHangUp,
    VisitorStatement,
    BudgetList,
    BudgetSet,
    BudgetRemove,
    ModelUsageList,
    UsageSummary,
    ModelAccountGet,
    ModelAccountSetKey,
    ModelAccountClearKey,
    ProfileList,
    ProfileSave,
    ProfileRemove,
    ProfileAttachConnector,
    ProfileDetachConnector,
    ConnectorList,
    ConnectorCreate,
    ConnectorRemove,
    ConversationSetProfile,
    ConnectorAuthorize,
    ConnectorRevoke,
    GithubAppRead,
    GithubAppRegister,
    NessaCloudStatus,
    NessaCloudSignIn,
    NessaCloudCancelSignIn,
    NessaCloudDisconnect,
    NessaCloudHooksList,
    NessaCloudHooksCreate,
    NessaCloudHooksSetSigningSecret,
    NessaCloudHooksRevoke,
    NessaCloudHooksDeadLetters,
    NessaCloudHooksDismissDeadLetter,
    ArtifactCreate,
    ArtifactRename,
    ArtifactMove,
    ArtifactDelete,
    ArtifactChats,
    ArtifactLink,
    ArtifactUnlink,
    ArtifactFollow,
    FolderList,
    FolderCreate,
    FolderRename,
    FolderMove,
    FolderDelete,
    DocJoin,
    DocKeep,
    DocPersonKey,
    DocPart,
    DocChange,
    DocPresence,
    DocDone,
    DocLeave,
    PageList,
    PageFind,
    PageRead,
    PageReleases,
    PageSaves,
    PageVisits,
    PagePublish,
    PageRestore,
    PageRestoreSave,
    PageSetAccess,
    PageReplaceLink,
    PageSetOptions,
    PageSetLive,
    PageSetServerUnlock,
    PageTakeDown,
    PageDelete,
    PageInvite,
    PageSetRole,
    PageRemovePerson,
    PagePublishDraft,
    PageCloseDraft,
    PagePeople,
    PageCopy,
    PageCheckOut,
    PageStanding,
    CopiesStatus,
    CopiesSet,
    CopiesSetArtifact,
    CopiesComputers,
    CopiesList,
    CopiesFind,
    CopiesRead,
    AccountKeyStatus,
    AccountKeyCreate,
    AccountKeyRequestApproval,
    AccountKeyConfirmRequest,
    AccountKeyCancelRequest,
    AccountKeyApprovals,
    AccountKeyApprove,
    AccountKeyDeny,
    AccountKeyRecover,
    AccountKeyDevices,
    AccountKeyRemoveDevice,
    AccountKeySignOutDevice,
    AccountKeyReplaceCode,
    AccountKeyAcceptReplaced,
    AccountKeySetServerAccess,
    AccountKeyUnlocks,
    NessaCloudUsage,
    ComputeAccounts,
    ComputeConnect,
    ComputeDisconnect,
    ComputePrices,
    ComputeOffers,
    ComputeGroups,
    ComputeGroup,
    ComputeStart,
    ComputeStop,
    ComputeAddresses,
    ComputeRun,
    ComputeStartJob,
    ComputeReadJob,
    ComputeStopJob,
}

impl ProductMethod {
    pub const ALL: &'static [ProductMethod] = &[
        ProductMethod::SessionAuthenticate,
        ProductMethod::AuthSession,
        ProductMethod::SessionRefresh,
        ProductMethod::ServerHealth,
        ProductMethod::ServerReach,
        ProductMethod::ProvidersCloseIssue,
        ProductMethod::ProvidersProbe,
        ProductMethod::ServerActivity,
        ProductMethod::ServerDrain,
        ProductMethod::ServerReopen,
        ProductMethod::CredentialIssue,
        ProductMethod::CredentialIssueWindow,
        ProductMethod::CredentialList,
        ProductMethod::CredentialRevoke,
        ProductMethod::GroupList,
        ProductMethod::GroupMembers,
        ProductMethod::GroupCreate,
        ProductMethod::PersonRename,
        ProductMethod::PersonMembership,
        ProductMethod::PersonInvite,
        ProductMethod::PersonInvites,
        ProductMethod::PersonWithdrawInvite,
        ProductMethod::PersonRemove,
        ProductMethod::PersonRestore,
        ProductMethod::PersonSetRole,
        ProductMethod::GroupRename,
        ProductMethod::GroupMove,
        ProductMethod::GroupDelete,
        ProductMethod::GroupAddMember,
        ProductMethod::GroupRemoveMember,
        ProductMethod::BrowserLoginCode,
        ProductMethod::ConversationCreate,
        ProductMethod::ConversationRead,
        ProductMethod::ConversationRecordsHead,
        ProductMethod::ConversationRecordsPage,
        ProductMethod::ConversationList,
        ProductMethod::ConversationObserve,
        ProductMethod::ConversationSend,
        ProductMethod::ConversationSteer,
        ProductMethod::ConversationRemove,
        ProductMethod::ConversationStop,
        ProductMethod::ConversationReceipt,
        ProductMethod::ConversationMessage,
        ProductMethod::ConversationMessageStatus,
        ProductMethod::ConversationAnswer,
        ProductMethod::ConversationPermissionReview,
        ProductMethod::ConversationQuestionReview,
        ProductMethod::ConversationAnswerQuestion,
        ProductMethod::ConversationCancel,
        ProductMethod::ConversationClose,
        ProductMethod::ConversationArchive,
        ProductMethod::ConversationUnarchive,
        ProductMethod::ConversationRename,
        ProductMethod::ConversationDecisions,
        ProductMethod::ConversationPauseAutoPick,
        ProductMethod::DecisionExplain,
        ProductMethod::DecisionLog,
        ProductMethod::DecisionOverview,
        ProductMethod::DecisionHelperSettings,
        ProductMethod::DecisionSetHelper,
        ProductMethod::DecisionHelperQueue,
        ProductMethod::DecisionShowAnyway,
        ProductMethod::DecisionForgetNote,
        ProductMethod::ProjectRules,
        ProductMethod::RuleChange,
        ProductMethod::ConversationDelete,
        ProductMethod::ConversationReorder,
        ProductMethod::ArtifactRead,
        ProductMethod::ArtifactGet,
        ProductMethod::ArtifactVersions,
        ProductMethod::ArtifactLibrary,
        ProductMethod::ArtifactOpened,
        ProductMethod::ArtifactRevise,
        ProductMethod::ArtifactSave,
        ProductMethod::TabOpen,
        ProductMethod::RecordList,
        ProductMethod::RecordRead,
        ProductMethod::RecordWrite,
        ProductMethod::RecordDelete,
        ProductMethod::ReferenceOpen,
        ProductMethod::ArtifactComments,
        ProductMethod::ArtifactReplies,
        ProductMethod::ArtifactComment,
        ProductMethod::ArtifactReply,
        ProductMethod::ArtifactResolve,
        ProductMethod::AttachmentBegin,
        ProductMethod::AttachmentWrite,
        ProductMethod::AgentAccountList,
        ProductMethod::AgentAccountAdd,
        ProductMethod::AgentAccountRename,
        ProductMethod::AgentAccountSetDefault,
        ProductMethod::AgentAccountSetKey,
        ProductMethod::AgentAccountRemove,
        ProductMethod::AgentAccountSignInCommand,
        ProductMethod::AwayKeyList,
        ProductMethod::AwayKeySave,
        ProductMethod::AwayKeyForget,
        ProductMethod::AwayKeyLend,
        ProductMethod::AgentsList,
        ProductMethod::AgentsDescribe,
        ProductMethod::AgentsApplyLaunchSources,
        ProductMethod::AgentsSetLaunchSource,
        ProductMethod::AgentsSetNativeHooks,
        ProductMethod::AgentsFollow,
        ProductMethod::FollowsStop,
        ProductMethod::AgentsRuntimeStatus,
        ProductMethod::AgentsRecheckRuntimes,
        ProductMethod::AgentsSetExecutablePath,
        ProductMethod::AgentsSetEnabled,
        ProductMethod::ConversationSetApprovalMode,
        ProductMethod::ConversationSetUsageLimitAutoContinue,
        ProductMethod::ConversationCatalogueHead,
        ProductMethod::ConversationCatalogueManifest,
        ProductMethod::ConversationCatalogueResolve,
        ProductMethod::McpCallTool,
        ProductMethod::McpReadResource,
        ProductMethod::McpReleaseApp,
        ProductMethod::McpSendMessage,
        ProductMethod::McpUpdateModelContext,
        ProductMethod::McpServersList,
        ProductMethod::McpServersSave,
        ProductMethod::McpServersRemove,
        ProductMethod::McpServersInspect,
        ProductMethod::McpServersAuthorize,
        ProductMethod::McpServersRevoke,
        ProductMethod::AppsTrusted,
        ProductMethod::AppsUntrust,
        ProductMethod::AppsStarter,
        ProductMethod::AppsReview,
        ProductMethod::AppsInstall,
        ProductMethod::AppsUpdate,
        ProductMethod::AppsInstalled,
        ProductMethod::AppsRead,
        ProductMethod::AppsCatalogue,
        ProductMethod::AppsCatalogueRead,
        ProductMethod::AppsUninstall,
        ProductMethod::AppsApproveVersion,
        ProductMethod::AppsBlockSource,
        ProductMethod::AppsSetMounted,
        ProductMethod::AppsPermissions,
        ProductMethod::AppsSetPermission,
        ProductMethod::AppsIssueCredential,
        ProductMethod::AppsRevokeCredentials,
        ProductMethod::AppsStop,
        ProductMethod::AppsTransferBegin,
        ProductMethod::AppsTransferWrite,
        ProductMethod::AppsTransferRead,
        ProductMethod::PhoneEndpoint,
        ProductMethod::PhoneAuthorize,
        ProductMethod::PhoneStatus,
        ProductMethod::PairingCreate,
        ProductMethod::PairingPending,
        ProductMethod::PairingStatus,
        ProductMethod::PairingApprove,
        ProductMethod::PairingDeny,
        ProductMethod::PairingCancel,
        ProductMethod::PairingSetLinking,
        ProductMethod::PairingSetTunnel,
        ProductMethod::PairingTunnel,
        ProductMethod::GithubLiveEvents,
        ProductMethod::GithubStatus,
        ProductMethod::GithubConnect,
        ProductMethod::DevicesList,
        ProductMethod::GithubCancel,
        ProductMethod::GithubDisconnect,
        ProductMethod::GithubRepositories,
        ProductMethod::GithubFeed,
        ProductMethod::GithubComments,
        ProductMethod::GithubAddComment,
        ProductMethod::GithubReactComment,
        ProductMethod::GithubUnreactComment,
        ProductMethod::PeerEnroll,
        ProductMethod::PeerList,
        ProductMethod::PeerForget,
        ProductMethod::PeerRelay,
        ProductMethod::PeerFollow,
        ProductMethod::RemoteList,
        ProductMethod::RemoteAdd,
        ProductMethod::RemoteRemove,
        ProductMethod::RemoteCredential,
        ProductMethod::GrantsFollow,
        ProductMethod::ConversationSubscribe,
        ProductMethod::ConversationFollowList,
        ProductMethod::ConversationUnsubscribe,
        ProductMethod::ConversationShare,
        ProductMethod::ConversationUnshare,
        ProductMethod::ConversationShares,
        ProductMethod::DirectoryShare,
        ProductMethod::DirectoryRevoke,
        ProductMethod::DirectoryGrants,
        ProductMethod::ConversationPermissionRules,
        ProductMethod::ConversationRevokePermissionRule,
        ProductMethod::WorkspacePublish,
        ProductMethod::WorkspaceAnswer,
        ProductMethod::WorkspaceRead,
        ProductMethod::WorkspaceArrange,
        ProductMethod::WorkspaceClosePane,
        ProductMethod::ChannelCreate,
        ProductMethod::OwnerTransfer,
        ProductMethod::OwnerChoices,
        ProductMethod::OwnerPeople,
        ProductMethod::ChannelList,
        ProductMethod::ChannelSetCoordinator,
        ProductMethod::ChannelSetDefaults,
        ProductMethod::ChannelSetHome,
        ProductMethod::ChannelFolderPack,
        ProductMethod::ChannelFolderRead,
        ProductMethod::ChannelIcon,
        ProductMethod::ChannelFolderSeed,
        ProductMethod::ReplyStyleRead,
        ProductMethod::ReplyStyleSet,
        ProductMethod::ConversationSubscribeEvents,
        ProductMethod::ConversationReadEarlier,
        ProductMethod::ConversationWhoami,
        ProductMethod::ConversationReadTranscript,
        ProductMethod::ConversationSearchTranscript,
        ProductMethod::ConversationReadAttachment,
        ProductMethod::ConversationPeek,
        ProductMethod::ConversationSetModel,
        ProductMethod::ConversationSwitchAgent,
        ProductMethod::ConversationStartFresh,
        ProductMethod::ConversationFork,
        ProductMethod::VaultStatus,
        ProductMethod::VaultSetup,
        ProductMethod::VaultUnlock,
        ProductMethod::VaultChangePassphrase,
        ProductMethod::VaultMakeRecoveryCode,
        ProductMethod::VaultConfirmRecoveryCode,
        ProductMethod::VaultUnlockWithRecoveryCode,
        ProductMethod::VaultLock,
        ProductMethod::BoatStatus,
        ProductMethod::BoatSave,
        ProductMethod::BoatSignIn,
        ProductMethod::BoatCancelSignIn,
        ProductMethod::BoatDisconnect,
        ProductMethod::Agent37Status,
        ProductMethod::Agent37Save,
        ProductMethod::Agent37Disconnect,
        ProductMethod::CloudRead,
        ProductMethod::CloudChoose,
        ProductMethod::PreviewOpen,
        ProductMethod::CloudAwsProfiles,
        ProductMethod::CloudAwsBegin,
        ProductMethod::CloudAwsRead,
        ProductMethod::CloudAwsPlan,
        ProductMethod::CloudAwsBack,
        ProductMethod::CloudAwsApprove,
        ProductMethod::CloudAwsRemove,
        ProductMethod::CloudAwsAgain,
        ProductMethod::CloudAwsClose,
        ProductMethod::CloudAwsGateway,
        ProductMethod::CloudBoxesList,
        ProductMethod::CloudBoxesCreate,
        ProductMethod::CloudBoxesEnsure,
        ProductMethod::CloudBoxesWake,
        ProductMethod::CloudBoxesSleep,
        ProductMethod::CloudBoxesRename,
        ProductMethod::CloudBoxesDelete,
        ProductMethod::CloudBoxesRemove,
        ProductMethod::ConversationWebhookCursor,
        ProductMethod::ConversationWebhookReset,
        ProductMethod::ConversationResetSandbox,
        ProductMethod::VoiceStatus,
        ProductMethod::VoiceSaveKey,
        ProductMethod::VoiceForgetKey,
        ProductMethod::VoiceStartCall,
        ProductMethod::VoiceRead,
        ProductMethod::VoiceRenewCall,
        ProductMethod::VoiceEndCall,
        ProductMethod::TerminalOpen,
        ProductMethod::TerminalList,
        ProductMethod::TerminalAttach,
        ProductMethod::TerminalFocus,
        ProductMethod::TerminalFit,
        ProductMethod::TerminalDetach,
        ProductMethod::TerminalInput,
        ProductMethod::TerminalHistory,
        ProductMethod::TerminalRead,
        ProductMethod::TerminalClose,
        ProductMethod::TerminalRename,
        ProductMethod::TerminalResumeSettings,
        ProductMethod::TerminalSetResumeSettings,
        ProductMethod::TerminalForgetSaved,
        ProductMethod::IssueCreate,
        ProductMethod::IssueList,
        ProductMethod::IssueRead,
        ProductMethod::IssueSlot,
        ProductMethod::IssueSlotCall,
        ProductMethod::IssueSlotClose,
        ProductMethod::IssueReadText,
        ProductMethod::IssueUpdate,
        ProductMethod::IssueSetStatus,
        ProductMethod::IssueHandOff,
        ProductMethod::IssueSetHelper,
        ProductMethod::IssueComment,
        ProductMethod::IssueLinkExternal,
        ProductMethod::ChangesRead,
        ProductMethod::ChangesFile,
        ProductMethod::ChangesGuideRead,
        ProductMethod::ChangesGuideSet,
        ProductMethod::IssueReadSource,
        ProductMethod::IssueSetSource,
        ProductMethod::IssueSync,
        ProductMethod::IssueReadGithub,
        ProductMethod::IssueFollow,
        ProductMethod::IssueChildren,
        ProductMethod::ShareGrant,
        ProductMethod::ShareRevoke,
        ProductMethod::ShareList,
        ProductMethod::ShareReceived,
        ProductMethod::ShareChats,
        ProductMethod::ShareCandidates,
        ProductMethod::OrgKeys,
        ProductMethod::OrgAttestGateway,
        ProductMethod::OrgAttestSession,
        ProductMethod::ShareOffer,
        ProductMethod::ShareOfferRevoke,
        ProductMethod::ShareOffers,
        ProductMethod::OrgLink,
        ProductMethod::OrgGatewayProof,
        ProductMethod::OrgUnlink,
        ProductMethod::EnterpriseStatus,
        ProductMethod::EnterpriseLeave,
        ProductMethod::EnterpriseInspectInvite,
        ProductMethod::EnterpriseJoin,
        ProductMethod::EnterpriseRepin,
        ProductMethod::EnterpriseInvites,
        ProductMethod::EnterprisePrepareAdmin,
        ProductMethod::EnterpriseInvite,
        ProductMethod::EnterpriseWithdrawInvite,
        ProductMethod::EnterpriseRemoveOrg,
        ProductMethod::EnterpriseSetPolicy,
        ProductMethod::EnterpriseSetIdentity,
        ProductMethod::EnterpriseAdminsSet,
        ProductMethod::EnterprisePersonRename,
        ProductMethod::EnterprisePersonSuspend,
        ProductMethod::EnterprisePersonRemove,
        ProductMethod::EnterprisePersonRestore,
        ProductMethod::EnterprisePeople,
        ProductMethod::OrgPolicyGet,
        ProductMethod::OrgPolicySet,
        ProductMethod::DirectorySearch,
        ProductMethod::DirectoryTeams,
        ProductMethod::OrgLinkStatus,
        ProductMethod::GuestRefresh,
        ProductMethod::GuestKey,
        ProductMethod::GuestDial,
        ProductMethod::GuestHangUp,
        ProductMethod::VisitorStatement,
        ProductMethod::BudgetList,
        ProductMethod::BudgetSet,
        ProductMethod::BudgetRemove,
        ProductMethod::ModelUsageList,
        ProductMethod::UsageSummary,
        ProductMethod::ModelAccountGet,
        ProductMethod::ModelAccountSetKey,
        ProductMethod::ModelAccountClearKey,
        ProductMethod::ProfileList,
        ProductMethod::ProfileSave,
        ProductMethod::ProfileRemove,
        ProductMethod::ProfileAttachConnector,
        ProductMethod::ProfileDetachConnector,
        ProductMethod::ConnectorList,
        ProductMethod::ConnectorCreate,
        ProductMethod::ConnectorRemove,
        ProductMethod::ConversationSetProfile,
        ProductMethod::ConnectorAuthorize,
        ProductMethod::ConnectorRevoke,
        ProductMethod::GithubAppRead,
        ProductMethod::GithubAppRegister,
        ProductMethod::NessaCloudStatus,
        ProductMethod::NessaCloudSignIn,
        ProductMethod::NessaCloudCancelSignIn,
        ProductMethod::NessaCloudDisconnect,
        ProductMethod::NessaCloudHooksList,
        ProductMethod::NessaCloudHooksCreate,
        ProductMethod::NessaCloudHooksSetSigningSecret,
        ProductMethod::NessaCloudHooksRevoke,
        ProductMethod::NessaCloudHooksDeadLetters,
        ProductMethod::NessaCloudHooksDismissDeadLetter,
        ProductMethod::ArtifactCreate,
        ProductMethod::ArtifactRename,
        ProductMethod::ArtifactMove,
        ProductMethod::ArtifactDelete,
        ProductMethod::ArtifactChats,
        ProductMethod::ArtifactLink,
        ProductMethod::ArtifactUnlink,
        ProductMethod::ArtifactFollow,
        ProductMethod::FolderList,
        ProductMethod::FolderCreate,
        ProductMethod::FolderRename,
        ProductMethod::FolderMove,
        ProductMethod::FolderDelete,
        ProductMethod::DocJoin,
        ProductMethod::DocKeep,
        ProductMethod::DocPersonKey,
        ProductMethod::DocPart,
        ProductMethod::DocChange,
        ProductMethod::DocPresence,
        ProductMethod::DocDone,
        ProductMethod::DocLeave,
        ProductMethod::PageList,
        ProductMethod::PageFind,
        ProductMethod::PageRead,
        ProductMethod::PageReleases,
        ProductMethod::PageSaves,
        ProductMethod::PageVisits,
        ProductMethod::PagePublish,
        ProductMethod::PageRestore,
        ProductMethod::PageRestoreSave,
        ProductMethod::PageSetAccess,
        ProductMethod::PageReplaceLink,
        ProductMethod::PageSetOptions,
        ProductMethod::PageSetLive,
        ProductMethod::PageSetServerUnlock,
        ProductMethod::PageTakeDown,
        ProductMethod::PageDelete,
        ProductMethod::PageInvite,
        ProductMethod::PageSetRole,
        ProductMethod::PageRemovePerson,
        ProductMethod::PagePublishDraft,
        ProductMethod::PageCloseDraft,
        ProductMethod::PagePeople,
        ProductMethod::PageCopy,
        ProductMethod::PageCheckOut,
        ProductMethod::PageStanding,
        ProductMethod::CopiesStatus,
        ProductMethod::CopiesSet,
        ProductMethod::CopiesSetArtifact,
        ProductMethod::CopiesComputers,
        ProductMethod::CopiesList,
        ProductMethod::CopiesFind,
        ProductMethod::CopiesRead,
        ProductMethod::AccountKeyStatus,
        ProductMethod::AccountKeyCreate,
        ProductMethod::AccountKeyRequestApproval,
        ProductMethod::AccountKeyConfirmRequest,
        ProductMethod::AccountKeyCancelRequest,
        ProductMethod::AccountKeyApprovals,
        ProductMethod::AccountKeyApprove,
        ProductMethod::AccountKeyDeny,
        ProductMethod::AccountKeyRecover,
        ProductMethod::AccountKeyDevices,
        ProductMethod::AccountKeyRemoveDevice,
        ProductMethod::AccountKeySignOutDevice,
        ProductMethod::AccountKeyReplaceCode,
        ProductMethod::AccountKeyAcceptReplaced,
        ProductMethod::AccountKeySetServerAccess,
        ProductMethod::AccountKeyUnlocks,
        ProductMethod::NessaCloudUsage,
        ProductMethod::ComputeAccounts,
        ProductMethod::ComputeConnect,
        ProductMethod::ComputeDisconnect,
        ProductMethod::ComputePrices,
        ProductMethod::ComputeOffers,
        ProductMethod::ComputeGroups,
        ProductMethod::ComputeGroup,
        ProductMethod::ComputeStart,
        ProductMethod::ComputeStop,
        ProductMethod::ComputeAddresses,
        ProductMethod::ComputeRun,
        ProductMethod::ComputeStartJob,
        ProductMethod::ComputeReadJob,
        ProductMethod::ComputeStopJob,
    ];

    pub fn parse(method: &str) -> Option<Self> {
        match method {
            "session.authenticate" => Some(ProductMethod::SessionAuthenticate),
            "auth.session" => Some(ProductMethod::AuthSession),
            "session.refresh" => Some(ProductMethod::SessionRefresh),
            "server.health" => Some(ProductMethod::ServerHealth),
            "server.reach" => Some(ProductMethod::ServerReach),
            "providers.closeIssue" => Some(ProductMethod::ProvidersCloseIssue),
            "providers.probe" => Some(ProductMethod::ProvidersProbe),
            "server.activity" => Some(ProductMethod::ServerActivity),
            "server.drain" => Some(ProductMethod::ServerDrain),
            "server.reopen" => Some(ProductMethod::ServerReopen),
            "credential.issue" => Some(ProductMethod::CredentialIssue),
            "credential.issueWindow" => Some(ProductMethod::CredentialIssueWindow),
            "credential.list" => Some(ProductMethod::CredentialList),
            "credential.revoke" => Some(ProductMethod::CredentialRevoke),
            "group.list" => Some(ProductMethod::GroupList),
            "group.members" => Some(ProductMethod::GroupMembers),
            "group.create" => Some(ProductMethod::GroupCreate),
            "person.rename" => Some(ProductMethod::PersonRename),
            "person.membership" => Some(ProductMethod::PersonMembership),
            "person.invite" => Some(ProductMethod::PersonInvite),
            "person.invites" => Some(ProductMethod::PersonInvites),
            "person.withdrawInvite" => Some(ProductMethod::PersonWithdrawInvite),
            "person.remove" => Some(ProductMethod::PersonRemove),
            "person.restore" => Some(ProductMethod::PersonRestore),
            "person.setRole" => Some(ProductMethod::PersonSetRole),
            "group.rename" => Some(ProductMethod::GroupRename),
            "group.move" => Some(ProductMethod::GroupMove),
            "group.delete" => Some(ProductMethod::GroupDelete),
            "group.addMember" => Some(ProductMethod::GroupAddMember),
            "group.removeMember" => Some(ProductMethod::GroupRemoveMember),
            "browser.loginCode" => Some(ProductMethod::BrowserLoginCode),
            "conversation.create" => Some(ProductMethod::ConversationCreate),
            "conversation.read" => Some(ProductMethod::ConversationRead),
            "conversation.recordsHead" => Some(ProductMethod::ConversationRecordsHead),
            "conversation.recordsPage" => Some(ProductMethod::ConversationRecordsPage),
            "conversation.list" => Some(ProductMethod::ConversationList),
            "conversation.observe" => Some(ProductMethod::ConversationObserve),
            "conversation.send" => Some(ProductMethod::ConversationSend),
            "conversation.steer" => Some(ProductMethod::ConversationSteer),
            "conversation.remove" => Some(ProductMethod::ConversationRemove),
            "conversation.stop" => Some(ProductMethod::ConversationStop),
            "conversation.receipt" => Some(ProductMethod::ConversationReceipt),
            "conversation.message" => Some(ProductMethod::ConversationMessage),
            "conversation.messageStatus" => Some(ProductMethod::ConversationMessageStatus),
            "conversation.answer" => Some(ProductMethod::ConversationAnswer),
            "conversation.permissionReview" => Some(ProductMethod::ConversationPermissionReview),
            "conversation.questionReview" => Some(ProductMethod::ConversationQuestionReview),
            "conversation.answerQuestion" => Some(ProductMethod::ConversationAnswerQuestion),
            "conversation.cancel" => Some(ProductMethod::ConversationCancel),
            "conversation.close" => Some(ProductMethod::ConversationClose),
            "conversation.archive" => Some(ProductMethod::ConversationArchive),
            "conversation.unarchive" => Some(ProductMethod::ConversationUnarchive),
            "conversation.rename" => Some(ProductMethod::ConversationRename),
            "conversation.decisions" => Some(ProductMethod::ConversationDecisions),
            "conversation.pauseAutoPick" => Some(ProductMethod::ConversationPauseAutoPick),
            "decision.explain" => Some(ProductMethod::DecisionExplain),
            "decision.log" => Some(ProductMethod::DecisionLog),
            "decision.overview" => Some(ProductMethod::DecisionOverview),
            "decision.helperSettings" => Some(ProductMethod::DecisionHelperSettings),
            "decision.setHelper" => Some(ProductMethod::DecisionSetHelper),
            "decision.helperQueue" => Some(ProductMethod::DecisionHelperQueue),
            "decision.showAnyway" => Some(ProductMethod::DecisionShowAnyway),
            "decision.forgetNote" => Some(ProductMethod::DecisionForgetNote),
            "project.rules" => Some(ProductMethod::ProjectRules),
            "rule.change" => Some(ProductMethod::RuleChange),
            "conversation.delete" => Some(ProductMethod::ConversationDelete),
            "conversation.reorder" => Some(ProductMethod::ConversationReorder),
            "artifact.read" => Some(ProductMethod::ArtifactRead),
            "artifact.get" => Some(ProductMethod::ArtifactGet),
            "artifact.versions" => Some(ProductMethod::ArtifactVersions),
            "artifact.library" => Some(ProductMethod::ArtifactLibrary),
            "artifact.opened" => Some(ProductMethod::ArtifactOpened),
            "artifact.revise" => Some(ProductMethod::ArtifactRevise),
            "artifact.save" => Some(ProductMethod::ArtifactSave),
            "tab.open" => Some(ProductMethod::TabOpen),
            "record.list" => Some(ProductMethod::RecordList),
            "record.read" => Some(ProductMethod::RecordRead),
            "record.write" => Some(ProductMethod::RecordWrite),
            "record.delete" => Some(ProductMethod::RecordDelete),
            "reference.open" => Some(ProductMethod::ReferenceOpen),
            "artifact.comments" => Some(ProductMethod::ArtifactComments),
            "artifact.replies" => Some(ProductMethod::ArtifactReplies),
            "artifact.comment" => Some(ProductMethod::ArtifactComment),
            "artifact.reply" => Some(ProductMethod::ArtifactReply),
            "artifact.resolve" => Some(ProductMethod::ArtifactResolve),
            "attachment.begin" => Some(ProductMethod::AttachmentBegin),
            "attachment.write" => Some(ProductMethod::AttachmentWrite),
            "agentAccount.list" => Some(ProductMethod::AgentAccountList),
            "agentAccount.add" => Some(ProductMethod::AgentAccountAdd),
            "agentAccount.rename" => Some(ProductMethod::AgentAccountRename),
            "agentAccount.setDefault" => Some(ProductMethod::AgentAccountSetDefault),
            "agentAccount.setKey" => Some(ProductMethod::AgentAccountSetKey),
            "agentAccount.remove" => Some(ProductMethod::AgentAccountRemove),
            "agentAccount.signInCommand" => Some(ProductMethod::AgentAccountSignInCommand),
            "awayKey.list" => Some(ProductMethod::AwayKeyList),
            "awayKey.save" => Some(ProductMethod::AwayKeySave),
            "awayKey.forget" => Some(ProductMethod::AwayKeyForget),
            "awayKey.lend" => Some(ProductMethod::AwayKeyLend),
            "agents.list" => Some(ProductMethod::AgentsList),
            "agents.describe" => Some(ProductMethod::AgentsDescribe),
            "agents.applyLaunchSources" => Some(ProductMethod::AgentsApplyLaunchSources),
            "agents.setLaunchSource" => Some(ProductMethod::AgentsSetLaunchSource),
            "agents.setNativeHooks" => Some(ProductMethod::AgentsSetNativeHooks),
            "agents.follow" => Some(ProductMethod::AgentsFollow),
            "follows.stop" => Some(ProductMethod::FollowsStop),
            "agents.runtimeStatus" => Some(ProductMethod::AgentsRuntimeStatus),
            "agents.recheckRuntimes" => Some(ProductMethod::AgentsRecheckRuntimes),
            "agents.setExecutablePath" => Some(ProductMethod::AgentsSetExecutablePath),
            "agents.setEnabled" => Some(ProductMethod::AgentsSetEnabled),
            "conversation.setApprovalMode" => Some(ProductMethod::ConversationSetApprovalMode),
            "conversation.setUsageLimitAutoContinue" => {
                Some(ProductMethod::ConversationSetUsageLimitAutoContinue)
            }
            "conversation.catalogueHead" => Some(ProductMethod::ConversationCatalogueHead),
            "conversation.catalogueManifest" => Some(ProductMethod::ConversationCatalogueManifest),
            "conversation.catalogueResolve" => Some(ProductMethod::ConversationCatalogueResolve),
            "mcp.callTool" => Some(ProductMethod::McpCallTool),
            "mcp.readResource" => Some(ProductMethod::McpReadResource),
            "mcp.releaseApp" => Some(ProductMethod::McpReleaseApp),
            "mcp.sendMessage" => Some(ProductMethod::McpSendMessage),
            "mcp.updateModelContext" => Some(ProductMethod::McpUpdateModelContext),
            "mcpServers.list" => Some(ProductMethod::McpServersList),
            "mcpServers.save" => Some(ProductMethod::McpServersSave),
            "mcpServers.remove" => Some(ProductMethod::McpServersRemove),
            "mcpServers.inspect" => Some(ProductMethod::McpServersInspect),
            "mcpServers.authorize" => Some(ProductMethod::McpServersAuthorize),
            "mcpServers.revoke" => Some(ProductMethod::McpServersRevoke),
            "apps.trusted" => Some(ProductMethod::AppsTrusted),
            "apps.untrust" => Some(ProductMethod::AppsUntrust),
            "apps.starter" => Some(ProductMethod::AppsStarter),
            "apps.review" => Some(ProductMethod::AppsReview),
            "apps.install" => Some(ProductMethod::AppsInstall),
            "apps.update" => Some(ProductMethod::AppsUpdate),
            "apps.installed" => Some(ProductMethod::AppsInstalled),
            "apps.read" => Some(ProductMethod::AppsRead),
            "apps.catalogue" => Some(ProductMethod::AppsCatalogue),
            "apps.catalogueRead" => Some(ProductMethod::AppsCatalogueRead),
            "apps.uninstall" => Some(ProductMethod::AppsUninstall),
            "apps.approveVersion" => Some(ProductMethod::AppsApproveVersion),
            "apps.blockSource" => Some(ProductMethod::AppsBlockSource),
            "apps.setMounted" => Some(ProductMethod::AppsSetMounted),
            "apps.permissions" => Some(ProductMethod::AppsPermissions),
            "apps.setPermission" => Some(ProductMethod::AppsSetPermission),
            "apps.issueCredential" => Some(ProductMethod::AppsIssueCredential),
            "apps.revokeCredentials" => Some(ProductMethod::AppsRevokeCredentials),
            "apps.stop" => Some(ProductMethod::AppsStop),
            "apps.transferBegin" => Some(ProductMethod::AppsTransferBegin),
            "apps.transferWrite" => Some(ProductMethod::AppsTransferWrite),
            "apps.transferRead" => Some(ProductMethod::AppsTransferRead),
            "phone.endpoint" => Some(ProductMethod::PhoneEndpoint),
            "phone.authorize" => Some(ProductMethod::PhoneAuthorize),
            "phone.status" => Some(ProductMethod::PhoneStatus),
            "pairing.create" => Some(ProductMethod::PairingCreate),
            "pairing.pending" => Some(ProductMethod::PairingPending),
            "pairing.status" => Some(ProductMethod::PairingStatus),
            "pairing.approve" => Some(ProductMethod::PairingApprove),
            "pairing.deny" => Some(ProductMethod::PairingDeny),
            "pairing.cancel" => Some(ProductMethod::PairingCancel),
            "pairing.setLinking" => Some(ProductMethod::PairingSetLinking),
            "pairing.setTunnel" => Some(ProductMethod::PairingSetTunnel),
            "pairing.tunnel" => Some(ProductMethod::PairingTunnel),
            "github.liveEvents" => Some(ProductMethod::GithubLiveEvents),
            "github.status" => Some(ProductMethod::GithubStatus),
            "github.connect" => Some(ProductMethod::GithubConnect),
            "devices.list" => Some(ProductMethod::DevicesList),
            "github.cancel" => Some(ProductMethod::GithubCancel),
            "github.disconnect" => Some(ProductMethod::GithubDisconnect),
            "github.repositories" => Some(ProductMethod::GithubRepositories),
            "github.feed" => Some(ProductMethod::GithubFeed),
            "github.comments" => Some(ProductMethod::GithubComments),
            "github.addComment" => Some(ProductMethod::GithubAddComment),
            "github.reactComment" => Some(ProductMethod::GithubReactComment),
            "github.unreactComment" => Some(ProductMethod::GithubUnreactComment),
            "peer.enroll" => Some(ProductMethod::PeerEnroll),
            "peer.list" => Some(ProductMethod::PeerList),
            "peer.forget" => Some(ProductMethod::PeerForget),
            "peer.relay" => Some(ProductMethod::PeerRelay),
            "peer.follow" => Some(ProductMethod::PeerFollow),
            "remote.list" => Some(ProductMethod::RemoteList),
            "remote.add" => Some(ProductMethod::RemoteAdd),
            "remote.remove" => Some(ProductMethod::RemoteRemove),
            "remote.credential" => Some(ProductMethod::RemoteCredential),
            "grants.follow" => Some(ProductMethod::GrantsFollow),
            "conversation.subscribe" => Some(ProductMethod::ConversationSubscribe),
            "conversation.followList" => Some(ProductMethod::ConversationFollowList),
            "conversation.unsubscribe" => Some(ProductMethod::ConversationUnsubscribe),
            "conversation.share" => Some(ProductMethod::ConversationShare),
            "conversation.unshare" => Some(ProductMethod::ConversationUnshare),
            "conversation.shares" => Some(ProductMethod::ConversationShares),
            "directory.share" => Some(ProductMethod::DirectoryShare),
            "directory.revoke" => Some(ProductMethod::DirectoryRevoke),
            "directory.grants" => Some(ProductMethod::DirectoryGrants),
            "conversation.permissionRules" => Some(ProductMethod::ConversationPermissionRules),
            "conversation.revokePermissionRule" => {
                Some(ProductMethod::ConversationRevokePermissionRule)
            }
            "workspace.publish" => Some(ProductMethod::WorkspacePublish),
            "workspace.answer" => Some(ProductMethod::WorkspaceAnswer),
            "workspace.read" => Some(ProductMethod::WorkspaceRead),
            "workspace.arrange" => Some(ProductMethod::WorkspaceArrange),
            "workspace.closePane" => Some(ProductMethod::WorkspaceClosePane),
            "channel.create" => Some(ProductMethod::ChannelCreate),
            "owner.transfer" => Some(ProductMethod::OwnerTransfer),
            "owner.choices" => Some(ProductMethod::OwnerChoices),
            "owner.people" => Some(ProductMethod::OwnerPeople),
            "channel.list" => Some(ProductMethod::ChannelList),
            "channel.setCoordinator" => Some(ProductMethod::ChannelSetCoordinator),
            "channel.setDefaults" => Some(ProductMethod::ChannelSetDefaults),
            "channel.setHome" => Some(ProductMethod::ChannelSetHome),
            "channel.folderPack" => Some(ProductMethod::ChannelFolderPack),
            "channel.folderRead" => Some(ProductMethod::ChannelFolderRead),
            "channel.icon" => Some(ProductMethod::ChannelIcon),
            "channel.folderSeed" => Some(ProductMethod::ChannelFolderSeed),
            "replyStyle.read" => Some(ProductMethod::ReplyStyleRead),
            "replyStyle.set" => Some(ProductMethod::ReplyStyleSet),
            "conversation.subscribeEvents" => Some(ProductMethod::ConversationSubscribeEvents),
            "conversation.readEarlier" => Some(ProductMethod::ConversationReadEarlier),
            "conversation.whoami" => Some(ProductMethod::ConversationWhoami),
            "conversation.readTranscript" => Some(ProductMethod::ConversationReadTranscript),
            "conversation.searchTranscript" => Some(ProductMethod::ConversationSearchTranscript),
            "conversation.readAttachment" => Some(ProductMethod::ConversationReadAttachment),
            "conversation.peek" => Some(ProductMethod::ConversationPeek),
            "conversation.setModel" => Some(ProductMethod::ConversationSetModel),
            "conversation.switchAgent" => Some(ProductMethod::ConversationSwitchAgent),
            "conversation.startFresh" => Some(ProductMethod::ConversationStartFresh),
            "conversation.fork" => Some(ProductMethod::ConversationFork),
            "vault.status" => Some(ProductMethod::VaultStatus),
            "vault.setup" => Some(ProductMethod::VaultSetup),
            "vault.unlock" => Some(ProductMethod::VaultUnlock),
            "vault.changePassphrase" => Some(ProductMethod::VaultChangePassphrase),
            "vault.makeRecoveryCode" => Some(ProductMethod::VaultMakeRecoveryCode),
            "vault.confirmRecoveryCode" => Some(ProductMethod::VaultConfirmRecoveryCode),
            "vault.unlockWithRecoveryCode" => Some(ProductMethod::VaultUnlockWithRecoveryCode),
            "vault.lock" => Some(ProductMethod::VaultLock),
            "boat.status" => Some(ProductMethod::BoatStatus),
            "boat.save" => Some(ProductMethod::BoatSave),
            "boat.signIn" => Some(ProductMethod::BoatSignIn),
            "boat.cancelSignIn" => Some(ProductMethod::BoatCancelSignIn),
            "boat.disconnect" => Some(ProductMethod::BoatDisconnect),
            "agent37.status" => Some(ProductMethod::Agent37Status),
            "agent37.save" => Some(ProductMethod::Agent37Save),
            "agent37.disconnect" => Some(ProductMethod::Agent37Disconnect),
            "cloud.read" => Some(ProductMethod::CloudRead),
            "cloud.choose" => Some(ProductMethod::CloudChoose),
            "preview.open" => Some(ProductMethod::PreviewOpen),
            "cloud.aws.profiles" => Some(ProductMethod::CloudAwsProfiles),
            "cloud.aws.begin" => Some(ProductMethod::CloudAwsBegin),
            "cloud.aws.read" => Some(ProductMethod::CloudAwsRead),
            "cloud.aws.plan" => Some(ProductMethod::CloudAwsPlan),
            "cloud.aws.back" => Some(ProductMethod::CloudAwsBack),
            "cloud.aws.approve" => Some(ProductMethod::CloudAwsApprove),
            "cloud.aws.remove" => Some(ProductMethod::CloudAwsRemove),
            "cloud.aws.again" => Some(ProductMethod::CloudAwsAgain),
            "cloud.aws.close" => Some(ProductMethod::CloudAwsClose),
            "cloud.aws.gateway" => Some(ProductMethod::CloudAwsGateway),
            "cloud.boxes.list" => Some(ProductMethod::CloudBoxesList),
            "cloud.boxes.create" => Some(ProductMethod::CloudBoxesCreate),
            "cloud.boxes.ensure" => Some(ProductMethod::CloudBoxesEnsure),
            "cloud.boxes.wake" => Some(ProductMethod::CloudBoxesWake),
            "cloud.boxes.sleep" => Some(ProductMethod::CloudBoxesSleep),
            "cloud.boxes.rename" => Some(ProductMethod::CloudBoxesRename),
            "cloud.boxes.delete" => Some(ProductMethod::CloudBoxesDelete),
            "cloud.boxes.remove" => Some(ProductMethod::CloudBoxesRemove),
            "conversation.webhook.cursor" => Some(ProductMethod::ConversationWebhookCursor),
            "conversation.webhook.reset" => Some(ProductMethod::ConversationWebhookReset),
            "conversation.resetSandbox" => Some(ProductMethod::ConversationResetSandbox),
            "voice.status" => Some(ProductMethod::VoiceStatus),
            "voice.saveKey" => Some(ProductMethod::VoiceSaveKey),
            "voice.forgetKey" => Some(ProductMethod::VoiceForgetKey),
            "voice.startCall" => Some(ProductMethod::VoiceStartCall),
            "voice.read" => Some(ProductMethod::VoiceRead),
            "voice.renewCall" => Some(ProductMethod::VoiceRenewCall),
            "voice.endCall" => Some(ProductMethod::VoiceEndCall),
            "terminal.open" => Some(ProductMethod::TerminalOpen),
            "terminal.list" => Some(ProductMethod::TerminalList),
            "terminal.attach" => Some(ProductMethod::TerminalAttach),
            "terminal.focus" => Some(ProductMethod::TerminalFocus),
            "terminal.fit" => Some(ProductMethod::TerminalFit),
            "terminal.detach" => Some(ProductMethod::TerminalDetach),
            "terminal.input" => Some(ProductMethod::TerminalInput),
            "terminal.history" => Some(ProductMethod::TerminalHistory),
            "terminal.read" => Some(ProductMethod::TerminalRead),
            "terminal.close" => Some(ProductMethod::TerminalClose),
            "terminal.rename" => Some(ProductMethod::TerminalRename),
            "terminal.resumeSettings" => Some(ProductMethod::TerminalResumeSettings),
            "terminal.setResumeSettings" => Some(ProductMethod::TerminalSetResumeSettings),
            "terminal.forgetSaved" => Some(ProductMethod::TerminalForgetSaved),
            "issue.create" => Some(ProductMethod::IssueCreate),
            "issue.list" => Some(ProductMethod::IssueList),
            "issue.read" => Some(ProductMethod::IssueRead),
            "issue.slot" => Some(ProductMethod::IssueSlot),
            "issue.slotCall" => Some(ProductMethod::IssueSlotCall),
            "issue.slotClose" => Some(ProductMethod::IssueSlotClose),
            "issue.readText" => Some(ProductMethod::IssueReadText),
            "issue.update" => Some(ProductMethod::IssueUpdate),
            "issue.setStatus" => Some(ProductMethod::IssueSetStatus),
            "issue.handOff" => Some(ProductMethod::IssueHandOff),
            "issue.setHelper" => Some(ProductMethod::IssueSetHelper),
            "issue.comment" => Some(ProductMethod::IssueComment),
            "issue.linkExternal" => Some(ProductMethod::IssueLinkExternal),
            "changes.read" => Some(ProductMethod::ChangesRead),
            "changes.file" => Some(ProductMethod::ChangesFile),
            "changes.guide.read" => Some(ProductMethod::ChangesGuideRead),
            "changes.guide.set" => Some(ProductMethod::ChangesGuideSet),
            "issue.readSource" => Some(ProductMethod::IssueReadSource),
            "issue.setSource" => Some(ProductMethod::IssueSetSource),
            "issue.sync" => Some(ProductMethod::IssueSync),
            "issue.readGithub" => Some(ProductMethod::IssueReadGithub),
            "issue.follow" => Some(ProductMethod::IssueFollow),
            "issue.children" => Some(ProductMethod::IssueChildren),
            "share.grant" => Some(ProductMethod::ShareGrant),
            "share.revoke" => Some(ProductMethod::ShareRevoke),
            "share.list" => Some(ProductMethod::ShareList),
            "share.received" => Some(ProductMethod::ShareReceived),
            "share.chats" => Some(ProductMethod::ShareChats),
            "share.candidates" => Some(ProductMethod::ShareCandidates),
            "org.keys" => Some(ProductMethod::OrgKeys),
            "org.attestGateway" => Some(ProductMethod::OrgAttestGateway),
            "org.attestSession" => Some(ProductMethod::OrgAttestSession),
            "share.offer" => Some(ProductMethod::ShareOffer),
            "share.offerRevoke" => Some(ProductMethod::ShareOfferRevoke),
            "share.offers" => Some(ProductMethod::ShareOffers),
            "org.link" => Some(ProductMethod::OrgLink),
            "org.gatewayProof" => Some(ProductMethod::OrgGatewayProof),
            "org.unlink" => Some(ProductMethod::OrgUnlink),
            "enterprise.status" => Some(ProductMethod::EnterpriseStatus),
            "enterprise.leave" => Some(ProductMethod::EnterpriseLeave),
            "enterprise.inspectInvite" => Some(ProductMethod::EnterpriseInspectInvite),
            "enterprise.join" => Some(ProductMethod::EnterpriseJoin),
            "enterprise.repin" => Some(ProductMethod::EnterpriseRepin),
            "enterprise.invites" => Some(ProductMethod::EnterpriseInvites),
            "enterprise.prepareAdmin" => Some(ProductMethod::EnterprisePrepareAdmin),
            "enterprise.invite" => Some(ProductMethod::EnterpriseInvite),
            "enterprise.withdrawInvite" => Some(ProductMethod::EnterpriseWithdrawInvite),
            "enterprise.removeOrg" => Some(ProductMethod::EnterpriseRemoveOrg),
            "enterprise.setPolicy" => Some(ProductMethod::EnterpriseSetPolicy),
            "enterprise.setIdentity" => Some(ProductMethod::EnterpriseSetIdentity),
            "enterprise.admins.set" => Some(ProductMethod::EnterpriseAdminsSet),
            "enterprise.person.rename" => Some(ProductMethod::EnterprisePersonRename),
            "enterprise.person.suspend" => Some(ProductMethod::EnterprisePersonSuspend),
            "enterprise.person.remove" => Some(ProductMethod::EnterprisePersonRemove),
            "enterprise.person.restore" => Some(ProductMethod::EnterprisePersonRestore),
            "enterprise.people" => Some(ProductMethod::EnterprisePeople),
            "org.policy.get" => Some(ProductMethod::OrgPolicyGet),
            "org.policy.set" => Some(ProductMethod::OrgPolicySet),
            "directory.search" => Some(ProductMethod::DirectorySearch),
            "directory.teams" => Some(ProductMethod::DirectoryTeams),
            "org.linkStatus" => Some(ProductMethod::OrgLinkStatus),
            "guest.refresh" => Some(ProductMethod::GuestRefresh),
            "guest.key" => Some(ProductMethod::GuestKey),
            "guest.dial" => Some(ProductMethod::GuestDial),
            "guest.hangUp" => Some(ProductMethod::GuestHangUp),
            "visitor.statement" => Some(ProductMethod::VisitorStatement),
            "budget.list" => Some(ProductMethod::BudgetList),
            "budget.set" => Some(ProductMethod::BudgetSet),
            "budget.remove" => Some(ProductMethod::BudgetRemove),
            "modelUsage.list" => Some(ProductMethod::ModelUsageList),
            "usage.summary" => Some(ProductMethod::UsageSummary),
            "modelAccount.get" => Some(ProductMethod::ModelAccountGet),
            "modelAccount.setKey" => Some(ProductMethod::ModelAccountSetKey),
            "modelAccount.clearKey" => Some(ProductMethod::ModelAccountClearKey),
            "profile.list" => Some(ProductMethod::ProfileList),
            "profile.save" => Some(ProductMethod::ProfileSave),
            "profile.remove" => Some(ProductMethod::ProfileRemove),
            "profile.attachConnector" => Some(ProductMethod::ProfileAttachConnector),
            "profile.detachConnector" => Some(ProductMethod::ProfileDetachConnector),
            "connector.list" => Some(ProductMethod::ConnectorList),
            "connector.create" => Some(ProductMethod::ConnectorCreate),
            "connector.remove" => Some(ProductMethod::ConnectorRemove),
            "conversation.setProfile" => Some(ProductMethod::ConversationSetProfile),
            "connector.authorize" => Some(ProductMethod::ConnectorAuthorize),
            "connector.revoke" => Some(ProductMethod::ConnectorRevoke),
            "githubApp.read" => Some(ProductMethod::GithubAppRead),
            "githubApp.register" => Some(ProductMethod::GithubAppRegister),
            "nessaCloud.status" => Some(ProductMethod::NessaCloudStatus),
            "nessaCloud.signIn" => Some(ProductMethod::NessaCloudSignIn),
            "nessaCloud.cancelSignIn" => Some(ProductMethod::NessaCloudCancelSignIn),
            "nessaCloud.disconnect" => Some(ProductMethod::NessaCloudDisconnect),
            "nessaCloudHooks.list" => Some(ProductMethod::NessaCloudHooksList),
            "nessaCloudHooks.create" => Some(ProductMethod::NessaCloudHooksCreate),
            "nessaCloudHooks.setSigningSecret" => {
                Some(ProductMethod::NessaCloudHooksSetSigningSecret)
            }
            "nessaCloudHooks.revoke" => Some(ProductMethod::NessaCloudHooksRevoke),
            "nessaCloudHooks.deadLetters" => Some(ProductMethod::NessaCloudHooksDeadLetters),
            "nessaCloudHooks.dismissDeadLetter" => {
                Some(ProductMethod::NessaCloudHooksDismissDeadLetter)
            }
            "artifact.create" => Some(ProductMethod::ArtifactCreate),
            "artifact.rename" => Some(ProductMethod::ArtifactRename),
            "artifact.move" => Some(ProductMethod::ArtifactMove),
            "artifact.delete" => Some(ProductMethod::ArtifactDelete),
            "artifact.chats" => Some(ProductMethod::ArtifactChats),
            "artifact.link" => Some(ProductMethod::ArtifactLink),
            "artifact.unlink" => Some(ProductMethod::ArtifactUnlink),
            "artifact.follow" => Some(ProductMethod::ArtifactFollow),
            "folder.list" => Some(ProductMethod::FolderList),
            "folder.create" => Some(ProductMethod::FolderCreate),
            "folder.rename" => Some(ProductMethod::FolderRename),
            "folder.move" => Some(ProductMethod::FolderMove),
            "folder.delete" => Some(ProductMethod::FolderDelete),
            "doc.join" => Some(ProductMethod::DocJoin),
            "doc.keep" => Some(ProductMethod::DocKeep),
            "doc.personKey" => Some(ProductMethod::DocPersonKey),
            "doc.part" => Some(ProductMethod::DocPart),
            "doc.change" => Some(ProductMethod::DocChange),
            "doc.presence" => Some(ProductMethod::DocPresence),
            "doc.done" => Some(ProductMethod::DocDone),
            "doc.leave" => Some(ProductMethod::DocLeave),
            "page.list" => Some(ProductMethod::PageList),
            "page.find" => Some(ProductMethod::PageFind),
            "page.read" => Some(ProductMethod::PageRead),
            "page.releases" => Some(ProductMethod::PageReleases),
            "page.saves" => Some(ProductMethod::PageSaves),
            "page.visits" => Some(ProductMethod::PageVisits),
            "page.publish" => Some(ProductMethod::PagePublish),
            "page.restore" => Some(ProductMethod::PageRestore),
            "page.restoreSave" => Some(ProductMethod::PageRestoreSave),
            "page.setAccess" => Some(ProductMethod::PageSetAccess),
            "page.replaceLink" => Some(ProductMethod::PageReplaceLink),
            "page.setOptions" => Some(ProductMethod::PageSetOptions),
            "page.setLive" => Some(ProductMethod::PageSetLive),
            "page.setServerUnlock" => Some(ProductMethod::PageSetServerUnlock),
            "page.takeDown" => Some(ProductMethod::PageTakeDown),
            "page.delete" => Some(ProductMethod::PageDelete),
            "page.invite" => Some(ProductMethod::PageInvite),
            "page.setRole" => Some(ProductMethod::PageSetRole),
            "page.removePerson" => Some(ProductMethod::PageRemovePerson),
            "page.publishDraft" => Some(ProductMethod::PagePublishDraft),
            "page.closeDraft" => Some(ProductMethod::PageCloseDraft),
            "page.people" => Some(ProductMethod::PagePeople),
            "page.copy" => Some(ProductMethod::PageCopy),
            "page.checkOut" => Some(ProductMethod::PageCheckOut),
            "page.standing" => Some(ProductMethod::PageStanding),
            "copies.status" => Some(ProductMethod::CopiesStatus),
            "copies.set" => Some(ProductMethod::CopiesSet),
            "copies.setArtifact" => Some(ProductMethod::CopiesSetArtifact),
            "copies.computers" => Some(ProductMethod::CopiesComputers),
            "copies.list" => Some(ProductMethod::CopiesList),
            "copies.find" => Some(ProductMethod::CopiesFind),
            "copies.read" => Some(ProductMethod::CopiesRead),
            "accountKey.status" => Some(ProductMethod::AccountKeyStatus),
            "accountKey.create" => Some(ProductMethod::AccountKeyCreate),
            "accountKey.requestApproval" => Some(ProductMethod::AccountKeyRequestApproval),
            "accountKey.confirmRequest" => Some(ProductMethod::AccountKeyConfirmRequest),
            "accountKey.cancelRequest" => Some(ProductMethod::AccountKeyCancelRequest),
            "accountKey.approvals" => Some(ProductMethod::AccountKeyApprovals),
            "accountKey.approve" => Some(ProductMethod::AccountKeyApprove),
            "accountKey.deny" => Some(ProductMethod::AccountKeyDeny),
            "accountKey.recover" => Some(ProductMethod::AccountKeyRecover),
            "accountKey.devices" => Some(ProductMethod::AccountKeyDevices),
            "accountKey.removeDevice" => Some(ProductMethod::AccountKeyRemoveDevice),
            "accountKey.signOutDevice" => Some(ProductMethod::AccountKeySignOutDevice),
            "accountKey.replaceCode" => Some(ProductMethod::AccountKeyReplaceCode),
            "accountKey.acceptReplaced" => Some(ProductMethod::AccountKeyAcceptReplaced),
            "accountKey.setServerAccess" => Some(ProductMethod::AccountKeySetServerAccess),
            "accountKey.unlocks" => Some(ProductMethod::AccountKeyUnlocks),
            "nessaCloud.usage" => Some(ProductMethod::NessaCloudUsage),
            "compute.accounts" => Some(ProductMethod::ComputeAccounts),
            "compute.connect" => Some(ProductMethod::ComputeConnect),
            "compute.disconnect" => Some(ProductMethod::ComputeDisconnect),
            "compute.prices" => Some(ProductMethod::ComputePrices),
            "compute.offers" => Some(ProductMethod::ComputeOffers),
            "compute.groups" => Some(ProductMethod::ComputeGroups),
            "compute.group" => Some(ProductMethod::ComputeGroup),
            "compute.start" => Some(ProductMethod::ComputeStart),
            "compute.stop" => Some(ProductMethod::ComputeStop),
            "compute.addresses" => Some(ProductMethod::ComputeAddresses),
            "compute.run" => Some(ProductMethod::ComputeRun),
            "compute.startJob" => Some(ProductMethod::ComputeStartJob),
            "compute.readJob" => Some(ProductMethod::ComputeReadJob),
            "compute.stopJob" => Some(ProductMethod::ComputeStopJob),
            _ => None,
        }
    }

    pub const fn as_str(self) -> &'static str {
        match self {
            ProductMethod::SessionAuthenticate => "session.authenticate",
            ProductMethod::AuthSession => "auth.session",
            ProductMethod::SessionRefresh => "session.refresh",
            ProductMethod::ServerHealth => "server.health",
            ProductMethod::ServerReach => "server.reach",
            ProductMethod::ProvidersCloseIssue => "providers.closeIssue",
            ProductMethod::ProvidersProbe => "providers.probe",
            ProductMethod::ServerActivity => "server.activity",
            ProductMethod::ServerDrain => "server.drain",
            ProductMethod::ServerReopen => "server.reopen",
            ProductMethod::CredentialIssue => "credential.issue",
            ProductMethod::CredentialIssueWindow => "credential.issueWindow",
            ProductMethod::CredentialList => "credential.list",
            ProductMethod::CredentialRevoke => "credential.revoke",
            ProductMethod::GroupList => "group.list",
            ProductMethod::GroupMembers => "group.members",
            ProductMethod::GroupCreate => "group.create",
            ProductMethod::PersonRename => "person.rename",
            ProductMethod::PersonMembership => "person.membership",
            ProductMethod::PersonInvite => "person.invite",
            ProductMethod::PersonInvites => "person.invites",
            ProductMethod::PersonWithdrawInvite => "person.withdrawInvite",
            ProductMethod::PersonRemove => "person.remove",
            ProductMethod::PersonRestore => "person.restore",
            ProductMethod::PersonSetRole => "person.setRole",
            ProductMethod::GroupRename => "group.rename",
            ProductMethod::GroupMove => "group.move",
            ProductMethod::GroupDelete => "group.delete",
            ProductMethod::GroupAddMember => "group.addMember",
            ProductMethod::GroupRemoveMember => "group.removeMember",
            ProductMethod::BrowserLoginCode => "browser.loginCode",
            ProductMethod::ConversationCreate => "conversation.create",
            ProductMethod::ConversationRead => "conversation.read",
            ProductMethod::ConversationRecordsHead => "conversation.recordsHead",
            ProductMethod::ConversationRecordsPage => "conversation.recordsPage",
            ProductMethod::ConversationList => "conversation.list",
            ProductMethod::ConversationObserve => "conversation.observe",
            ProductMethod::ConversationSend => "conversation.send",
            ProductMethod::ConversationSteer => "conversation.steer",
            ProductMethod::ConversationRemove => "conversation.remove",
            ProductMethod::ConversationStop => "conversation.stop",
            ProductMethod::ConversationReceipt => "conversation.receipt",
            ProductMethod::ConversationMessage => "conversation.message",
            ProductMethod::ConversationMessageStatus => "conversation.messageStatus",
            ProductMethod::ConversationAnswer => "conversation.answer",
            ProductMethod::ConversationPermissionReview => "conversation.permissionReview",
            ProductMethod::ConversationQuestionReview => "conversation.questionReview",
            ProductMethod::ConversationAnswerQuestion => "conversation.answerQuestion",
            ProductMethod::ConversationCancel => "conversation.cancel",
            ProductMethod::ConversationClose => "conversation.close",
            ProductMethod::ConversationArchive => "conversation.archive",
            ProductMethod::ConversationUnarchive => "conversation.unarchive",
            ProductMethod::ConversationRename => "conversation.rename",
            ProductMethod::ConversationDecisions => "conversation.decisions",
            ProductMethod::ConversationPauseAutoPick => "conversation.pauseAutoPick",
            ProductMethod::DecisionExplain => "decision.explain",
            ProductMethod::DecisionLog => "decision.log",
            ProductMethod::DecisionOverview => "decision.overview",
            ProductMethod::DecisionHelperSettings => "decision.helperSettings",
            ProductMethod::DecisionSetHelper => "decision.setHelper",
            ProductMethod::DecisionHelperQueue => "decision.helperQueue",
            ProductMethod::DecisionShowAnyway => "decision.showAnyway",
            ProductMethod::DecisionForgetNote => "decision.forgetNote",
            ProductMethod::ProjectRules => "project.rules",
            ProductMethod::RuleChange => "rule.change",
            ProductMethod::ConversationDelete => "conversation.delete",
            ProductMethod::ConversationReorder => "conversation.reorder",
            ProductMethod::ArtifactRead => "artifact.read",
            ProductMethod::ArtifactGet => "artifact.get",
            ProductMethod::ArtifactVersions => "artifact.versions",
            ProductMethod::ArtifactLibrary => "artifact.library",
            ProductMethod::ArtifactOpened => "artifact.opened",
            ProductMethod::ArtifactRevise => "artifact.revise",
            ProductMethod::ArtifactSave => "artifact.save",
            ProductMethod::TabOpen => "tab.open",
            ProductMethod::RecordList => "record.list",
            ProductMethod::RecordRead => "record.read",
            ProductMethod::RecordWrite => "record.write",
            ProductMethod::RecordDelete => "record.delete",
            ProductMethod::ReferenceOpen => "reference.open",
            ProductMethod::ArtifactComments => "artifact.comments",
            ProductMethod::ArtifactReplies => "artifact.replies",
            ProductMethod::ArtifactComment => "artifact.comment",
            ProductMethod::ArtifactReply => "artifact.reply",
            ProductMethod::ArtifactResolve => "artifact.resolve",
            ProductMethod::AttachmentBegin => "attachment.begin",
            ProductMethod::AttachmentWrite => "attachment.write",
            ProductMethod::AgentAccountList => "agentAccount.list",
            ProductMethod::AgentAccountAdd => "agentAccount.add",
            ProductMethod::AgentAccountRename => "agentAccount.rename",
            ProductMethod::AgentAccountSetDefault => "agentAccount.setDefault",
            ProductMethod::AgentAccountSetKey => "agentAccount.setKey",
            ProductMethod::AgentAccountRemove => "agentAccount.remove",
            ProductMethod::AgentAccountSignInCommand => "agentAccount.signInCommand",
            ProductMethod::AwayKeyList => "awayKey.list",
            ProductMethod::AwayKeySave => "awayKey.save",
            ProductMethod::AwayKeyForget => "awayKey.forget",
            ProductMethod::AwayKeyLend => "awayKey.lend",
            ProductMethod::AgentsList => "agents.list",
            ProductMethod::AgentsDescribe => "agents.describe",
            ProductMethod::AgentsApplyLaunchSources => "agents.applyLaunchSources",
            ProductMethod::AgentsSetLaunchSource => "agents.setLaunchSource",
            ProductMethod::AgentsSetNativeHooks => "agents.setNativeHooks",
            ProductMethod::AgentsFollow => "agents.follow",
            ProductMethod::FollowsStop => "follows.stop",
            ProductMethod::AgentsRuntimeStatus => "agents.runtimeStatus",
            ProductMethod::AgentsRecheckRuntimes => "agents.recheckRuntimes",
            ProductMethod::AgentsSetExecutablePath => "agents.setExecutablePath",
            ProductMethod::AgentsSetEnabled => "agents.setEnabled",
            ProductMethod::ConversationSetApprovalMode => "conversation.setApprovalMode",
            ProductMethod::ConversationSetUsageLimitAutoContinue => {
                "conversation.setUsageLimitAutoContinue"
            }
            ProductMethod::ConversationCatalogueHead => "conversation.catalogueHead",
            ProductMethod::ConversationCatalogueManifest => "conversation.catalogueManifest",
            ProductMethod::ConversationCatalogueResolve => "conversation.catalogueResolve",
            ProductMethod::McpCallTool => "mcp.callTool",
            ProductMethod::McpReadResource => "mcp.readResource",
            ProductMethod::McpReleaseApp => "mcp.releaseApp",
            ProductMethod::McpSendMessage => "mcp.sendMessage",
            ProductMethod::McpUpdateModelContext => "mcp.updateModelContext",
            ProductMethod::McpServersList => "mcpServers.list",
            ProductMethod::McpServersSave => "mcpServers.save",
            ProductMethod::McpServersRemove => "mcpServers.remove",
            ProductMethod::McpServersInspect => "mcpServers.inspect",
            ProductMethod::McpServersAuthorize => "mcpServers.authorize",
            ProductMethod::McpServersRevoke => "mcpServers.revoke",
            ProductMethod::AppsTrusted => "apps.trusted",
            ProductMethod::AppsUntrust => "apps.untrust",
            ProductMethod::AppsStarter => "apps.starter",
            ProductMethod::AppsReview => "apps.review",
            ProductMethod::AppsInstall => "apps.install",
            ProductMethod::AppsUpdate => "apps.update",
            ProductMethod::AppsInstalled => "apps.installed",
            ProductMethod::AppsRead => "apps.read",
            ProductMethod::AppsCatalogue => "apps.catalogue",
            ProductMethod::AppsCatalogueRead => "apps.catalogueRead",
            ProductMethod::AppsUninstall => "apps.uninstall",
            ProductMethod::AppsApproveVersion => "apps.approveVersion",
            ProductMethod::AppsBlockSource => "apps.blockSource",
            ProductMethod::AppsSetMounted => "apps.setMounted",
            ProductMethod::AppsPermissions => "apps.permissions",
            ProductMethod::AppsSetPermission => "apps.setPermission",
            ProductMethod::AppsIssueCredential => "apps.issueCredential",
            ProductMethod::AppsRevokeCredentials => "apps.revokeCredentials",
            ProductMethod::AppsStop => "apps.stop",
            ProductMethod::AppsTransferBegin => "apps.transferBegin",
            ProductMethod::AppsTransferWrite => "apps.transferWrite",
            ProductMethod::AppsTransferRead => "apps.transferRead",
            ProductMethod::PhoneEndpoint => "phone.endpoint",
            ProductMethod::PhoneAuthorize => "phone.authorize",
            ProductMethod::PhoneStatus => "phone.status",
            ProductMethod::PairingCreate => "pairing.create",
            ProductMethod::PairingPending => "pairing.pending",
            ProductMethod::PairingStatus => "pairing.status",
            ProductMethod::PairingApprove => "pairing.approve",
            ProductMethod::PairingDeny => "pairing.deny",
            ProductMethod::PairingCancel => "pairing.cancel",
            ProductMethod::PairingSetLinking => "pairing.setLinking",
            ProductMethod::PairingSetTunnel => "pairing.setTunnel",
            ProductMethod::PairingTunnel => "pairing.tunnel",
            ProductMethod::GithubLiveEvents => "github.liveEvents",
            ProductMethod::GithubStatus => "github.status",
            ProductMethod::GithubConnect => "github.connect",
            ProductMethod::DevicesList => "devices.list",
            ProductMethod::GithubCancel => "github.cancel",
            ProductMethod::GithubDisconnect => "github.disconnect",
            ProductMethod::GithubRepositories => "github.repositories",
            ProductMethod::GithubFeed => "github.feed",
            ProductMethod::GithubComments => "github.comments",
            ProductMethod::GithubAddComment => "github.addComment",
            ProductMethod::GithubReactComment => "github.reactComment",
            ProductMethod::GithubUnreactComment => "github.unreactComment",
            ProductMethod::PeerEnroll => "peer.enroll",
            ProductMethod::PeerList => "peer.list",
            ProductMethod::PeerForget => "peer.forget",
            ProductMethod::PeerRelay => "peer.relay",
            ProductMethod::PeerFollow => "peer.follow",
            ProductMethod::RemoteList => "remote.list",
            ProductMethod::RemoteAdd => "remote.add",
            ProductMethod::RemoteRemove => "remote.remove",
            ProductMethod::RemoteCredential => "remote.credential",
            ProductMethod::GrantsFollow => "grants.follow",
            ProductMethod::ConversationSubscribe => "conversation.subscribe",
            ProductMethod::ConversationFollowList => "conversation.followList",
            ProductMethod::ConversationUnsubscribe => "conversation.unsubscribe",
            ProductMethod::ConversationShare => "conversation.share",
            ProductMethod::ConversationUnshare => "conversation.unshare",
            ProductMethod::ConversationShares => "conversation.shares",
            ProductMethod::DirectoryShare => "directory.share",
            ProductMethod::DirectoryRevoke => "directory.revoke",
            ProductMethod::DirectoryGrants => "directory.grants",
            ProductMethod::ConversationPermissionRules => "conversation.permissionRules",
            ProductMethod::ConversationRevokePermissionRule => "conversation.revokePermissionRule",
            ProductMethod::WorkspacePublish => "workspace.publish",
            ProductMethod::WorkspaceAnswer => "workspace.answer",
            ProductMethod::WorkspaceRead => "workspace.read",
            ProductMethod::WorkspaceArrange => "workspace.arrange",
            ProductMethod::WorkspaceClosePane => "workspace.closePane",
            ProductMethod::ChannelCreate => "channel.create",
            ProductMethod::OwnerTransfer => "owner.transfer",
            ProductMethod::OwnerChoices => "owner.choices",
            ProductMethod::OwnerPeople => "owner.people",
            ProductMethod::ChannelList => "channel.list",
            ProductMethod::ChannelSetCoordinator => "channel.setCoordinator",
            ProductMethod::ChannelSetDefaults => "channel.setDefaults",
            ProductMethod::ChannelSetHome => "channel.setHome",
            ProductMethod::ChannelFolderPack => "channel.folderPack",
            ProductMethod::ChannelFolderRead => "channel.folderRead",
            ProductMethod::ChannelIcon => "channel.icon",
            ProductMethod::ChannelFolderSeed => "channel.folderSeed",
            ProductMethod::ReplyStyleRead => "replyStyle.read",
            ProductMethod::ReplyStyleSet => "replyStyle.set",
            ProductMethod::ConversationSubscribeEvents => "conversation.subscribeEvents",
            ProductMethod::ConversationReadEarlier => "conversation.readEarlier",
            ProductMethod::ConversationWhoami => "conversation.whoami",
            ProductMethod::ConversationReadTranscript => "conversation.readTranscript",
            ProductMethod::ConversationSearchTranscript => "conversation.searchTranscript",
            ProductMethod::ConversationReadAttachment => "conversation.readAttachment",
            ProductMethod::ConversationPeek => "conversation.peek",
            ProductMethod::ConversationSetModel => "conversation.setModel",
            ProductMethod::ConversationSwitchAgent => "conversation.switchAgent",
            ProductMethod::ConversationStartFresh => "conversation.startFresh",
            ProductMethod::ConversationFork => "conversation.fork",
            ProductMethod::VaultStatus => "vault.status",
            ProductMethod::VaultSetup => "vault.setup",
            ProductMethod::VaultUnlock => "vault.unlock",
            ProductMethod::VaultChangePassphrase => "vault.changePassphrase",
            ProductMethod::VaultMakeRecoveryCode => "vault.makeRecoveryCode",
            ProductMethod::VaultConfirmRecoveryCode => "vault.confirmRecoveryCode",
            ProductMethod::VaultUnlockWithRecoveryCode => "vault.unlockWithRecoveryCode",
            ProductMethod::VaultLock => "vault.lock",
            ProductMethod::BoatStatus => "boat.status",
            ProductMethod::BoatSave => "boat.save",
            ProductMethod::BoatSignIn => "boat.signIn",
            ProductMethod::BoatCancelSignIn => "boat.cancelSignIn",
            ProductMethod::BoatDisconnect => "boat.disconnect",
            ProductMethod::Agent37Status => "agent37.status",
            ProductMethod::Agent37Save => "agent37.save",
            ProductMethod::Agent37Disconnect => "agent37.disconnect",
            ProductMethod::CloudRead => "cloud.read",
            ProductMethod::CloudChoose => "cloud.choose",
            ProductMethod::PreviewOpen => "preview.open",
            ProductMethod::CloudAwsProfiles => "cloud.aws.profiles",
            ProductMethod::CloudAwsBegin => "cloud.aws.begin",
            ProductMethod::CloudAwsRead => "cloud.aws.read",
            ProductMethod::CloudAwsPlan => "cloud.aws.plan",
            ProductMethod::CloudAwsBack => "cloud.aws.back",
            ProductMethod::CloudAwsApprove => "cloud.aws.approve",
            ProductMethod::CloudAwsRemove => "cloud.aws.remove",
            ProductMethod::CloudAwsAgain => "cloud.aws.again",
            ProductMethod::CloudAwsClose => "cloud.aws.close",
            ProductMethod::CloudAwsGateway => "cloud.aws.gateway",
            ProductMethod::CloudBoxesList => "cloud.boxes.list",
            ProductMethod::CloudBoxesCreate => "cloud.boxes.create",
            ProductMethod::CloudBoxesEnsure => "cloud.boxes.ensure",
            ProductMethod::CloudBoxesWake => "cloud.boxes.wake",
            ProductMethod::CloudBoxesSleep => "cloud.boxes.sleep",
            ProductMethod::CloudBoxesRename => "cloud.boxes.rename",
            ProductMethod::CloudBoxesDelete => "cloud.boxes.delete",
            ProductMethod::CloudBoxesRemove => "cloud.boxes.remove",
            ProductMethod::ConversationWebhookCursor => "conversation.webhook.cursor",
            ProductMethod::ConversationWebhookReset => "conversation.webhook.reset",
            ProductMethod::ConversationResetSandbox => "conversation.resetSandbox",
            ProductMethod::VoiceStatus => "voice.status",
            ProductMethod::VoiceSaveKey => "voice.saveKey",
            ProductMethod::VoiceForgetKey => "voice.forgetKey",
            ProductMethod::VoiceStartCall => "voice.startCall",
            ProductMethod::VoiceRead => "voice.read",
            ProductMethod::VoiceRenewCall => "voice.renewCall",
            ProductMethod::VoiceEndCall => "voice.endCall",
            ProductMethod::TerminalOpen => "terminal.open",
            ProductMethod::TerminalList => "terminal.list",
            ProductMethod::TerminalAttach => "terminal.attach",
            ProductMethod::TerminalFocus => "terminal.focus",
            ProductMethod::TerminalFit => "terminal.fit",
            ProductMethod::TerminalDetach => "terminal.detach",
            ProductMethod::TerminalInput => "terminal.input",
            ProductMethod::TerminalHistory => "terminal.history",
            ProductMethod::TerminalRead => "terminal.read",
            ProductMethod::TerminalClose => "terminal.close",
            ProductMethod::TerminalRename => "terminal.rename",
            ProductMethod::TerminalResumeSettings => "terminal.resumeSettings",
            ProductMethod::TerminalSetResumeSettings => "terminal.setResumeSettings",
            ProductMethod::TerminalForgetSaved => "terminal.forgetSaved",
            ProductMethod::IssueCreate => "issue.create",
            ProductMethod::IssueList => "issue.list",
            ProductMethod::IssueRead => "issue.read",
            ProductMethod::IssueSlot => "issue.slot",
            ProductMethod::IssueSlotCall => "issue.slotCall",
            ProductMethod::IssueSlotClose => "issue.slotClose",
            ProductMethod::IssueReadText => "issue.readText",
            ProductMethod::IssueUpdate => "issue.update",
            ProductMethod::IssueSetStatus => "issue.setStatus",
            ProductMethod::IssueHandOff => "issue.handOff",
            ProductMethod::IssueSetHelper => "issue.setHelper",
            ProductMethod::IssueComment => "issue.comment",
            ProductMethod::IssueLinkExternal => "issue.linkExternal",
            ProductMethod::ChangesRead => "changes.read",
            ProductMethod::ChangesFile => "changes.file",
            ProductMethod::ChangesGuideRead => "changes.guide.read",
            ProductMethod::ChangesGuideSet => "changes.guide.set",
            ProductMethod::IssueReadSource => "issue.readSource",
            ProductMethod::IssueSetSource => "issue.setSource",
            ProductMethod::IssueSync => "issue.sync",
            ProductMethod::IssueReadGithub => "issue.readGithub",
            ProductMethod::IssueFollow => "issue.follow",
            ProductMethod::IssueChildren => "issue.children",
            ProductMethod::ShareGrant => "share.grant",
            ProductMethod::ShareRevoke => "share.revoke",
            ProductMethod::ShareList => "share.list",
            ProductMethod::ShareReceived => "share.received",
            ProductMethod::ShareChats => "share.chats",
            ProductMethod::ShareCandidates => "share.candidates",
            ProductMethod::OrgKeys => "org.keys",
            ProductMethod::OrgAttestGateway => "org.attestGateway",
            ProductMethod::OrgAttestSession => "org.attestSession",
            ProductMethod::ShareOffer => "share.offer",
            ProductMethod::ShareOfferRevoke => "share.offerRevoke",
            ProductMethod::ShareOffers => "share.offers",
            ProductMethod::OrgLink => "org.link",
            ProductMethod::OrgGatewayProof => "org.gatewayProof",
            ProductMethod::OrgUnlink => "org.unlink",
            ProductMethod::EnterpriseStatus => "enterprise.status",
            ProductMethod::EnterpriseLeave => "enterprise.leave",
            ProductMethod::EnterpriseInspectInvite => "enterprise.inspectInvite",
            ProductMethod::EnterpriseJoin => "enterprise.join",
            ProductMethod::EnterpriseRepin => "enterprise.repin",
            ProductMethod::EnterpriseInvites => "enterprise.invites",
            ProductMethod::EnterprisePrepareAdmin => "enterprise.prepareAdmin",
            ProductMethod::EnterpriseInvite => "enterprise.invite",
            ProductMethod::EnterpriseWithdrawInvite => "enterprise.withdrawInvite",
            ProductMethod::EnterpriseRemoveOrg => "enterprise.removeOrg",
            ProductMethod::EnterpriseSetPolicy => "enterprise.setPolicy",
            ProductMethod::EnterpriseSetIdentity => "enterprise.setIdentity",
            ProductMethod::EnterpriseAdminsSet => "enterprise.admins.set",
            ProductMethod::EnterprisePersonRename => "enterprise.person.rename",
            ProductMethod::EnterprisePersonSuspend => "enterprise.person.suspend",
            ProductMethod::EnterprisePersonRemove => "enterprise.person.remove",
            ProductMethod::EnterprisePersonRestore => "enterprise.person.restore",
            ProductMethod::EnterprisePeople => "enterprise.people",
            ProductMethod::OrgPolicyGet => "org.policy.get",
            ProductMethod::OrgPolicySet => "org.policy.set",
            ProductMethod::DirectorySearch => "directory.search",
            ProductMethod::DirectoryTeams => "directory.teams",
            ProductMethod::OrgLinkStatus => "org.linkStatus",
            ProductMethod::GuestRefresh => "guest.refresh",
            ProductMethod::GuestKey => "guest.key",
            ProductMethod::GuestDial => "guest.dial",
            ProductMethod::GuestHangUp => "guest.hangUp",
            ProductMethod::VisitorStatement => "visitor.statement",
            ProductMethod::BudgetList => "budget.list",
            ProductMethod::BudgetSet => "budget.set",
            ProductMethod::BudgetRemove => "budget.remove",
            ProductMethod::ModelUsageList => "modelUsage.list",
            ProductMethod::UsageSummary => "usage.summary",
            ProductMethod::ModelAccountGet => "modelAccount.get",
            ProductMethod::ModelAccountSetKey => "modelAccount.setKey",
            ProductMethod::ModelAccountClearKey => "modelAccount.clearKey",
            ProductMethod::ProfileList => "profile.list",
            ProductMethod::ProfileSave => "profile.save",
            ProductMethod::ProfileRemove => "profile.remove",
            ProductMethod::ProfileAttachConnector => "profile.attachConnector",
            ProductMethod::ProfileDetachConnector => "profile.detachConnector",
            ProductMethod::ConnectorList => "connector.list",
            ProductMethod::ConnectorCreate => "connector.create",
            ProductMethod::ConnectorRemove => "connector.remove",
            ProductMethod::ConversationSetProfile => "conversation.setProfile",
            ProductMethod::ConnectorAuthorize => "connector.authorize",
            ProductMethod::ConnectorRevoke => "connector.revoke",
            ProductMethod::GithubAppRead => "githubApp.read",
            ProductMethod::GithubAppRegister => "githubApp.register",
            ProductMethod::NessaCloudStatus => "nessaCloud.status",
            ProductMethod::NessaCloudSignIn => "nessaCloud.signIn",
            ProductMethod::NessaCloudCancelSignIn => "nessaCloud.cancelSignIn",
            ProductMethod::NessaCloudDisconnect => "nessaCloud.disconnect",
            ProductMethod::NessaCloudHooksList => "nessaCloudHooks.list",
            ProductMethod::NessaCloudHooksCreate => "nessaCloudHooks.create",
            ProductMethod::NessaCloudHooksSetSigningSecret => "nessaCloudHooks.setSigningSecret",
            ProductMethod::NessaCloudHooksRevoke => "nessaCloudHooks.revoke",
            ProductMethod::NessaCloudHooksDeadLetters => "nessaCloudHooks.deadLetters",
            ProductMethod::NessaCloudHooksDismissDeadLetter => "nessaCloudHooks.dismissDeadLetter",
            ProductMethod::ArtifactCreate => "artifact.create",
            ProductMethod::ArtifactRename => "artifact.rename",
            ProductMethod::ArtifactMove => "artifact.move",
            ProductMethod::ArtifactDelete => "artifact.delete",
            ProductMethod::ArtifactChats => "artifact.chats",
            ProductMethod::ArtifactLink => "artifact.link",
            ProductMethod::ArtifactUnlink => "artifact.unlink",
            ProductMethod::ArtifactFollow => "artifact.follow",
            ProductMethod::FolderList => "folder.list",
            ProductMethod::FolderCreate => "folder.create",
            ProductMethod::FolderRename => "folder.rename",
            ProductMethod::FolderMove => "folder.move",
            ProductMethod::FolderDelete => "folder.delete",
            ProductMethod::DocJoin => "doc.join",
            ProductMethod::DocKeep => "doc.keep",
            ProductMethod::DocPersonKey => "doc.personKey",
            ProductMethod::DocPart => "doc.part",
            ProductMethod::DocChange => "doc.change",
            ProductMethod::DocPresence => "doc.presence",
            ProductMethod::DocDone => "doc.done",
            ProductMethod::DocLeave => "doc.leave",
            ProductMethod::PageList => "page.list",
            ProductMethod::PageFind => "page.find",
            ProductMethod::PageRead => "page.read",
            ProductMethod::PageReleases => "page.releases",
            ProductMethod::PageSaves => "page.saves",
            ProductMethod::PageVisits => "page.visits",
            ProductMethod::PagePublish => "page.publish",
            ProductMethod::PageRestore => "page.restore",
            ProductMethod::PageRestoreSave => "page.restoreSave",
            ProductMethod::PageSetAccess => "page.setAccess",
            ProductMethod::PageReplaceLink => "page.replaceLink",
            ProductMethod::PageSetOptions => "page.setOptions",
            ProductMethod::PageSetLive => "page.setLive",
            ProductMethod::PageSetServerUnlock => "page.setServerUnlock",
            ProductMethod::PageTakeDown => "page.takeDown",
            ProductMethod::PageDelete => "page.delete",
            ProductMethod::PageInvite => "page.invite",
            ProductMethod::PageSetRole => "page.setRole",
            ProductMethod::PageRemovePerson => "page.removePerson",
            ProductMethod::PagePublishDraft => "page.publishDraft",
            ProductMethod::PageCloseDraft => "page.closeDraft",
            ProductMethod::PagePeople => "page.people",
            ProductMethod::PageCopy => "page.copy",
            ProductMethod::PageCheckOut => "page.checkOut",
            ProductMethod::PageStanding => "page.standing",
            ProductMethod::CopiesStatus => "copies.status",
            ProductMethod::CopiesSet => "copies.set",
            ProductMethod::CopiesSetArtifact => "copies.setArtifact",
            ProductMethod::CopiesComputers => "copies.computers",
            ProductMethod::CopiesList => "copies.list",
            ProductMethod::CopiesFind => "copies.find",
            ProductMethod::CopiesRead => "copies.read",
            ProductMethod::AccountKeyStatus => "accountKey.status",
            ProductMethod::AccountKeyCreate => "accountKey.create",
            ProductMethod::AccountKeyRequestApproval => "accountKey.requestApproval",
            ProductMethod::AccountKeyConfirmRequest => "accountKey.confirmRequest",
            ProductMethod::AccountKeyCancelRequest => "accountKey.cancelRequest",
            ProductMethod::AccountKeyApprovals => "accountKey.approvals",
            ProductMethod::AccountKeyApprove => "accountKey.approve",
            ProductMethod::AccountKeyDeny => "accountKey.deny",
            ProductMethod::AccountKeyRecover => "accountKey.recover",
            ProductMethod::AccountKeyDevices => "accountKey.devices",
            ProductMethod::AccountKeyRemoveDevice => "accountKey.removeDevice",
            ProductMethod::AccountKeySignOutDevice => "accountKey.signOutDevice",
            ProductMethod::AccountKeyReplaceCode => "accountKey.replaceCode",
            ProductMethod::AccountKeyAcceptReplaced => "accountKey.acceptReplaced",
            ProductMethod::AccountKeySetServerAccess => "accountKey.setServerAccess",
            ProductMethod::AccountKeyUnlocks => "accountKey.unlocks",
            ProductMethod::NessaCloudUsage => "nessaCloud.usage",
            ProductMethod::ComputeAccounts => "compute.accounts",
            ProductMethod::ComputeConnect => "compute.connect",
            ProductMethod::ComputeDisconnect => "compute.disconnect",
            ProductMethod::ComputePrices => "compute.prices",
            ProductMethod::ComputeOffers => "compute.offers",
            ProductMethod::ComputeGroups => "compute.groups",
            ProductMethod::ComputeGroup => "compute.group",
            ProductMethod::ComputeStart => "compute.start",
            ProductMethod::ComputeStop => "compute.stop",
            ProductMethod::ComputeAddresses => "compute.addresses",
            ProductMethod::ComputeRun => "compute.run",
            ProductMethod::ComputeStartJob => "compute.startJob",
            ProductMethod::ComputeReadJob => "compute.readJob",
            ProductMethod::ComputeStopJob => "compute.stopJob",
        }
    }

    pub const fn grant(self) -> Option<&'static str> {
        match self {
            ProductMethod::SessionAuthenticate => None,
            ProductMethod::AuthSession => None,
            ProductMethod::SessionRefresh => None,
            ProductMethod::ServerHealth => Some("machines.read"),
            ProductMethod::ServerReach => Some("machines.read"),
            ProductMethod::ProvidersCloseIssue => Some("issues.change"),
            ProductMethod::ProvidersProbe => Some("issues.manage"),
            ProductMethod::ServerActivity => Some("machines.manage"),
            ProductMethod::ServerDrain => Some("machines.manage"),
            ProductMethod::ServerReopen => Some("machines.manage"),
            ProductMethod::CredentialIssue => Some("organization.manage"),
            ProductMethod::CredentialIssueWindow => Some("organization.manage"),
            ProductMethod::CredentialList => Some("organization.manage"),
            ProductMethod::CredentialRevoke => Some("organization.manage"),
            ProductMethod::GroupList => Some("organization.manage"),
            ProductMethod::GroupMembers => Some("organization.manage"),
            ProductMethod::GroupCreate => Some("organization.manage"),
            ProductMethod::PersonRename => Some("organization.manage"),
            ProductMethod::PersonMembership => Some("organization.manage"),
            ProductMethod::PersonInvite => Some("organization.manage"),
            ProductMethod::PersonInvites => Some("organization.manage"),
            ProductMethod::PersonWithdrawInvite => Some("organization.manage"),
            ProductMethod::PersonRemove => Some("organization.manage"),
            ProductMethod::PersonRestore => Some("organization.manage"),
            ProductMethod::PersonSetRole => Some("organization.manage"),
            ProductMethod::GroupRename => Some("organization.manage"),
            ProductMethod::GroupMove => Some("organization.manage"),
            ProductMethod::GroupDelete => Some("organization.manage"),
            ProductMethod::GroupAddMember => Some("organization.manage"),
            ProductMethod::GroupRemoveMember => Some("organization.manage"),
            ProductMethod::BrowserLoginCode => Some("organization.manage"),
            ProductMethod::ConversationCreate => Some("sessions.change"),
            ProductMethod::ConversationRead => Some("sessions.read"),
            ProductMethod::ConversationRecordsHead => Some("sessions.history"),
            ProductMethod::ConversationRecordsPage => Some("sessions.history"),
            ProductMethod::ConversationList => Some("sessions.read"),
            ProductMethod::ConversationObserve => Some("sessions.read"),
            ProductMethod::ConversationSend => Some("sessions.change"),
            ProductMethod::ConversationSteer => Some("sessions.change"),
            ProductMethod::ConversationRemove => Some("sessions.change"),
            ProductMethod::ConversationStop => Some("sessions.change"),
            ProductMethod::ConversationReceipt => Some("sessions.read"),
            ProductMethod::ConversationMessage => Some("sessions.change"),
            ProductMethod::ConversationMessageStatus => Some("sessions.read"),
            ProductMethod::ConversationAnswer => Some("sessions.change"),
            ProductMethod::ConversationPermissionReview => Some("sessions.read"),
            ProductMethod::ConversationQuestionReview => Some("sessions.read"),
            ProductMethod::ConversationAnswerQuestion => Some("sessions.change"),
            ProductMethod::ConversationCancel => Some("sessions.change"),
            ProductMethod::ConversationClose => Some("sessions.change"),
            ProductMethod::ConversationArchive => Some("sessions.change"),
            ProductMethod::ConversationUnarchive => Some("sessions.change"),
            ProductMethod::ConversationRename => Some("sessions.change"),
            ProductMethod::ConversationDecisions => Some("sessions.read"),
            ProductMethod::ConversationPauseAutoPick => Some("sessions.change"),
            ProductMethod::DecisionExplain => Some("sessions.change"),
            ProductMethod::DecisionLog => Some("sessions.read"),
            ProductMethod::DecisionOverview => Some("sessions.read"),
            ProductMethod::DecisionHelperSettings => Some("sessions.read"),
            ProductMethod::DecisionSetHelper => Some("sessions.change"),
            ProductMethod::DecisionHelperQueue => Some("sessions.read"),
            ProductMethod::DecisionShowAnyway => Some("sessions.change"),
            ProductMethod::DecisionForgetNote => Some("sessions.change"),
            ProductMethod::ProjectRules => Some("projects.read"),
            ProductMethod::RuleChange => Some("projects.change"),
            ProductMethod::ConversationDelete => Some("sessions.change"),
            ProductMethod::ConversationReorder => Some("sessions.change"),
            ProductMethod::ArtifactRead => Some("artifacts.read"),
            ProductMethod::ArtifactGet => Some("artifacts.read"),
            ProductMethod::ArtifactVersions => Some("artifacts.read"),
            ProductMethod::ArtifactLibrary => Some("artifacts.read"),
            ProductMethod::ArtifactOpened => Some("artifacts.read"),
            ProductMethod::ArtifactRevise => Some("artifacts.change"),
            ProductMethod::ArtifactSave => Some("artifacts.change"),
            ProductMethod::TabOpen => Some("window.change"),
            ProductMethod::RecordList => Some("records.read"),
            ProductMethod::RecordRead => Some("records.read"),
            ProductMethod::RecordWrite => Some("records.change"),
            ProductMethod::RecordDelete => Some("records.change"),
            ProductMethod::ReferenceOpen => Some("window.change"),
            ProductMethod::ArtifactComments => Some("artifacts.read"),
            ProductMethod::ArtifactReplies => Some("artifacts.read"),
            ProductMethod::ArtifactComment => Some("artifacts.change"),
            ProductMethod::ArtifactReply => Some("artifacts.change"),
            ProductMethod::ArtifactResolve => Some("artifacts.change"),
            ProductMethod::AttachmentBegin => Some("artifacts.change"),
            ProductMethod::AttachmentWrite => Some("artifacts.change"),
            ProductMethod::AgentAccountList => Some("agents.read"),
            ProductMethod::AgentAccountAdd => Some("agents.change"),
            ProductMethod::AgentAccountRename => Some("agents.change"),
            ProductMethod::AgentAccountSetDefault => Some("agents.change"),
            ProductMethod::AgentAccountSetKey => Some("agents.change"),
            ProductMethod::AgentAccountRemove => Some("agents.change"),
            ProductMethod::AgentAccountSignInCommand => Some("agents.change"),
            ProductMethod::AwayKeyList => Some("machines.manage"),
            ProductMethod::AwayKeySave => Some("machines.manage"),
            ProductMethod::AwayKeyForget => Some("machines.manage"),
            ProductMethod::AwayKeyLend => Some("machines.manage"),
            ProductMethod::AgentsList => Some("agents.read"),
            ProductMethod::AgentsDescribe => Some("agents.read"),
            ProductMethod::AgentsApplyLaunchSources => Some("agents.manage"),
            ProductMethod::AgentsSetLaunchSource => Some("agents.manage"),
            ProductMethod::AgentsSetNativeHooks => Some("agents.manage"),
            ProductMethod::AgentsFollow => Some("agents.read"),
            ProductMethod::FollowsStop => None,
            ProductMethod::AgentsRuntimeStatus => Some("agents.read"),
            ProductMethod::AgentsRecheckRuntimes => Some("agents.manage"),
            ProductMethod::AgentsSetExecutablePath => Some("agents.manage"),
            ProductMethod::AgentsSetEnabled => Some("agents.manage"),
            ProductMethod::ConversationSetApprovalMode => Some("sessions.change"),
            ProductMethod::ConversationSetUsageLimitAutoContinue => Some("machines.manage"),
            ProductMethod::ConversationCatalogueHead => Some("sessions.history"),
            ProductMethod::ConversationCatalogueManifest => Some("sessions.history"),
            ProductMethod::ConversationCatalogueResolve => Some("sessions.history"),
            ProductMethod::McpCallTool => Some("plugins.change"),
            ProductMethod::McpReadResource => Some("plugins.change"),
            ProductMethod::McpReleaseApp => Some("plugins.change"),
            ProductMethod::McpSendMessage => Some("plugins.change"),
            ProductMethod::McpUpdateModelContext => Some("plugins.change"),
            ProductMethod::McpServersList => Some("plugins.manage"),
            ProductMethod::McpServersSave => Some("plugins.manage"),
            ProductMethod::McpServersRemove => Some("plugins.manage"),
            ProductMethod::McpServersInspect => Some("plugins.manage"),
            ProductMethod::McpServersAuthorize => Some("plugins.manage"),
            ProductMethod::McpServersRevoke => Some("plugins.manage"),
            ProductMethod::AppsTrusted => Some("plugins.manage"),
            ProductMethod::AppsUntrust => Some("plugins.manage"),
            ProductMethod::AppsStarter => Some("plugins.manage"),
            ProductMethod::AppsReview => Some("plugins.manage"),
            ProductMethod::AppsInstall => Some("plugins.manage"),
            ProductMethod::AppsUpdate => Some("plugins.manage"),
            ProductMethod::AppsInstalled => Some("plugins.manage"),
            ProductMethod::AppsRead => Some("plugins.manage"),
            ProductMethod::AppsCatalogue => Some("plugins.manage"),
            ProductMethod::AppsCatalogueRead => Some("plugins.manage"),
            ProductMethod::AppsUninstall => Some("plugins.manage"),
            ProductMethod::AppsApproveVersion => Some("plugins.manage"),
            ProductMethod::AppsBlockSource => Some("plugins.manage"),
            ProductMethod::AppsSetMounted => Some("plugins.manage"),
            ProductMethod::AppsPermissions => Some("plugins.manage"),
            ProductMethod::AppsSetPermission => Some("plugins.manage"),
            ProductMethod::AppsIssueCredential => Some("plugins.manage"),
            ProductMethod::AppsRevokeCredentials => Some("plugins.manage"),
            ProductMethod::AppsStop => Some("plugins.manage"),
            ProductMethod::AppsTransferBegin => Some("plugins.manage"),
            ProductMethod::AppsTransferWrite => Some("plugins.manage"),
            ProductMethod::AppsTransferRead => Some("plugins.read"),
            ProductMethod::PhoneEndpoint => Some("machines.read"),
            ProductMethod::PhoneAuthorize => Some("machines.manage"),
            ProductMethod::PhoneStatus => Some("machines.manage"),
            ProductMethod::PairingCreate => Some("machines.manage"),
            ProductMethod::PairingPending => Some("machines.manage"),
            ProductMethod::PairingStatus => Some("machines.manage"),
            ProductMethod::PairingApprove => Some("machines.manage"),
            ProductMethod::PairingDeny => Some("machines.manage"),
            ProductMethod::PairingCancel => Some("machines.manage"),
            ProductMethod::PairingSetLinking => Some("machines.manage"),
            ProductMethod::PairingSetTunnel => Some("machines.manage"),
            ProductMethod::PairingTunnel => Some("machines.manage"),
            ProductMethod::GithubLiveEvents => Some("issues.manage"),
            ProductMethod::GithubStatus => Some("issues.manage"),
            ProductMethod::GithubConnect => Some("issues.manage"),
            ProductMethod::DevicesList => Some("machines.read"),
            ProductMethod::GithubCancel => Some("issues.manage"),
            ProductMethod::GithubDisconnect => Some("issues.manage"),
            ProductMethod::GithubRepositories => Some("issues.manage"),
            ProductMethod::GithubFeed => Some("issues.manage"),
            ProductMethod::GithubComments => Some("issues.manage"),
            ProductMethod::GithubAddComment => Some("issues.manage"),
            ProductMethod::GithubReactComment => Some("issues.manage"),
            ProductMethod::GithubUnreactComment => Some("issues.manage"),
            ProductMethod::PeerEnroll => Some("machines.manage"),
            ProductMethod::PeerList => Some("machines.manage"),
            ProductMethod::PeerForget => Some("machines.manage"),
            ProductMethod::PeerRelay => Some("machines.manage"),
            ProductMethod::PeerFollow => Some("machines.manage"),
            ProductMethod::RemoteList => Some("machines.read"),
            ProductMethod::RemoteAdd => Some("machines.manage"),
            ProductMethod::RemoteRemove => Some("machines.manage"),
            ProductMethod::RemoteCredential => Some("machines.manage"),
            ProductMethod::GrantsFollow => Some("sharing.read"),
            ProductMethod::ConversationSubscribe => Some("sessions.read"),
            ProductMethod::ConversationFollowList => Some("sessions.read"),
            ProductMethod::ConversationUnsubscribe => Some("sessions.read"),
            ProductMethod::ConversationShare => Some("sharing.manage"),
            ProductMethod::ConversationUnshare => Some("sharing.manage"),
            ProductMethod::ConversationShares => Some("sharing.manage"),
            ProductMethod::DirectoryShare => Some("sharing.manage"),
            ProductMethod::DirectoryRevoke => Some("sharing.manage"),
            ProductMethod::DirectoryGrants => Some("sharing.manage"),
            ProductMethod::ConversationPermissionRules => Some("sessions.read"),
            ProductMethod::ConversationRevokePermissionRule => Some("sessions.change"),
            ProductMethod::WorkspacePublish => Some("window.change"),
            ProductMethod::WorkspaceAnswer => Some("window.change"),
            ProductMethod::WorkspaceRead => Some("window.read"),
            ProductMethod::WorkspaceArrange => Some("window.change"),
            ProductMethod::WorkspaceClosePane => Some("window.change"),
            ProductMethod::ChannelCreate => Some("projects.change"),
            ProductMethod::OwnerTransfer => Some("organization.change"),
            ProductMethod::OwnerChoices => Some("organization.read"),
            ProductMethod::OwnerPeople => Some("organization.read"),
            ProductMethod::ChannelList => Some("projects.read"),
            ProductMethod::ChannelSetCoordinator => Some("projects.change"),
            ProductMethod::ChannelSetDefaults => Some("projects.change"),
            ProductMethod::ChannelSetHome => Some("projects.change"),
            ProductMethod::ChannelFolderPack => Some("projects.change"),
            ProductMethod::ChannelFolderRead => Some("projects.read"),
            ProductMethod::ChannelIcon => Some("projects.read"),
            ProductMethod::ChannelFolderSeed => Some("projects.change"),
            ProductMethod::ReplyStyleRead => Some("projects.read"),
            ProductMethod::ReplyStyleSet => Some("projects.change"),
            ProductMethod::ConversationSubscribeEvents => Some("sessions.read"),
            ProductMethod::ConversationReadEarlier => Some("sessions.read"),
            ProductMethod::ConversationWhoami => Some("sessions.history"),
            ProductMethod::ConversationReadTranscript => Some("sessions.history"),
            ProductMethod::ConversationSearchTranscript => Some("sessions.history"),
            ProductMethod::ConversationReadAttachment => Some("sessions.history"),
            ProductMethod::ConversationPeek => Some("sessions.read"),
            ProductMethod::ConversationSetModel => Some("sessions.change"),
            ProductMethod::ConversationSwitchAgent => Some("sessions.change"),
            ProductMethod::ConversationStartFresh => Some("sessions.change"),
            ProductMethod::ConversationFork => Some("sessions.change"),
            ProductMethod::VaultStatus => Some("account.manage"),
            ProductMethod::VaultSetup => Some("account.manage"),
            ProductMethod::VaultUnlock => Some("account.manage"),
            ProductMethod::VaultChangePassphrase => Some("account.manage"),
            ProductMethod::VaultMakeRecoveryCode => Some("account.manage"),
            ProductMethod::VaultConfirmRecoveryCode => Some("account.manage"),
            ProductMethod::VaultUnlockWithRecoveryCode => Some("account.manage"),
            ProductMethod::VaultLock => Some("account.manage"),
            ProductMethod::BoatStatus => Some("machines.manage"),
            ProductMethod::BoatSave => Some("machines.manage"),
            ProductMethod::BoatSignIn => Some("machines.manage"),
            ProductMethod::BoatCancelSignIn => Some("machines.manage"),
            ProductMethod::BoatDisconnect => Some("machines.manage"),
            ProductMethod::Agent37Status => Some("machines.manage"),
            ProductMethod::Agent37Save => Some("machines.manage"),
            ProductMethod::Agent37Disconnect => Some("machines.manage"),
            ProductMethod::CloudRead => Some("machines.manage"),
            ProductMethod::CloudChoose => Some("machines.manage"),
            ProductMethod::PreviewOpen => Some("window.manage"),
            ProductMethod::CloudAwsProfiles => Some("machines.manage"),
            ProductMethod::CloudAwsBegin => Some("machines.manage"),
            ProductMethod::CloudAwsRead => Some("machines.manage"),
            ProductMethod::CloudAwsPlan => Some("machines.manage"),
            ProductMethod::CloudAwsBack => Some("machines.manage"),
            ProductMethod::CloudAwsApprove => Some("machines.manage"),
            ProductMethod::CloudAwsRemove => Some("machines.manage"),
            ProductMethod::CloudAwsAgain => Some("machines.manage"),
            ProductMethod::CloudAwsClose => Some("machines.manage"),
            ProductMethod::CloudAwsGateway => Some("machines.manage"),
            ProductMethod::CloudBoxesList => Some("machines.manage"),
            ProductMethod::CloudBoxesCreate => Some("machines.manage"),
            ProductMethod::CloudBoxesEnsure => Some("machines.manage"),
            ProductMethod::CloudBoxesWake => Some("machines.manage"),
            ProductMethod::CloudBoxesSleep => Some("machines.manage"),
            ProductMethod::CloudBoxesRename => Some("machines.manage"),
            ProductMethod::CloudBoxesDelete => Some("machines.manage"),
            ProductMethod::CloudBoxesRemove => Some("machines.manage"),
            ProductMethod::ConversationWebhookCursor => Some("sessions.manage"),
            ProductMethod::ConversationWebhookReset => Some("sessions.manage"),
            ProductMethod::ConversationResetSandbox => Some("sessions.change"),
            ProductMethod::VoiceStatus => Some("voice.manage"),
            ProductMethod::VoiceSaveKey => Some("voice.manage"),
            ProductMethod::VoiceForgetKey => Some("voice.manage"),
            ProductMethod::VoiceStartCall => Some("voice.change"),
            ProductMethod::VoiceRead => Some("voice.read"),
            ProductMethod::VoiceRenewCall => Some("voice.change"),
            ProductMethod::VoiceEndCall => Some("voice.change"),
            ProductMethod::TerminalOpen => Some("terminals.manage"),
            ProductMethod::TerminalList => Some("terminals.manage"),
            ProductMethod::TerminalAttach => Some("terminals.manage"),
            ProductMethod::TerminalFocus => Some("terminals.manage"),
            ProductMethod::TerminalFit => Some("terminals.manage"),
            ProductMethod::TerminalDetach => Some("terminals.manage"),
            ProductMethod::TerminalInput => Some("terminals.manage"),
            ProductMethod::TerminalHistory => Some("terminals.manage"),
            ProductMethod::TerminalRead => Some("terminals.manage"),
            ProductMethod::TerminalClose => Some("terminals.manage"),
            ProductMethod::TerminalRename => Some("terminals.manage"),
            ProductMethod::TerminalResumeSettings => Some("terminals.manage"),
            ProductMethod::TerminalSetResumeSettings => Some("terminals.manage"),
            ProductMethod::TerminalForgetSaved => Some("terminals.manage"),
            ProductMethod::IssueCreate => Some("issues.change"),
            ProductMethod::IssueList => Some("issues.read"),
            ProductMethod::IssueRead => Some("issues.read"),
            ProductMethod::IssueSlot => Some("issues.change"),
            ProductMethod::IssueSlotCall => Some("issues.change"),
            ProductMethod::IssueSlotClose => Some("issues.change"),
            ProductMethod::IssueReadText => Some("issues.read"),
            ProductMethod::IssueUpdate => Some("issues.change"),
            ProductMethod::IssueSetStatus => Some("issues.change"),
            ProductMethod::IssueHandOff => Some("issues.change"),
            ProductMethod::IssueSetHelper => Some("issues.change"),
            ProductMethod::IssueComment => Some("issues.change"),
            ProductMethod::IssueLinkExternal => Some("issues.change"),
            ProductMethod::ChangesRead => Some("projects.read"),
            ProductMethod::ChangesFile => Some("projects.read"),
            ProductMethod::ChangesGuideRead => Some("projects.read"),
            ProductMethod::ChangesGuideSet => Some("projects.change"),
            ProductMethod::IssueReadSource => Some("issues.read"),
            ProductMethod::IssueSetSource => Some("issues.change"),
            ProductMethod::IssueSync => Some("issues.change"),
            ProductMethod::IssueReadGithub => Some("issues.read"),
            ProductMethod::IssueFollow => Some("issues.read"),
            ProductMethod::IssueChildren => Some("issues.read"),
            ProductMethod::ShareGrant => Some("sharing.change"),
            ProductMethod::ShareRevoke => Some("sharing.change"),
            ProductMethod::ShareList => Some("sharing.read"),
            ProductMethod::ShareReceived => Some("sharing.read"),
            ProductMethod::ShareChats => Some("sharing.read"),
            ProductMethod::ShareCandidates => Some("sharing.read"),
            ProductMethod::OrgKeys => Some("organization.read"),
            ProductMethod::OrgAttestGateway => Some("organization.change"),
            ProductMethod::OrgAttestSession => Some("organization.change"),
            ProductMethod::ShareOffer => Some("sharing.change"),
            ProductMethod::ShareOfferRevoke => Some("sharing.change"),
            ProductMethod::ShareOffers => Some("sharing.read"),
            ProductMethod::OrgLink => Some("organization.manage"),
            ProductMethod::OrgGatewayProof => Some("organization.manage"),
            ProductMethod::OrgUnlink => Some("organization.manage"),
            ProductMethod::EnterpriseStatus => Some("organization.read"),
            ProductMethod::EnterpriseLeave => Some("organization.manage"),
            ProductMethod::EnterpriseInspectInvite => Some("organization.manage"),
            ProductMethod::EnterpriseJoin => Some("organization.manage"),
            ProductMethod::EnterpriseRepin => Some("organization.manage"),
            ProductMethod::EnterpriseInvites => Some("organization.read"),
            ProductMethod::EnterprisePrepareAdmin => Some("organization.read"),
            ProductMethod::EnterpriseInvite => Some("organization.change"),
            ProductMethod::EnterpriseWithdrawInvite => Some("organization.change"),
            ProductMethod::EnterpriseRemoveOrg => Some("organization.change"),
            ProductMethod::EnterpriseSetPolicy => Some("organization.change"),
            ProductMethod::EnterpriseSetIdentity => Some("organization.change"),
            ProductMethod::EnterpriseAdminsSet => Some("organization.change"),
            ProductMethod::EnterprisePersonRename => Some("organization.change"),
            ProductMethod::EnterprisePersonSuspend => Some("organization.change"),
            ProductMethod::EnterprisePersonRemove => Some("organization.change"),
            ProductMethod::EnterprisePersonRestore => Some("organization.change"),
            ProductMethod::EnterprisePeople => Some("organization.read"),
            ProductMethod::OrgPolicyGet => Some("organization.read"),
            ProductMethod::OrgPolicySet => Some("organization.manage"),
            ProductMethod::DirectorySearch => Some("organization.read"),
            ProductMethod::DirectoryTeams => Some("organization.read"),
            ProductMethod::OrgLinkStatus => Some("organization.read"),
            ProductMethod::GuestRefresh => Some("sharing.change"),
            ProductMethod::GuestKey => Some("sharing.manage"),
            ProductMethod::GuestDial => Some("sharing.manage"),
            ProductMethod::GuestHangUp => Some("sharing.manage"),
            ProductMethod::VisitorStatement => Some("organization.visit"),
            ProductMethod::BudgetList => Some("usage.manage"),
            ProductMethod::BudgetSet => Some("usage.manage"),
            ProductMethod::BudgetRemove => Some("usage.manage"),
            ProductMethod::ModelUsageList => Some("usage.manage"),
            ProductMethod::UsageSummary => Some("usage.manage"),
            ProductMethod::ModelAccountGet => Some("account.manage"),
            ProductMethod::ModelAccountSetKey => Some("account.manage"),
            ProductMethod::ModelAccountClearKey => Some("account.manage"),
            ProductMethod::ProfileList => Some("organization.read"),
            ProductMethod::ProfileSave => Some("organization.change"),
            ProductMethod::ProfileRemove => Some("organization.change"),
            ProductMethod::ProfileAttachConnector => Some("organization.change"),
            ProductMethod::ProfileDetachConnector => Some("organization.change"),
            ProductMethod::ConnectorList => Some("organization.read"),
            ProductMethod::ConnectorCreate => Some("organization.change"),
            ProductMethod::ConnectorRemove => Some("organization.change"),
            ProductMethod::ConversationSetProfile => Some("sessions.change"),
            ProductMethod::ConnectorAuthorize => Some("organization.change"),
            ProductMethod::ConnectorRevoke => Some("organization.change"),
            ProductMethod::GithubAppRead => Some("organization.read"),
            ProductMethod::GithubAppRegister => Some("organization.change"),
            ProductMethod::NessaCloudStatus => Some("cloud.manage"),
            ProductMethod::NessaCloudSignIn => Some("cloud.manage"),
            ProductMethod::NessaCloudCancelSignIn => Some("cloud.manage"),
            ProductMethod::NessaCloudDisconnect => Some("cloud.manage"),
            ProductMethod::NessaCloudHooksList => Some("cloud.manage"),
            ProductMethod::NessaCloudHooksCreate => Some("cloud.manage"),
            ProductMethod::NessaCloudHooksSetSigningSecret => Some("cloud.manage"),
            ProductMethod::NessaCloudHooksRevoke => Some("cloud.manage"),
            ProductMethod::NessaCloudHooksDeadLetters => Some("cloud.manage"),
            ProductMethod::NessaCloudHooksDismissDeadLetter => Some("cloud.manage"),
            ProductMethod::ArtifactCreate => Some("artifacts.change"),
            ProductMethod::ArtifactRename => Some("artifacts.change"),
            ProductMethod::ArtifactMove => Some("artifacts.change"),
            ProductMethod::ArtifactDelete => Some("artifacts.change"),
            ProductMethod::ArtifactChats => Some("artifacts.read"),
            ProductMethod::ArtifactLink => Some("artifacts.change"),
            ProductMethod::ArtifactUnlink => Some("artifacts.change"),
            ProductMethod::ArtifactFollow => Some("artifacts.read"),
            ProductMethod::FolderList => Some("artifacts.read"),
            ProductMethod::FolderCreate => Some("artifacts.change"),
            ProductMethod::FolderRename => Some("artifacts.change"),
            ProductMethod::FolderMove => Some("artifacts.change"),
            ProductMethod::FolderDelete => Some("artifacts.change"),
            ProductMethod::DocJoin => Some("docs.read"),
            ProductMethod::DocKeep => Some("docs.read"),
            ProductMethod::DocPersonKey => Some("docs.read"),
            ProductMethod::DocPart => Some("docs.read"),
            ProductMethod::DocChange => Some("docs.change"),
            ProductMethod::DocPresence => Some("docs.read"),
            ProductMethod::DocDone => Some("docs.change"),
            ProductMethod::DocLeave => Some("docs.read"),
            ProductMethod::PageList => Some("pages.read"),
            ProductMethod::PageFind => Some("pages.read"),
            ProductMethod::PageRead => Some("pages.read"),
            ProductMethod::PageReleases => Some("pages.read"),
            ProductMethod::PageSaves => Some("pages.read"),
            ProductMethod::PageVisits => Some("pages.read"),
            ProductMethod::PagePublish => Some("pages.publish"),
            ProductMethod::PageRestore => Some("pages.publish"),
            ProductMethod::PageRestoreSave => Some("pages.publish"),
            ProductMethod::PageSetAccess => Some("pages.share"),
            ProductMethod::PageReplaceLink => Some("pages.share"),
            ProductMethod::PageSetOptions => Some("pages.share"),
            ProductMethod::PageSetLive => Some("pages.share"),
            ProductMethod::PageSetServerUnlock => Some("pages.share"),
            ProductMethod::PageTakeDown => Some("pages.publish"),
            ProductMethod::PageDelete => Some("pages.publish"),
            ProductMethod::PageInvite => Some("pages.share"),
            ProductMethod::PageSetRole => Some("pages.share"),
            ProductMethod::PageRemovePerson => Some("pages.share"),
            ProductMethod::PagePublishDraft => Some("pages.publish"),
            ProductMethod::PageCloseDraft => Some("pages.publish"),
            ProductMethod::PagePeople => Some("pages.read"),
            ProductMethod::PageCopy => Some("pages.publish"),
            ProductMethod::PageCheckOut => Some("pages.publish"),
            ProductMethod::PageStanding => Some("pages.read"),
            ProductMethod::CopiesStatus => Some("copies.read"),
            ProductMethod::CopiesSet => Some("copies.change"),
            ProductMethod::CopiesSetArtifact => Some("copies.change"),
            ProductMethod::CopiesComputers => Some("copies.read"),
            ProductMethod::CopiesList => Some("copies.read"),
            ProductMethod::CopiesFind => Some("copies.read"),
            ProductMethod::CopiesRead => Some("copies.read"),
            ProductMethod::AccountKeyStatus => Some("accountKey.read"),
            ProductMethod::AccountKeyCreate => Some("accountKey.change"),
            ProductMethod::AccountKeyRequestApproval => Some("accountKey.change"),
            ProductMethod::AccountKeyConfirmRequest => Some("accountKey.change"),
            ProductMethod::AccountKeyCancelRequest => Some("accountKey.change"),
            ProductMethod::AccountKeyApprovals => Some("accountKey.read"),
            ProductMethod::AccountKeyApprove => Some("accountKey.change"),
            ProductMethod::AccountKeyDeny => Some("accountKey.change"),
            ProductMethod::AccountKeyRecover => Some("accountKey.change"),
            ProductMethod::AccountKeyDevices => Some("accountKey.read"),
            ProductMethod::AccountKeyRemoveDevice => Some("accountKey.change"),
            ProductMethod::AccountKeySignOutDevice => Some("accountKey.change"),
            ProductMethod::AccountKeyReplaceCode => Some("accountKey.change"),
            ProductMethod::AccountKeyAcceptReplaced => Some("accountKey.change"),
            ProductMethod::AccountKeySetServerAccess => Some("accountKey.change"),
            ProductMethod::AccountKeyUnlocks => Some("accountKey.read"),
            ProductMethod::NessaCloudUsage => Some("cloud.manage"),
            ProductMethod::ComputeAccounts => Some("compute.manage"),
            ProductMethod::ComputeConnect => Some("compute.manage"),
            ProductMethod::ComputeDisconnect => Some("compute.manage"),
            ProductMethod::ComputePrices => Some("compute.manage"),
            ProductMethod::ComputeOffers => Some("compute.manage"),
            ProductMethod::ComputeGroups => Some("compute.manage"),
            ProductMethod::ComputeGroup => Some("compute.manage"),
            ProductMethod::ComputeStart => Some("compute.manage"),
            ProductMethod::ComputeStop => Some("compute.manage"),
            ProductMethod::ComputeAddresses => Some("compute.manage"),
            ProductMethod::ComputeRun => Some("compute.manage"),
            ProductMethod::ComputeStartJob => Some("compute.manage"),
            ProductMethod::ComputeReadJob => Some("compute.manage"),
            ProductMethod::ComputeStopJob => Some("compute.manage"),
        }
    }

    pub const fn right(self) -> Option<nessa_types::app_rights::AppMethodRight> {
        match self {
            ProductMethod::SessionAuthenticate => None,
            ProductMethod::AuthSession => None,
            ProductMethod::SessionRefresh => None,
            ProductMethod::ServerHealth => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Devices,
                access: nessa_types::app_rights::AppRightAccess::Read,
                reach: nessa_types::app_rights::AppRightReach::Everywhere,
            }),
            ProductMethod::ServerReach => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Devices,
                access: nessa_types::app_rights::AppRightAccess::Read,
                reach: nessa_types::app_rights::AppRightReach::Everywhere,
            }),
            ProductMethod::ProvidersCloseIssue => None,
            ProductMethod::ProvidersProbe => None,
            ProductMethod::ServerActivity => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Devices,
                access: nessa_types::app_rights::AppRightAccess::Read,
                reach: nessa_types::app_rights::AppRightReach::Everywhere,
            }),
            ProductMethod::ServerDrain => None,
            ProductMethod::ServerReopen => None,
            ProductMethod::CredentialIssue => None,
            ProductMethod::CredentialIssueWindow => None,
            ProductMethod::CredentialList => None,
            ProductMethod::CredentialRevoke => None,
            ProductMethod::GroupList => None,
            ProductMethod::GroupMembers => None,
            ProductMethod::GroupCreate => None,
            ProductMethod::PersonRename => None,
            ProductMethod::PersonMembership => None,
            ProductMethod::PersonInvite => None,
            ProductMethod::PersonInvites => None,
            ProductMethod::PersonWithdrawInvite => None,
            ProductMethod::PersonRemove => None,
            ProductMethod::PersonRestore => None,
            ProductMethod::PersonSetRole => None,
            ProductMethod::GroupRename => None,
            ProductMethod::GroupMove => None,
            ProductMethod::GroupDelete => None,
            ProductMethod::GroupAddMember => None,
            ProductMethod::GroupRemoveMember => None,
            ProductMethod::BrowserLoginCode => None,
            ProductMethod::ConversationCreate => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Chats,
                access: nessa_types::app_rights::AppRightAccess::Change,
                reach: nessa_types::app_rights::AppRightReach::Own,
            }),
            ProductMethod::ConversationRead => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Chats,
                access: nessa_types::app_rights::AppRightAccess::Read,
                reach: nessa_types::app_rights::AppRightReach::Own,
            }),
            ProductMethod::ConversationRecordsHead => None,
            ProductMethod::ConversationRecordsPage => None,
            ProductMethod::ConversationList => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Chats,
                access: nessa_types::app_rights::AppRightAccess::Read,
                reach: nessa_types::app_rights::AppRightReach::Own,
            }),
            ProductMethod::ConversationObserve => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Chats,
                access: nessa_types::app_rights::AppRightAccess::Read,
                reach: nessa_types::app_rights::AppRightReach::Own,
            }),
            ProductMethod::ConversationSend => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Chats,
                access: nessa_types::app_rights::AppRightAccess::Change,
                reach: nessa_types::app_rights::AppRightReach::Own,
            }),
            ProductMethod::ConversationSteer => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Chats,
                access: nessa_types::app_rights::AppRightAccess::Change,
                reach: nessa_types::app_rights::AppRightReach::Own,
            }),
            ProductMethod::ConversationRemove => None,
            ProductMethod::ConversationStop => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Chats,
                access: nessa_types::app_rights::AppRightAccess::Change,
                reach: nessa_types::app_rights::AppRightReach::Own,
            }),
            ProductMethod::ConversationReceipt => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Chats,
                access: nessa_types::app_rights::AppRightAccess::Read,
                reach: nessa_types::app_rights::AppRightReach::Own,
            }),
            ProductMethod::ConversationMessage => None,
            ProductMethod::ConversationMessageStatus => {
                Some(nessa_types::app_rights::AppMethodRight {
                    group: nessa_types::app_rights::AppRightGroup::Chats,
                    access: nessa_types::app_rights::AppRightAccess::Read,
                    reach: nessa_types::app_rights::AppRightReach::Own,
                })
            }
            ProductMethod::ConversationAnswer => None,
            ProductMethod::ConversationPermissionReview => None,
            ProductMethod::ConversationQuestionReview => None,
            ProductMethod::ConversationAnswerQuestion => None,
            ProductMethod::ConversationCancel => None,
            ProductMethod::ConversationClose => None,
            ProductMethod::ConversationArchive => None,
            ProductMethod::ConversationUnarchive => None,
            ProductMethod::ConversationRename => None,
            ProductMethod::ConversationDecisions => None,
            ProductMethod::ConversationPauseAutoPick => None,
            ProductMethod::DecisionExplain => None,
            ProductMethod::DecisionLog => None,
            ProductMethod::DecisionOverview => None,
            ProductMethod::DecisionHelperSettings => None,
            ProductMethod::DecisionSetHelper => None,
            ProductMethod::DecisionHelperQueue => None,
            ProductMethod::DecisionShowAnyway => None,
            ProductMethod::DecisionForgetNote => None,
            ProductMethod::ProjectRules => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Projects,
                access: nessa_types::app_rights::AppRightAccess::Read,
                reach: nessa_types::app_rights::AppRightReach::Own,
            }),
            ProductMethod::RuleChange => None,
            ProductMethod::ConversationDelete => None,
            ProductMethod::ConversationReorder => None,
            ProductMethod::ArtifactRead => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Artifacts,
                access: nessa_types::app_rights::AppRightAccess::Read,
                reach: nessa_types::app_rights::AppRightReach::Own,
            }),
            ProductMethod::ArtifactGet => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Artifacts,
                access: nessa_types::app_rights::AppRightAccess::Read,
                reach: nessa_types::app_rights::AppRightReach::Own,
            }),
            ProductMethod::ArtifactVersions => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Artifacts,
                access: nessa_types::app_rights::AppRightAccess::Read,
                reach: nessa_types::app_rights::AppRightReach::Own,
            }),
            ProductMethod::ArtifactLibrary => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Artifacts,
                access: nessa_types::app_rights::AppRightAccess::Read,
                reach: nessa_types::app_rights::AppRightReach::Own,
            }),
            ProductMethod::ArtifactOpened => None,
            ProductMethod::ArtifactRevise => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Artifacts,
                access: nessa_types::app_rights::AppRightAccess::Change,
                reach: nessa_types::app_rights::AppRightReach::Own,
            }),
            ProductMethod::ArtifactSave => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Artifacts,
                access: nessa_types::app_rights::AppRightAccess::Change,
                reach: nessa_types::app_rights::AppRightReach::Own,
            }),
            ProductMethod::TabOpen => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Workspace,
                access: nessa_types::app_rights::AppRightAccess::Change,
                reach: nessa_types::app_rights::AppRightReach::Own,
            }),
            ProductMethod::RecordList => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Records,
                access: nessa_types::app_rights::AppRightAccess::Read,
                reach: nessa_types::app_rights::AppRightReach::Own,
            }),
            ProductMethod::RecordRead => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Records,
                access: nessa_types::app_rights::AppRightAccess::Read,
                reach: nessa_types::app_rights::AppRightReach::Own,
            }),
            ProductMethod::RecordWrite => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Records,
                access: nessa_types::app_rights::AppRightAccess::Change,
                reach: nessa_types::app_rights::AppRightReach::Own,
            }),
            ProductMethod::RecordDelete => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Records,
                access: nessa_types::app_rights::AppRightAccess::Change,
                reach: nessa_types::app_rights::AppRightReach::Own,
            }),
            ProductMethod::ReferenceOpen => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Workspace,
                access: nessa_types::app_rights::AppRightAccess::Change,
                reach: nessa_types::app_rights::AppRightReach::Own,
            }),
            ProductMethod::ArtifactComments => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Artifacts,
                access: nessa_types::app_rights::AppRightAccess::Read,
                reach: nessa_types::app_rights::AppRightReach::Own,
            }),
            ProductMethod::ArtifactReplies => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Artifacts,
                access: nessa_types::app_rights::AppRightAccess::Read,
                reach: nessa_types::app_rights::AppRightReach::Own,
            }),
            ProductMethod::ArtifactComment => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Artifacts,
                access: nessa_types::app_rights::AppRightAccess::Change,
                reach: nessa_types::app_rights::AppRightReach::Own,
            }),
            ProductMethod::ArtifactReply => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Artifacts,
                access: nessa_types::app_rights::AppRightAccess::Change,
                reach: nessa_types::app_rights::AppRightReach::Own,
            }),
            ProductMethod::ArtifactResolve => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Artifacts,
                access: nessa_types::app_rights::AppRightAccess::Change,
                reach: nessa_types::app_rights::AppRightReach::Own,
            }),
            ProductMethod::AttachmentBegin => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Artifacts,
                access: nessa_types::app_rights::AppRightAccess::Change,
                reach: nessa_types::app_rights::AppRightReach::Own,
            }),
            ProductMethod::AttachmentWrite => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Artifacts,
                access: nessa_types::app_rights::AppRightAccess::Change,
                reach: nessa_types::app_rights::AppRightReach::Own,
            }),
            ProductMethod::AgentAccountList => None,
            ProductMethod::AgentAccountAdd => None,
            ProductMethod::AgentAccountRename => None,
            ProductMethod::AgentAccountSetDefault => None,
            ProductMethod::AgentAccountSetKey => None,
            ProductMethod::AgentAccountRemove => None,
            ProductMethod::AgentAccountSignInCommand => None,
            ProductMethod::AwayKeyList => None,
            ProductMethod::AwayKeySave => None,
            ProductMethod::AwayKeyForget => None,
            ProductMethod::AwayKeyLend => None,
            ProductMethod::AgentsList => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Agents,
                access: nessa_types::app_rights::AppRightAccess::Read,
                reach: nessa_types::app_rights::AppRightReach::Own,
            }),
            ProductMethod::AgentsDescribe => Some(nessa_types::app_rights::AppMethodRight {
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
            ProductMethod::AgentsFollow => None,
            ProductMethod::FollowsStop => None,
            ProductMethod::AgentsRuntimeStatus => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Agents,
                access: nessa_types::app_rights::AppRightAccess::Read,
                reach: nessa_types::app_rights::AppRightReach::Own,
            }),
            ProductMethod::AgentsRecheckRuntimes => Some(nessa_types::app_rights::AppMethodRight {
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
            ProductMethod::ConversationSetApprovalMode => None,
            ProductMethod::ConversationSetUsageLimitAutoContinue => None,
            ProductMethod::ConversationCatalogueHead => None,
            ProductMethod::ConversationCatalogueManifest => None,
            ProductMethod::ConversationCatalogueResolve => None,
            ProductMethod::McpCallTool => None,
            ProductMethod::McpReadResource => None,
            ProductMethod::McpReleaseApp => None,
            ProductMethod::McpSendMessage => None,
            ProductMethod::McpUpdateModelContext => None,
            ProductMethod::McpServersList => None,
            ProductMethod::McpServersSave => None,
            ProductMethod::McpServersRemove => None,
            ProductMethod::McpServersInspect => None,
            ProductMethod::McpServersAuthorize => None,
            ProductMethod::McpServersRevoke => None,
            ProductMethod::AppsTrusted => None,
            ProductMethod::AppsUntrust => None,
            ProductMethod::AppsStarter => None,
            ProductMethod::AppsReview => None,
            ProductMethod::AppsInstall => None,
            ProductMethod::AppsUpdate => None,
            ProductMethod::AppsInstalled => None,
            ProductMethod::AppsRead => None,
            ProductMethod::AppsCatalogue => None,
            ProductMethod::AppsCatalogueRead => None,
            ProductMethod::AppsUninstall => None,
            ProductMethod::AppsApproveVersion => None,
            ProductMethod::AppsBlockSource => None,
            ProductMethod::AppsSetMounted => None,
            ProductMethod::AppsPermissions => None,
            ProductMethod::AppsSetPermission => None,
            ProductMethod::AppsIssueCredential => None,
            ProductMethod::AppsRevokeCredentials => None,
            ProductMethod::AppsStop => None,
            ProductMethod::AppsTransferBegin => None,
            ProductMethod::AppsTransferWrite => None,
            ProductMethod::AppsTransferRead => None,
            ProductMethod::PhoneEndpoint => None,
            ProductMethod::PhoneAuthorize => None,
            ProductMethod::PhoneStatus => None,
            ProductMethod::PairingCreate => None,
            ProductMethod::PairingPending => None,
            ProductMethod::PairingStatus => None,
            ProductMethod::PairingApprove => None,
            ProductMethod::PairingDeny => None,
            ProductMethod::PairingCancel => None,
            ProductMethod::PairingSetLinking => None,
            ProductMethod::PairingSetTunnel => None,
            ProductMethod::PairingTunnel => None,
            ProductMethod::GithubLiveEvents => None,
            ProductMethod::GithubStatus => None,
            ProductMethod::GithubConnect => None,
            ProductMethod::DevicesList => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Devices,
                access: nessa_types::app_rights::AppRightAccess::Read,
                reach: nessa_types::app_rights::AppRightReach::Everywhere,
            }),
            ProductMethod::GithubCancel => None,
            ProductMethod::GithubDisconnect => None,
            ProductMethod::GithubRepositories => None,
            ProductMethod::GithubFeed => None,
            ProductMethod::GithubComments => None,
            ProductMethod::GithubAddComment => None,
            ProductMethod::GithubReactComment => None,
            ProductMethod::GithubUnreactComment => None,
            ProductMethod::PeerEnroll => None,
            ProductMethod::PeerList => None,
            ProductMethod::PeerForget => None,
            ProductMethod::PeerRelay => None,
            ProductMethod::PeerFollow => None,
            ProductMethod::RemoteList => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Devices,
                access: nessa_types::app_rights::AppRightAccess::Read,
                reach: nessa_types::app_rights::AppRightReach::Everywhere,
            }),
            ProductMethod::RemoteAdd => None,
            ProductMethod::RemoteRemove => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Devices,
                access: nessa_types::app_rights::AppRightAccess::Change,
                reach: nessa_types::app_rights::AppRightReach::Everywhere,
            }),
            ProductMethod::RemoteCredential => None,
            ProductMethod::GrantsFollow => None,
            ProductMethod::ConversationSubscribe => None,
            ProductMethod::ConversationFollowList => None,
            ProductMethod::ConversationUnsubscribe => None,
            ProductMethod::ConversationShare => None,
            ProductMethod::ConversationUnshare => None,
            ProductMethod::ConversationShares => None,
            ProductMethod::DirectoryShare => None,
            ProductMethod::DirectoryRevoke => None,
            ProductMethod::DirectoryGrants => None,
            ProductMethod::ConversationPermissionRules => None,
            ProductMethod::ConversationRevokePermissionRule => None,
            ProductMethod::WorkspacePublish => None,
            ProductMethod::WorkspaceAnswer => None,
            ProductMethod::WorkspaceRead => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Workspace,
                access: nessa_types::app_rights::AppRightAccess::Read,
                reach: nessa_types::app_rights::AppRightReach::Everywhere,
            }),
            ProductMethod::WorkspaceArrange => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Workspace,
                access: nessa_types::app_rights::AppRightAccess::Change,
                reach: nessa_types::app_rights::AppRightReach::Everywhere,
            }),
            ProductMethod::WorkspaceClosePane => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Workspace,
                access: nessa_types::app_rights::AppRightAccess::Change,
                reach: nessa_types::app_rights::AppRightReach::Everywhere,
            }),
            ProductMethod::ChannelCreate => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Projects,
                access: nessa_types::app_rights::AppRightAccess::Change,
                reach: nessa_types::app_rights::AppRightReach::Everywhere,
            }),
            ProductMethod::OwnerTransfer => None,
            ProductMethod::OwnerChoices => None,
            ProductMethod::OwnerPeople => None,
            ProductMethod::ChannelList => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Projects,
                access: nessa_types::app_rights::AppRightAccess::Read,
                reach: nessa_types::app_rights::AppRightReach::Own,
            }),
            ProductMethod::ChannelSetCoordinator => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Projects,
                access: nessa_types::app_rights::AppRightAccess::Change,
                reach: nessa_types::app_rights::AppRightReach::Own,
            }),
            ProductMethod::ChannelSetDefaults => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Projects,
                access: nessa_types::app_rights::AppRightAccess::Change,
                reach: nessa_types::app_rights::AppRightReach::Own,
            }),
            ProductMethod::ChannelSetHome => None,
            ProductMethod::ChannelFolderPack => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Projects,
                access: nessa_types::app_rights::AppRightAccess::Change,
                reach: nessa_types::app_rights::AppRightReach::Own,
            }),
            ProductMethod::ChannelFolderRead => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Projects,
                access: nessa_types::app_rights::AppRightAccess::Change,
                reach: nessa_types::app_rights::AppRightReach::Own,
            }),
            ProductMethod::ChannelIcon => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Projects,
                access: nessa_types::app_rights::AppRightAccess::Read,
                reach: nessa_types::app_rights::AppRightReach::Own,
            }),
            ProductMethod::ChannelFolderSeed => None,
            ProductMethod::ReplyStyleRead => None,
            ProductMethod::ReplyStyleSet => None,
            ProductMethod::ConversationSubscribeEvents => None,
            ProductMethod::ConversationReadEarlier => {
                Some(nessa_types::app_rights::AppMethodRight {
                    group: nessa_types::app_rights::AppRightGroup::Chats,
                    access: nessa_types::app_rights::AppRightAccess::Read,
                    reach: nessa_types::app_rights::AppRightReach::Own,
                })
            }
            ProductMethod::ConversationWhoami => None,
            ProductMethod::ConversationReadTranscript => None,
            ProductMethod::ConversationSearchTranscript => None,
            ProductMethod::ConversationReadAttachment => None,
            ProductMethod::ConversationPeek => None,
            ProductMethod::ConversationSetModel => None,
            ProductMethod::ConversationSwitchAgent => None,
            ProductMethod::ConversationStartFresh => None,
            ProductMethod::ConversationFork => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Chats,
                access: nessa_types::app_rights::AppRightAccess::Change,
                reach: nessa_types::app_rights::AppRightReach::Own,
            }),
            ProductMethod::VaultStatus => None,
            ProductMethod::VaultSetup => None,
            ProductMethod::VaultUnlock => None,
            ProductMethod::VaultChangePassphrase => None,
            ProductMethod::VaultMakeRecoveryCode => None,
            ProductMethod::VaultConfirmRecoveryCode => None,
            ProductMethod::VaultUnlockWithRecoveryCode => None,
            ProductMethod::VaultLock => None,
            ProductMethod::BoatStatus => None,
            ProductMethod::BoatSave => None,
            ProductMethod::BoatSignIn => None,
            ProductMethod::BoatCancelSignIn => None,
            ProductMethod::BoatDisconnect => None,
            ProductMethod::Agent37Status => None,
            ProductMethod::Agent37Save => None,
            ProductMethod::Agent37Disconnect => None,
            ProductMethod::CloudRead => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Devices,
                access: nessa_types::app_rights::AppRightAccess::Read,
                reach: nessa_types::app_rights::AppRightReach::Everywhere,
            }),
            ProductMethod::CloudChoose => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Devices,
                access: nessa_types::app_rights::AppRightAccess::Change,
                reach: nessa_types::app_rights::AppRightReach::Everywhere,
            }),
            ProductMethod::PreviewOpen => None,
            ProductMethod::CloudAwsProfiles => None,
            ProductMethod::CloudAwsBegin => None,
            ProductMethod::CloudAwsRead => None,
            ProductMethod::CloudAwsPlan => None,
            ProductMethod::CloudAwsBack => None,
            ProductMethod::CloudAwsApprove => None,
            ProductMethod::CloudAwsRemove => None,
            ProductMethod::CloudAwsAgain => None,
            ProductMethod::CloudAwsClose => None,
            ProductMethod::CloudAwsGateway => None,
            ProductMethod::CloudBoxesList => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Devices,
                access: nessa_types::app_rights::AppRightAccess::Read,
                reach: nessa_types::app_rights::AppRightReach::Everywhere,
            }),
            ProductMethod::CloudBoxesCreate => None,
            ProductMethod::CloudBoxesEnsure => None,
            ProductMethod::CloudBoxesWake => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Devices,
                access: nessa_types::app_rights::AppRightAccess::Change,
                reach: nessa_types::app_rights::AppRightReach::Everywhere,
            }),
            ProductMethod::CloudBoxesSleep => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Devices,
                access: nessa_types::app_rights::AppRightAccess::Change,
                reach: nessa_types::app_rights::AppRightReach::Everywhere,
            }),
            ProductMethod::CloudBoxesRename => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Devices,
                access: nessa_types::app_rights::AppRightAccess::Change,
                reach: nessa_types::app_rights::AppRightReach::Everywhere,
            }),
            ProductMethod::CloudBoxesDelete => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Devices,
                access: nessa_types::app_rights::AppRightAccess::Change,
                reach: nessa_types::app_rights::AppRightReach::Everywhere,
            }),
            ProductMethod::CloudBoxesRemove => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Devices,
                access: nessa_types::app_rights::AppRightAccess::Change,
                reach: nessa_types::app_rights::AppRightReach::Everywhere,
            }),
            ProductMethod::ConversationWebhookCursor => None,
            ProductMethod::ConversationWebhookReset => None,
            ProductMethod::ConversationResetSandbox => None,
            ProductMethod::VoiceStatus => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Voice,
                access: nessa_types::app_rights::AppRightAccess::Read,
                reach: nessa_types::app_rights::AppRightReach::Everywhere,
            }),
            ProductMethod::VoiceSaveKey => None,
            ProductMethod::VoiceForgetKey => None,
            ProductMethod::VoiceStartCall => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Voice,
                access: nessa_types::app_rights::AppRightAccess::Change,
                reach: nessa_types::app_rights::AppRightReach::Everywhere,
            }),
            ProductMethod::VoiceRead => None,
            ProductMethod::VoiceRenewCall => None,
            ProductMethod::VoiceEndCall => None,
            ProductMethod::TerminalOpen => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Terminals,
                access: nessa_types::app_rights::AppRightAccess::Change,
                reach: nessa_types::app_rights::AppRightReach::Everywhere,
            }),
            ProductMethod::TerminalList => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Terminals,
                access: nessa_types::app_rights::AppRightAccess::Read,
                reach: nessa_types::app_rights::AppRightReach::Everywhere,
            }),
            ProductMethod::TerminalAttach => None,
            ProductMethod::TerminalFocus => None,
            ProductMethod::TerminalFit => None,
            ProductMethod::TerminalDetach => None,
            ProductMethod::TerminalInput => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Terminals,
                access: nessa_types::app_rights::AppRightAccess::Change,
                reach: nessa_types::app_rights::AppRightReach::Everywhere,
            }),
            ProductMethod::TerminalHistory => None,
            ProductMethod::TerminalRead => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Terminals,
                access: nessa_types::app_rights::AppRightAccess::Read,
                reach: nessa_types::app_rights::AppRightReach::Everywhere,
            }),
            ProductMethod::TerminalClose => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Terminals,
                access: nessa_types::app_rights::AppRightAccess::Change,
                reach: nessa_types::app_rights::AppRightReach::Everywhere,
            }),
            ProductMethod::TerminalRename => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Terminals,
                access: nessa_types::app_rights::AppRightAccess::Change,
                reach: nessa_types::app_rights::AppRightReach::Everywhere,
            }),
            ProductMethod::TerminalResumeSettings => None,
            ProductMethod::TerminalSetResumeSettings => None,
            ProductMethod::TerminalForgetSaved => None,
            ProductMethod::IssueCreate => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Issues,
                access: nessa_types::app_rights::AppRightAccess::Change,
                reach: nessa_types::app_rights::AppRightReach::Own,
            }),
            ProductMethod::IssueList => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Issues,
                access: nessa_types::app_rights::AppRightAccess::Read,
                reach: nessa_types::app_rights::AppRightReach::Own,
            }),
            ProductMethod::IssueRead => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Issues,
                access: nessa_types::app_rights::AppRightAccess::Read,
                reach: nessa_types::app_rights::AppRightReach::Own,
            }),
            ProductMethod::IssueSlot => None,
            ProductMethod::IssueSlotCall => None,
            ProductMethod::IssueSlotClose => None,
            ProductMethod::IssueReadText => None,
            ProductMethod::IssueUpdate => None,
            ProductMethod::IssueSetStatus => None,
            ProductMethod::IssueHandOff => None,
            ProductMethod::IssueSetHelper => None,
            ProductMethod::IssueComment => None,
            ProductMethod::IssueLinkExternal => None,
            ProductMethod::ChangesRead => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Projects,
                access: nessa_types::app_rights::AppRightAccess::Read,
                reach: nessa_types::app_rights::AppRightReach::Own,
            }),
            ProductMethod::ChangesFile => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Projects,
                access: nessa_types::app_rights::AppRightAccess::Read,
                reach: nessa_types::app_rights::AppRightReach::Own,
            }),
            ProductMethod::ChangesGuideRead => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Projects,
                access: nessa_types::app_rights::AppRightAccess::Read,
                reach: nessa_types::app_rights::AppRightReach::Own,
            }),
            ProductMethod::ChangesGuideSet => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Projects,
                access: nessa_types::app_rights::AppRightAccess::Change,
                reach: nessa_types::app_rights::AppRightReach::Own,
            }),
            ProductMethod::IssueReadSource => None,
            ProductMethod::IssueSetSource => None,
            ProductMethod::IssueSync => None,
            ProductMethod::IssueReadGithub => None,
            ProductMethod::IssueFollow => None,
            ProductMethod::IssueChildren => None,
            ProductMethod::ShareGrant => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Sharing,
                access: nessa_types::app_rights::AppRightAccess::Change,
                reach: nessa_types::app_rights::AppRightReach::Own,
            }),
            ProductMethod::ShareRevoke => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Sharing,
                access: nessa_types::app_rights::AppRightAccess::Change,
                reach: nessa_types::app_rights::AppRightReach::Own,
            }),
            ProductMethod::ShareList => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Sharing,
                access: nessa_types::app_rights::AppRightAccess::Read,
                reach: nessa_types::app_rights::AppRightReach::Own,
            }),
            ProductMethod::ShareReceived => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Sharing,
                access: nessa_types::app_rights::AppRightAccess::Read,
                reach: nessa_types::app_rights::AppRightReach::Everywhere,
            }),
            ProductMethod::ShareChats => None,
            ProductMethod::ShareCandidates => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Sharing,
                access: nessa_types::app_rights::AppRightAccess::Read,
                reach: nessa_types::app_rights::AppRightReach::Everywhere,
            }),
            ProductMethod::OrgKeys => None,
            ProductMethod::OrgAttestGateway => None,
            ProductMethod::OrgAttestSession => None,
            ProductMethod::ShareOffer => None,
            ProductMethod::ShareOfferRevoke => None,
            ProductMethod::ShareOffers => None,
            ProductMethod::OrgLink => None,
            ProductMethod::OrgGatewayProof => None,
            ProductMethod::OrgUnlink => None,
            ProductMethod::EnterpriseStatus => None,
            ProductMethod::EnterpriseLeave => None,
            ProductMethod::EnterpriseInspectInvite => None,
            ProductMethod::EnterpriseJoin => None,
            ProductMethod::EnterpriseRepin => None,
            ProductMethod::EnterpriseInvites => None,
            ProductMethod::EnterprisePrepareAdmin => None,
            ProductMethod::EnterpriseInvite => None,
            ProductMethod::EnterpriseWithdrawInvite => None,
            ProductMethod::EnterpriseRemoveOrg => None,
            ProductMethod::EnterpriseSetPolicy => None,
            ProductMethod::EnterpriseSetIdentity => None,
            ProductMethod::EnterpriseAdminsSet => None,
            ProductMethod::EnterprisePersonRename => None,
            ProductMethod::EnterprisePersonSuspend => None,
            ProductMethod::EnterprisePersonRemove => None,
            ProductMethod::EnterprisePersonRestore => None,
            ProductMethod::EnterprisePeople => None,
            ProductMethod::OrgPolicyGet => None,
            ProductMethod::OrgPolicySet => None,
            ProductMethod::DirectorySearch => None,
            ProductMethod::DirectoryTeams => None,
            ProductMethod::OrgLinkStatus => None,
            ProductMethod::GuestRefresh => None,
            ProductMethod::GuestKey => None,
            ProductMethod::GuestDial => None,
            ProductMethod::GuestHangUp => None,
            ProductMethod::VisitorStatement => None,
            ProductMethod::BudgetList => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Usage,
                access: nessa_types::app_rights::AppRightAccess::Read,
                reach: nessa_types::app_rights::AppRightReach::Everywhere,
            }),
            ProductMethod::BudgetSet => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Usage,
                access: nessa_types::app_rights::AppRightAccess::Change,
                reach: nessa_types::app_rights::AppRightReach::Everywhere,
            }),
            ProductMethod::BudgetRemove => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Usage,
                access: nessa_types::app_rights::AppRightAccess::Change,
                reach: nessa_types::app_rights::AppRightReach::Everywhere,
            }),
            ProductMethod::ModelUsageList => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Usage,
                access: nessa_types::app_rights::AppRightAccess::Read,
                reach: nessa_types::app_rights::AppRightReach::Everywhere,
            }),
            ProductMethod::UsageSummary => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Usage,
                access: nessa_types::app_rights::AppRightAccess::Read,
                reach: nessa_types::app_rights::AppRightReach::Everywhere,
            }),
            ProductMethod::ModelAccountGet => None,
            ProductMethod::ModelAccountSetKey => None,
            ProductMethod::ModelAccountClearKey => None,
            ProductMethod::ProfileList => None,
            ProductMethod::ProfileSave => None,
            ProductMethod::ProfileRemove => None,
            ProductMethod::ProfileAttachConnector => None,
            ProductMethod::ProfileDetachConnector => None,
            ProductMethod::ConnectorList => None,
            ProductMethod::ConnectorCreate => None,
            ProductMethod::ConnectorRemove => None,
            ProductMethod::ConversationSetProfile => None,
            ProductMethod::ConnectorAuthorize => None,
            ProductMethod::ConnectorRevoke => None,
            ProductMethod::GithubAppRead => None,
            ProductMethod::GithubAppRegister => None,
            ProductMethod::NessaCloudStatus => None,
            ProductMethod::NessaCloudSignIn => None,
            ProductMethod::NessaCloudCancelSignIn => None,
            ProductMethod::NessaCloudDisconnect => None,
            ProductMethod::NessaCloudHooksList => None,
            ProductMethod::NessaCloudHooksCreate => None,
            ProductMethod::NessaCloudHooksSetSigningSecret => None,
            ProductMethod::NessaCloudHooksRevoke => None,
            ProductMethod::NessaCloudHooksDeadLetters => None,
            ProductMethod::NessaCloudHooksDismissDeadLetter => None,
            ProductMethod::ArtifactCreate => None,
            ProductMethod::ArtifactRename => None,
            ProductMethod::ArtifactMove => None,
            ProductMethod::ArtifactDelete => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Artifacts,
                access: nessa_types::app_rights::AppRightAccess::Change,
                reach: nessa_types::app_rights::AppRightReach::Own,
            }),
            ProductMethod::ArtifactChats => None,
            ProductMethod::ArtifactLink => None,
            ProductMethod::ArtifactUnlink => None,
            ProductMethod::ArtifactFollow => None,
            ProductMethod::FolderList => None,
            ProductMethod::FolderCreate => None,
            ProductMethod::FolderRename => None,
            ProductMethod::FolderMove => None,
            ProductMethod::FolderDelete => None,
            ProductMethod::DocJoin => None,
            ProductMethod::DocKeep => None,
            ProductMethod::DocPersonKey => None,
            ProductMethod::DocPart => None,
            ProductMethod::DocChange => None,
            ProductMethod::DocPresence => None,
            ProductMethod::DocDone => None,
            ProductMethod::DocLeave => None,
            ProductMethod::PageList => None,
            ProductMethod::PageFind => None,
            ProductMethod::PageRead => None,
            ProductMethod::PageReleases => None,
            ProductMethod::PageSaves => None,
            ProductMethod::PageVisits => None,
            ProductMethod::PagePublish => None,
            ProductMethod::PageRestore => None,
            ProductMethod::PageRestoreSave => None,
            ProductMethod::PageSetAccess => None,
            ProductMethod::PageReplaceLink => None,
            ProductMethod::PageSetOptions => None,
            ProductMethod::PageSetLive => None,
            ProductMethod::PageSetServerUnlock => None,
            ProductMethod::PageTakeDown => None,
            ProductMethod::PageDelete => None,
            ProductMethod::PageInvite => None,
            ProductMethod::PageSetRole => None,
            ProductMethod::PageRemovePerson => None,
            ProductMethod::PagePublishDraft => None,
            ProductMethod::PageCloseDraft => None,
            ProductMethod::PagePeople => None,
            ProductMethod::PageCopy => None,
            ProductMethod::PageCheckOut => None,
            ProductMethod::PageStanding => None,
            ProductMethod::CopiesStatus => None,
            ProductMethod::CopiesSet => None,
            ProductMethod::CopiesSetArtifact => None,
            ProductMethod::CopiesComputers => None,
            ProductMethod::CopiesList => None,
            ProductMethod::CopiesFind => None,
            ProductMethod::CopiesRead => None,
            ProductMethod::AccountKeyStatus => None,
            ProductMethod::AccountKeyCreate => None,
            ProductMethod::AccountKeyRequestApproval => None,
            ProductMethod::AccountKeyConfirmRequest => None,
            ProductMethod::AccountKeyCancelRequest => None,
            ProductMethod::AccountKeyApprovals => None,
            ProductMethod::AccountKeyApprove => None,
            ProductMethod::AccountKeyDeny => None,
            ProductMethod::AccountKeyRecover => None,
            ProductMethod::AccountKeyDevices => None,
            ProductMethod::AccountKeyRemoveDevice => None,
            ProductMethod::AccountKeySignOutDevice => None,
            ProductMethod::AccountKeyReplaceCode => None,
            ProductMethod::AccountKeyAcceptReplaced => None,
            ProductMethod::AccountKeySetServerAccess => None,
            ProductMethod::AccountKeyUnlocks => None,
            ProductMethod::NessaCloudUsage => None,
            ProductMethod::ComputeAccounts => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Compute,
                access: nessa_types::app_rights::AppRightAccess::Read,
                reach: nessa_types::app_rights::AppRightReach::Everywhere,
            }),
            ProductMethod::ComputeConnect => None,
            ProductMethod::ComputeDisconnect => None,
            ProductMethod::ComputePrices => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Compute,
                access: nessa_types::app_rights::AppRightAccess::Read,
                reach: nessa_types::app_rights::AppRightReach::Everywhere,
            }),
            ProductMethod::ComputeOffers => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Compute,
                access: nessa_types::app_rights::AppRightAccess::Read,
                reach: nessa_types::app_rights::AppRightReach::Everywhere,
            }),
            ProductMethod::ComputeGroups => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Compute,
                access: nessa_types::app_rights::AppRightAccess::Read,
                reach: nessa_types::app_rights::AppRightReach::Everywhere,
            }),
            ProductMethod::ComputeGroup => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Compute,
                access: nessa_types::app_rights::AppRightAccess::Read,
                reach: nessa_types::app_rights::AppRightReach::Everywhere,
            }),
            ProductMethod::ComputeStart => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Compute,
                access: nessa_types::app_rights::AppRightAccess::Change,
                reach: nessa_types::app_rights::AppRightReach::Everywhere,
            }),
            ProductMethod::ComputeStop => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Compute,
                access: nessa_types::app_rights::AppRightAccess::Change,
                reach: nessa_types::app_rights::AppRightReach::Everywhere,
            }),
            ProductMethod::ComputeAddresses => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Compute,
                access: nessa_types::app_rights::AppRightAccess::Read,
                reach: nessa_types::app_rights::AppRightReach::Everywhere,
            }),
            ProductMethod::ComputeRun => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Compute,
                access: nessa_types::app_rights::AppRightAccess::Change,
                reach: nessa_types::app_rights::AppRightReach::Everywhere,
            }),
            ProductMethod::ComputeStartJob => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Compute,
                access: nessa_types::app_rights::AppRightAccess::Change,
                reach: nessa_types::app_rights::AppRightReach::Everywhere,
            }),
            ProductMethod::ComputeReadJob => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Compute,
                access: nessa_types::app_rights::AppRightAccess::Read,
                reach: nessa_types::app_rights::AppRightReach::Everywhere,
            }),
            ProductMethod::ComputeStopJob => Some(nessa_types::app_rights::AppMethodRight {
                group: nessa_types::app_rights::AppRightGroup::Compute,
                access: nessa_types::app_rights::AppRightAccess::Change,
                reach: nessa_types::app_rights::AppRightReach::Everywhere,
            }),
        }
    }

    pub const fn guest(self) -> bool {
        match self {
            ProductMethod::SessionAuthenticate => false,
            ProductMethod::AuthSession => false,
            ProductMethod::SessionRefresh => false,
            ProductMethod::ServerHealth => false,
            ProductMethod::ServerReach => false,
            ProductMethod::ProvidersCloseIssue => false,
            ProductMethod::ProvidersProbe => false,
            ProductMethod::ServerActivity => false,
            ProductMethod::ServerDrain => false,
            ProductMethod::ServerReopen => false,
            ProductMethod::CredentialIssue => false,
            ProductMethod::CredentialIssueWindow => false,
            ProductMethod::CredentialList => false,
            ProductMethod::CredentialRevoke => false,
            ProductMethod::GroupList => false,
            ProductMethod::GroupMembers => false,
            ProductMethod::GroupCreate => false,
            ProductMethod::PersonRename => false,
            ProductMethod::PersonMembership => false,
            ProductMethod::PersonInvite => false,
            ProductMethod::PersonInvites => false,
            ProductMethod::PersonWithdrawInvite => false,
            ProductMethod::PersonRemove => false,
            ProductMethod::PersonRestore => false,
            ProductMethod::PersonSetRole => false,
            ProductMethod::GroupRename => false,
            ProductMethod::GroupMove => false,
            ProductMethod::GroupDelete => false,
            ProductMethod::GroupAddMember => false,
            ProductMethod::GroupRemoveMember => false,
            ProductMethod::BrowserLoginCode => false,
            ProductMethod::ConversationCreate => false,
            ProductMethod::ConversationRead => true,
            ProductMethod::ConversationRecordsHead => false,
            ProductMethod::ConversationRecordsPage => false,
            ProductMethod::ConversationList => false,
            ProductMethod::ConversationObserve => true,
            ProductMethod::ConversationSend => true,
            ProductMethod::ConversationSteer => true,
            ProductMethod::ConversationRemove => false,
            ProductMethod::ConversationStop => true,
            ProductMethod::ConversationReceipt => true,
            ProductMethod::ConversationMessage => true,
            ProductMethod::ConversationMessageStatus => true,
            ProductMethod::ConversationAnswer => true,
            ProductMethod::ConversationPermissionReview => true,
            ProductMethod::ConversationQuestionReview => true,
            ProductMethod::ConversationAnswerQuestion => true,
            ProductMethod::ConversationCancel => false,
            ProductMethod::ConversationClose => false,
            ProductMethod::ConversationArchive => false,
            ProductMethod::ConversationUnarchive => false,
            ProductMethod::ConversationRename => false,
            ProductMethod::ConversationDecisions => true,
            ProductMethod::ConversationPauseAutoPick => false,
            ProductMethod::DecisionExplain => false,
            ProductMethod::DecisionLog => false,
            ProductMethod::DecisionOverview => false,
            ProductMethod::DecisionHelperSettings => false,
            ProductMethod::DecisionSetHelper => false,
            ProductMethod::DecisionHelperQueue => false,
            ProductMethod::DecisionShowAnyway => false,
            ProductMethod::DecisionForgetNote => false,
            ProductMethod::ProjectRules => false,
            ProductMethod::RuleChange => false,
            ProductMethod::ConversationDelete => false,
            ProductMethod::ConversationReorder => false,
            ProductMethod::ArtifactRead => true,
            ProductMethod::ArtifactGet => true,
            ProductMethod::ArtifactVersions => true,
            ProductMethod::ArtifactLibrary => false,
            ProductMethod::ArtifactOpened => false,
            ProductMethod::ArtifactRevise => false,
            ProductMethod::ArtifactSave => false,
            ProductMethod::TabOpen => false,
            ProductMethod::RecordList => false,
            ProductMethod::RecordRead => false,
            ProductMethod::RecordWrite => false,
            ProductMethod::RecordDelete => false,
            ProductMethod::ReferenceOpen => false,
            ProductMethod::ArtifactComments => true,
            ProductMethod::ArtifactReplies => true,
            ProductMethod::ArtifactComment => true,
            ProductMethod::ArtifactReply => true,
            ProductMethod::ArtifactResolve => true,
            ProductMethod::AttachmentBegin => false,
            ProductMethod::AttachmentWrite => false,
            ProductMethod::AgentAccountList => false,
            ProductMethod::AgentAccountAdd => false,
            ProductMethod::AgentAccountRename => false,
            ProductMethod::AgentAccountSetDefault => false,
            ProductMethod::AgentAccountSetKey => false,
            ProductMethod::AgentAccountRemove => false,
            ProductMethod::AgentAccountSignInCommand => false,
            ProductMethod::AwayKeyList => false,
            ProductMethod::AwayKeySave => false,
            ProductMethod::AwayKeyForget => false,
            ProductMethod::AwayKeyLend => false,
            ProductMethod::AgentsList => false,
            ProductMethod::AgentsDescribe => false,
            ProductMethod::AgentsApplyLaunchSources => false,
            ProductMethod::AgentsSetLaunchSource => false,
            ProductMethod::AgentsSetNativeHooks => false,
            ProductMethod::AgentsFollow => false,
            ProductMethod::FollowsStop => true,
            ProductMethod::AgentsRuntimeStatus => false,
            ProductMethod::AgentsRecheckRuntimes => false,
            ProductMethod::AgentsSetExecutablePath => false,
            ProductMethod::AgentsSetEnabled => false,
            ProductMethod::ConversationSetApprovalMode => false,
            ProductMethod::ConversationSetUsageLimitAutoContinue => false,
            ProductMethod::ConversationCatalogueHead => false,
            ProductMethod::ConversationCatalogueManifest => false,
            ProductMethod::ConversationCatalogueResolve => false,
            ProductMethod::McpCallTool => false,
            ProductMethod::McpReadResource => false,
            ProductMethod::McpReleaseApp => false,
            ProductMethod::McpSendMessage => false,
            ProductMethod::McpUpdateModelContext => false,
            ProductMethod::McpServersList => false,
            ProductMethod::McpServersSave => false,
            ProductMethod::McpServersRemove => false,
            ProductMethod::McpServersInspect => false,
            ProductMethod::McpServersAuthorize => false,
            ProductMethod::McpServersRevoke => false,
            ProductMethod::AppsTrusted => false,
            ProductMethod::AppsUntrust => false,
            ProductMethod::AppsStarter => false,
            ProductMethod::AppsReview => false,
            ProductMethod::AppsInstall => false,
            ProductMethod::AppsUpdate => false,
            ProductMethod::AppsInstalled => false,
            ProductMethod::AppsRead => false,
            ProductMethod::AppsCatalogue => false,
            ProductMethod::AppsCatalogueRead => false,
            ProductMethod::AppsUninstall => false,
            ProductMethod::AppsApproveVersion => false,
            ProductMethod::AppsBlockSource => false,
            ProductMethod::AppsSetMounted => false,
            ProductMethod::AppsPermissions => false,
            ProductMethod::AppsSetPermission => false,
            ProductMethod::AppsIssueCredential => false,
            ProductMethod::AppsRevokeCredentials => false,
            ProductMethod::AppsStop => false,
            ProductMethod::AppsTransferBegin => false,
            ProductMethod::AppsTransferWrite => false,
            ProductMethod::AppsTransferRead => false,
            ProductMethod::PhoneEndpoint => false,
            ProductMethod::PhoneAuthorize => false,
            ProductMethod::PhoneStatus => false,
            ProductMethod::PairingCreate => false,
            ProductMethod::PairingPending => false,
            ProductMethod::PairingStatus => false,
            ProductMethod::PairingApprove => false,
            ProductMethod::PairingDeny => false,
            ProductMethod::PairingCancel => false,
            ProductMethod::PairingSetLinking => false,
            ProductMethod::PairingSetTunnel => false,
            ProductMethod::PairingTunnel => false,
            ProductMethod::GithubLiveEvents => false,
            ProductMethod::GithubStatus => false,
            ProductMethod::GithubConnect => false,
            ProductMethod::DevicesList => false,
            ProductMethod::GithubCancel => false,
            ProductMethod::GithubDisconnect => false,
            ProductMethod::GithubRepositories => false,
            ProductMethod::GithubFeed => false,
            ProductMethod::GithubComments => false,
            ProductMethod::GithubAddComment => false,
            ProductMethod::GithubReactComment => false,
            ProductMethod::GithubUnreactComment => false,
            ProductMethod::PeerEnroll => false,
            ProductMethod::PeerList => false,
            ProductMethod::PeerForget => false,
            ProductMethod::PeerRelay => false,
            ProductMethod::PeerFollow => false,
            ProductMethod::RemoteList => false,
            ProductMethod::RemoteAdd => false,
            ProductMethod::RemoteRemove => false,
            ProductMethod::RemoteCredential => false,
            ProductMethod::GrantsFollow => false,
            ProductMethod::ConversationSubscribe => true,
            ProductMethod::ConversationFollowList => false,
            ProductMethod::ConversationUnsubscribe => true,
            ProductMethod::ConversationShare => false,
            ProductMethod::ConversationUnshare => false,
            ProductMethod::ConversationShares => false,
            ProductMethod::DirectoryShare => false,
            ProductMethod::DirectoryRevoke => false,
            ProductMethod::DirectoryGrants => false,
            ProductMethod::ConversationPermissionRules => false,
            ProductMethod::ConversationRevokePermissionRule => false,
            ProductMethod::WorkspacePublish => false,
            ProductMethod::WorkspaceAnswer => false,
            ProductMethod::WorkspaceRead => false,
            ProductMethod::WorkspaceArrange => false,
            ProductMethod::WorkspaceClosePane => false,
            ProductMethod::ChannelCreate => false,
            ProductMethod::OwnerTransfer => false,
            ProductMethod::OwnerChoices => false,
            ProductMethod::OwnerPeople => false,
            ProductMethod::ChannelList => false,
            ProductMethod::ChannelSetCoordinator => false,
            ProductMethod::ChannelSetDefaults => false,
            ProductMethod::ChannelSetHome => false,
            ProductMethod::ChannelFolderPack => false,
            ProductMethod::ChannelFolderRead => false,
            ProductMethod::ChannelIcon => false,
            ProductMethod::ChannelFolderSeed => false,
            ProductMethod::ReplyStyleRead => false,
            ProductMethod::ReplyStyleSet => false,
            ProductMethod::ConversationSubscribeEvents => true,
            ProductMethod::ConversationReadEarlier => true,
            ProductMethod::ConversationWhoami => false,
            ProductMethod::ConversationReadTranscript => false,
            ProductMethod::ConversationSearchTranscript => false,
            ProductMethod::ConversationReadAttachment => false,
            ProductMethod::ConversationPeek => true,
            ProductMethod::ConversationSetModel => false,
            ProductMethod::ConversationSwitchAgent => false,
            ProductMethod::ConversationStartFresh => false,
            ProductMethod::ConversationFork => false,
            ProductMethod::VaultStatus => false,
            ProductMethod::VaultSetup => false,
            ProductMethod::VaultUnlock => false,
            ProductMethod::VaultChangePassphrase => false,
            ProductMethod::VaultMakeRecoveryCode => false,
            ProductMethod::VaultConfirmRecoveryCode => false,
            ProductMethod::VaultUnlockWithRecoveryCode => false,
            ProductMethod::VaultLock => false,
            ProductMethod::BoatStatus => false,
            ProductMethod::BoatSave => false,
            ProductMethod::BoatSignIn => false,
            ProductMethod::BoatCancelSignIn => false,
            ProductMethod::BoatDisconnect => false,
            ProductMethod::Agent37Status => false,
            ProductMethod::Agent37Save => false,
            ProductMethod::Agent37Disconnect => false,
            ProductMethod::CloudRead => false,
            ProductMethod::CloudChoose => false,
            ProductMethod::PreviewOpen => false,
            ProductMethod::CloudAwsProfiles => false,
            ProductMethod::CloudAwsBegin => false,
            ProductMethod::CloudAwsRead => false,
            ProductMethod::CloudAwsPlan => false,
            ProductMethod::CloudAwsBack => false,
            ProductMethod::CloudAwsApprove => false,
            ProductMethod::CloudAwsRemove => false,
            ProductMethod::CloudAwsAgain => false,
            ProductMethod::CloudAwsClose => false,
            ProductMethod::CloudAwsGateway => false,
            ProductMethod::CloudBoxesList => false,
            ProductMethod::CloudBoxesCreate => false,
            ProductMethod::CloudBoxesEnsure => false,
            ProductMethod::CloudBoxesWake => false,
            ProductMethod::CloudBoxesSleep => false,
            ProductMethod::CloudBoxesRename => false,
            ProductMethod::CloudBoxesDelete => false,
            ProductMethod::CloudBoxesRemove => false,
            ProductMethod::ConversationWebhookCursor => false,
            ProductMethod::ConversationWebhookReset => false,
            ProductMethod::ConversationResetSandbox => false,
            ProductMethod::VoiceStatus => false,
            ProductMethod::VoiceSaveKey => false,
            ProductMethod::VoiceForgetKey => false,
            ProductMethod::VoiceStartCall => false,
            ProductMethod::VoiceRead => false,
            ProductMethod::VoiceRenewCall => false,
            ProductMethod::VoiceEndCall => false,
            ProductMethod::TerminalOpen => false,
            ProductMethod::TerminalList => false,
            ProductMethod::TerminalAttach => false,
            ProductMethod::TerminalFocus => false,
            ProductMethod::TerminalFit => false,
            ProductMethod::TerminalDetach => false,
            ProductMethod::TerminalInput => false,
            ProductMethod::TerminalHistory => false,
            ProductMethod::TerminalRead => false,
            ProductMethod::TerminalClose => false,
            ProductMethod::TerminalRename => false,
            ProductMethod::TerminalResumeSettings => false,
            ProductMethod::TerminalSetResumeSettings => false,
            ProductMethod::TerminalForgetSaved => false,
            ProductMethod::IssueCreate => false,
            ProductMethod::IssueList => true,
            ProductMethod::IssueRead => true,
            ProductMethod::IssueSlot => false,
            ProductMethod::IssueSlotCall => false,
            ProductMethod::IssueSlotClose => false,
            ProductMethod::IssueReadText => true,
            ProductMethod::IssueUpdate => false,
            ProductMethod::IssueSetStatus => false,
            ProductMethod::IssueHandOff => false,
            ProductMethod::IssueSetHelper => false,
            ProductMethod::IssueComment => true,
            ProductMethod::IssueLinkExternal => false,
            ProductMethod::ChangesRead => false,
            ProductMethod::ChangesFile => false,
            ProductMethod::ChangesGuideRead => false,
            ProductMethod::ChangesGuideSet => false,
            ProductMethod::IssueReadSource => false,
            ProductMethod::IssueSetSource => false,
            ProductMethod::IssueSync => false,
            ProductMethod::IssueReadGithub => false,
            ProductMethod::IssueFollow => true,
            ProductMethod::IssueChildren => true,
            ProductMethod::ShareGrant => false,
            ProductMethod::ShareRevoke => false,
            ProductMethod::ShareList => false,
            ProductMethod::ShareReceived => true,
            ProductMethod::ShareChats => true,
            ProductMethod::ShareCandidates => false,
            ProductMethod::OrgKeys => false,
            ProductMethod::OrgAttestGateway => false,
            ProductMethod::OrgAttestSession => false,
            ProductMethod::ShareOffer => false,
            ProductMethod::ShareOfferRevoke => false,
            ProductMethod::ShareOffers => false,
            ProductMethod::OrgLink => false,
            ProductMethod::OrgGatewayProof => false,
            ProductMethod::OrgUnlink => false,
            ProductMethod::EnterpriseStatus => false,
            ProductMethod::EnterpriseLeave => false,
            ProductMethod::EnterpriseInspectInvite => false,
            ProductMethod::EnterpriseJoin => false,
            ProductMethod::EnterpriseRepin => false,
            ProductMethod::EnterpriseInvites => false,
            ProductMethod::EnterprisePrepareAdmin => false,
            ProductMethod::EnterpriseInvite => false,
            ProductMethod::EnterpriseWithdrawInvite => false,
            ProductMethod::EnterpriseRemoveOrg => false,
            ProductMethod::EnterpriseSetPolicy => false,
            ProductMethod::EnterpriseSetIdentity => false,
            ProductMethod::EnterpriseAdminsSet => false,
            ProductMethod::EnterprisePersonRename => false,
            ProductMethod::EnterprisePersonSuspend => false,
            ProductMethod::EnterprisePersonRemove => false,
            ProductMethod::EnterprisePersonRestore => false,
            ProductMethod::EnterprisePeople => false,
            ProductMethod::OrgPolicyGet => false,
            ProductMethod::OrgPolicySet => false,
            ProductMethod::DirectorySearch => false,
            ProductMethod::DirectoryTeams => false,
            ProductMethod::OrgLinkStatus => false,
            ProductMethod::GuestRefresh => true,
            ProductMethod::GuestKey => false,
            ProductMethod::GuestDial => false,
            ProductMethod::GuestHangUp => false,
            ProductMethod::VisitorStatement => false,
            ProductMethod::BudgetList => false,
            ProductMethod::BudgetSet => false,
            ProductMethod::BudgetRemove => false,
            ProductMethod::ModelUsageList => false,
            ProductMethod::UsageSummary => false,
            ProductMethod::ModelAccountGet => false,
            ProductMethod::ModelAccountSetKey => false,
            ProductMethod::ModelAccountClearKey => false,
            ProductMethod::ProfileList => false,
            ProductMethod::ProfileSave => false,
            ProductMethod::ProfileRemove => false,
            ProductMethod::ProfileAttachConnector => false,
            ProductMethod::ProfileDetachConnector => false,
            ProductMethod::ConnectorList => false,
            ProductMethod::ConnectorCreate => false,
            ProductMethod::ConnectorRemove => false,
            ProductMethod::ConversationSetProfile => false,
            ProductMethod::ConnectorAuthorize => false,
            ProductMethod::ConnectorRevoke => false,
            ProductMethod::GithubAppRead => false,
            ProductMethod::GithubAppRegister => false,
            ProductMethod::NessaCloudStatus => false,
            ProductMethod::NessaCloudSignIn => false,
            ProductMethod::NessaCloudCancelSignIn => false,
            ProductMethod::NessaCloudDisconnect => false,
            ProductMethod::NessaCloudHooksList => false,
            ProductMethod::NessaCloudHooksCreate => false,
            ProductMethod::NessaCloudHooksSetSigningSecret => false,
            ProductMethod::NessaCloudHooksRevoke => false,
            ProductMethod::NessaCloudHooksDeadLetters => false,
            ProductMethod::NessaCloudHooksDismissDeadLetter => false,
            ProductMethod::ArtifactCreate => false,
            ProductMethod::ArtifactRename => false,
            ProductMethod::ArtifactMove => false,
            ProductMethod::ArtifactDelete => false,
            ProductMethod::ArtifactChats => false,
            ProductMethod::ArtifactLink => false,
            ProductMethod::ArtifactUnlink => false,
            ProductMethod::ArtifactFollow => false,
            ProductMethod::FolderList => false,
            ProductMethod::FolderCreate => false,
            ProductMethod::FolderRename => false,
            ProductMethod::FolderMove => false,
            ProductMethod::FolderDelete => false,
            ProductMethod::DocJoin => false,
            ProductMethod::DocKeep => false,
            ProductMethod::DocPersonKey => false,
            ProductMethod::DocPart => false,
            ProductMethod::DocChange => false,
            ProductMethod::DocPresence => false,
            ProductMethod::DocDone => false,
            ProductMethod::DocLeave => false,
            ProductMethod::PageList => false,
            ProductMethod::PageFind => false,
            ProductMethod::PageRead => false,
            ProductMethod::PageReleases => false,
            ProductMethod::PageSaves => false,
            ProductMethod::PageVisits => false,
            ProductMethod::PagePublish => false,
            ProductMethod::PageRestore => false,
            ProductMethod::PageRestoreSave => false,
            ProductMethod::PageSetAccess => false,
            ProductMethod::PageReplaceLink => false,
            ProductMethod::PageSetOptions => false,
            ProductMethod::PageSetLive => false,
            ProductMethod::PageSetServerUnlock => false,
            ProductMethod::PageTakeDown => false,
            ProductMethod::PageDelete => false,
            ProductMethod::PageInvite => false,
            ProductMethod::PageSetRole => false,
            ProductMethod::PageRemovePerson => false,
            ProductMethod::PagePublishDraft => false,
            ProductMethod::PageCloseDraft => false,
            ProductMethod::PagePeople => false,
            ProductMethod::PageCopy => false,
            ProductMethod::PageCheckOut => false,
            ProductMethod::PageStanding => false,
            ProductMethod::CopiesStatus => false,
            ProductMethod::CopiesSet => false,
            ProductMethod::CopiesSetArtifact => false,
            ProductMethod::CopiesComputers => false,
            ProductMethod::CopiesList => false,
            ProductMethod::CopiesFind => false,
            ProductMethod::CopiesRead => false,
            ProductMethod::AccountKeyStatus => false,
            ProductMethod::AccountKeyCreate => false,
            ProductMethod::AccountKeyRequestApproval => false,
            ProductMethod::AccountKeyConfirmRequest => false,
            ProductMethod::AccountKeyCancelRequest => false,
            ProductMethod::AccountKeyApprovals => false,
            ProductMethod::AccountKeyApprove => false,
            ProductMethod::AccountKeyDeny => false,
            ProductMethod::AccountKeyRecover => false,
            ProductMethod::AccountKeyDevices => false,
            ProductMethod::AccountKeyRemoveDevice => false,
            ProductMethod::AccountKeySignOutDevice => false,
            ProductMethod::AccountKeyReplaceCode => false,
            ProductMethod::AccountKeyAcceptReplaced => false,
            ProductMethod::AccountKeySetServerAccess => false,
            ProductMethod::AccountKeyUnlocks => false,
            ProductMethod::NessaCloudUsage => false,
            ProductMethod::ComputeAccounts => false,
            ProductMethod::ComputeConnect => false,
            ProductMethod::ComputeDisconnect => false,
            ProductMethod::ComputePrices => false,
            ProductMethod::ComputeOffers => false,
            ProductMethod::ComputeGroups => false,
            ProductMethod::ComputeGroup => false,
            ProductMethod::ComputeStart => false,
            ProductMethod::ComputeStop => false,
            ProductMethod::ComputeAddresses => false,
            ProductMethod::ComputeRun => false,
            ProductMethod::ComputeStartJob => false,
            ProductMethod::ComputeReadJob => false,
            ProductMethod::ComputeStopJob => false,
        }
    }

    pub const fn changes(self) -> bool {
        match self {
            ProductMethod::SessionAuthenticate => true,
            ProductMethod::AuthSession => false,
            ProductMethod::SessionRefresh => true,
            ProductMethod::ServerHealth => false,
            ProductMethod::ServerReach => false,
            ProductMethod::ProvidersCloseIssue => true,
            ProductMethod::ProvidersProbe => true,
            ProductMethod::ServerActivity => false,
            ProductMethod::ServerDrain => true,
            ProductMethod::ServerReopen => true,
            ProductMethod::CredentialIssue => true,
            ProductMethod::CredentialIssueWindow => true,
            ProductMethod::CredentialList => false,
            ProductMethod::CredentialRevoke => true,
            ProductMethod::GroupList => false,
            ProductMethod::GroupMembers => false,
            ProductMethod::GroupCreate => true,
            ProductMethod::PersonRename => true,
            ProductMethod::PersonMembership => false,
            ProductMethod::PersonInvite => true,
            ProductMethod::PersonInvites => false,
            ProductMethod::PersonWithdrawInvite => true,
            ProductMethod::PersonRemove => true,
            ProductMethod::PersonRestore => true,
            ProductMethod::PersonSetRole => true,
            ProductMethod::GroupRename => true,
            ProductMethod::GroupMove => true,
            ProductMethod::GroupDelete => true,
            ProductMethod::GroupAddMember => true,
            ProductMethod::GroupRemoveMember => true,
            ProductMethod::BrowserLoginCode => true,
            ProductMethod::ConversationCreate => true,
            ProductMethod::ConversationRead => false,
            ProductMethod::ConversationRecordsHead => false,
            ProductMethod::ConversationRecordsPage => false,
            ProductMethod::ConversationList => false,
            ProductMethod::ConversationObserve => false,
            ProductMethod::ConversationSend => true,
            ProductMethod::ConversationSteer => true,
            ProductMethod::ConversationRemove => true,
            ProductMethod::ConversationStop => true,
            ProductMethod::ConversationReceipt => false,
            ProductMethod::ConversationMessage => true,
            ProductMethod::ConversationMessageStatus => false,
            ProductMethod::ConversationAnswer => true,
            ProductMethod::ConversationPermissionReview => false,
            ProductMethod::ConversationQuestionReview => false,
            ProductMethod::ConversationAnswerQuestion => true,
            ProductMethod::ConversationCancel => true,
            ProductMethod::ConversationClose => true,
            ProductMethod::ConversationArchive => true,
            ProductMethod::ConversationUnarchive => true,
            ProductMethod::ConversationRename => true,
            ProductMethod::ConversationDecisions => false,
            ProductMethod::ConversationPauseAutoPick => true,
            ProductMethod::DecisionExplain => true,
            ProductMethod::DecisionLog => false,
            ProductMethod::DecisionOverview => false,
            ProductMethod::DecisionHelperSettings => false,
            ProductMethod::DecisionSetHelper => true,
            ProductMethod::DecisionHelperQueue => false,
            ProductMethod::DecisionShowAnyway => true,
            ProductMethod::DecisionForgetNote => true,
            ProductMethod::ProjectRules => false,
            ProductMethod::RuleChange => true,
            ProductMethod::ConversationDelete => true,
            ProductMethod::ConversationReorder => true,
            ProductMethod::ArtifactRead => false,
            ProductMethod::ArtifactGet => false,
            ProductMethod::ArtifactVersions => false,
            ProductMethod::ArtifactLibrary => false,
            ProductMethod::ArtifactOpened => true,
            ProductMethod::ArtifactRevise => true,
            ProductMethod::ArtifactSave => true,
            ProductMethod::TabOpen => true,
            ProductMethod::RecordList => false,
            ProductMethod::RecordRead => false,
            ProductMethod::RecordWrite => true,
            ProductMethod::RecordDelete => true,
            ProductMethod::ReferenceOpen => true,
            ProductMethod::ArtifactComments => false,
            ProductMethod::ArtifactReplies => false,
            ProductMethod::ArtifactComment => true,
            ProductMethod::ArtifactReply => true,
            ProductMethod::ArtifactResolve => true,
            ProductMethod::AttachmentBegin => true,
            ProductMethod::AttachmentWrite => true,
            ProductMethod::AgentAccountList => false,
            ProductMethod::AgentAccountAdd => true,
            ProductMethod::AgentAccountRename => true,
            ProductMethod::AgentAccountSetDefault => true,
            ProductMethod::AgentAccountSetKey => true,
            ProductMethod::AgentAccountRemove => true,
            ProductMethod::AgentAccountSignInCommand => false,
            ProductMethod::AwayKeyList => false,
            ProductMethod::AwayKeySave => true,
            ProductMethod::AwayKeyForget => true,
            ProductMethod::AwayKeyLend => true,
            ProductMethod::AgentsList => false,
            ProductMethod::AgentsDescribe => false,
            ProductMethod::AgentsApplyLaunchSources => true,
            ProductMethod::AgentsSetLaunchSource => true,
            ProductMethod::AgentsSetNativeHooks => true,
            ProductMethod::AgentsFollow => false,
            ProductMethod::FollowsStop => false,
            ProductMethod::AgentsRuntimeStatus => false,
            ProductMethod::AgentsRecheckRuntimes => true,
            ProductMethod::AgentsSetExecutablePath => true,
            ProductMethod::AgentsSetEnabled => true,
            ProductMethod::ConversationSetApprovalMode => true,
            ProductMethod::ConversationSetUsageLimitAutoContinue => true,
            ProductMethod::ConversationCatalogueHead => false,
            ProductMethod::ConversationCatalogueManifest => false,
            ProductMethod::ConversationCatalogueResolve => false,
            ProductMethod::McpCallTool => true,
            ProductMethod::McpReadResource => true,
            ProductMethod::McpReleaseApp => true,
            ProductMethod::McpSendMessage => true,
            ProductMethod::McpUpdateModelContext => true,
            ProductMethod::McpServersList => false,
            ProductMethod::McpServersSave => true,
            ProductMethod::McpServersRemove => true,
            ProductMethod::McpServersInspect => true,
            ProductMethod::McpServersAuthorize => true,
            ProductMethod::McpServersRevoke => true,
            ProductMethod::AppsTrusted => false,
            ProductMethod::AppsUntrust => true,
            ProductMethod::AppsStarter => false,
            ProductMethod::AppsReview => false,
            ProductMethod::AppsInstall => true,
            ProductMethod::AppsUpdate => true,
            ProductMethod::AppsInstalled => false,
            ProductMethod::AppsRead => false,
            ProductMethod::AppsCatalogue => false,
            ProductMethod::AppsCatalogueRead => false,
            ProductMethod::AppsUninstall => true,
            ProductMethod::AppsApproveVersion => true,
            ProductMethod::AppsBlockSource => true,
            ProductMethod::AppsSetMounted => true,
            ProductMethod::AppsPermissions => false,
            ProductMethod::AppsSetPermission => true,
            ProductMethod::AppsIssueCredential => true,
            ProductMethod::AppsRevokeCredentials => true,
            ProductMethod::AppsStop => true,
            ProductMethod::AppsTransferBegin => true,
            ProductMethod::AppsTransferWrite => true,
            ProductMethod::AppsTransferRead => true,
            ProductMethod::PhoneEndpoint => false,
            ProductMethod::PhoneAuthorize => true,
            ProductMethod::PhoneStatus => false,
            ProductMethod::PairingCreate => true,
            ProductMethod::PairingPending => false,
            ProductMethod::PairingStatus => false,
            ProductMethod::PairingApprove => true,
            ProductMethod::PairingDeny => true,
            ProductMethod::PairingCancel => true,
            ProductMethod::PairingSetLinking => true,
            ProductMethod::PairingSetTunnel => true,
            ProductMethod::PairingTunnel => false,
            ProductMethod::GithubLiveEvents => true,
            ProductMethod::GithubStatus => false,
            ProductMethod::GithubConnect => true,
            ProductMethod::DevicesList => false,
            ProductMethod::GithubCancel => true,
            ProductMethod::GithubDisconnect => true,
            ProductMethod::GithubRepositories => false,
            ProductMethod::GithubFeed => false,
            ProductMethod::GithubComments => false,
            ProductMethod::GithubAddComment => true,
            ProductMethod::GithubReactComment => true,
            ProductMethod::GithubUnreactComment => true,
            ProductMethod::PeerEnroll => true,
            ProductMethod::PeerList => false,
            ProductMethod::PeerForget => true,
            ProductMethod::PeerRelay => true,
            ProductMethod::PeerFollow => true,
            ProductMethod::RemoteList => false,
            ProductMethod::RemoteAdd => true,
            ProductMethod::RemoteRemove => true,
            ProductMethod::RemoteCredential => true,
            ProductMethod::GrantsFollow => false,
            ProductMethod::ConversationSubscribe => false,
            ProductMethod::ConversationFollowList => false,
            ProductMethod::ConversationUnsubscribe => false,
            ProductMethod::ConversationShare => true,
            ProductMethod::ConversationUnshare => true,
            ProductMethod::ConversationShares => false,
            ProductMethod::DirectoryShare => true,
            ProductMethod::DirectoryRevoke => true,
            ProductMethod::DirectoryGrants => false,
            ProductMethod::ConversationPermissionRules => false,
            ProductMethod::ConversationRevokePermissionRule => true,
            ProductMethod::WorkspacePublish => true,
            ProductMethod::WorkspaceAnswer => true,
            ProductMethod::WorkspaceRead => false,
            ProductMethod::WorkspaceArrange => true,
            ProductMethod::WorkspaceClosePane => true,
            ProductMethod::ChannelCreate => true,
            ProductMethod::OwnerTransfer => true,
            ProductMethod::OwnerChoices => false,
            ProductMethod::OwnerPeople => false,
            ProductMethod::ChannelList => false,
            ProductMethod::ChannelSetCoordinator => true,
            ProductMethod::ChannelSetDefaults => true,
            ProductMethod::ChannelSetHome => true,
            ProductMethod::ChannelFolderPack => true,
            ProductMethod::ChannelFolderRead => false,
            ProductMethod::ChannelIcon => false,
            ProductMethod::ChannelFolderSeed => true,
            ProductMethod::ReplyStyleRead => false,
            ProductMethod::ReplyStyleSet => true,
            ProductMethod::ConversationSubscribeEvents => false,
            ProductMethod::ConversationReadEarlier => false,
            ProductMethod::ConversationWhoami => false,
            ProductMethod::ConversationReadTranscript => false,
            ProductMethod::ConversationSearchTranscript => false,
            ProductMethod::ConversationReadAttachment => false,
            ProductMethod::ConversationPeek => false,
            ProductMethod::ConversationSetModel => true,
            ProductMethod::ConversationSwitchAgent => true,
            ProductMethod::ConversationStartFresh => true,
            ProductMethod::ConversationFork => true,
            ProductMethod::VaultStatus => false,
            ProductMethod::VaultSetup => true,
            ProductMethod::VaultUnlock => true,
            ProductMethod::VaultChangePassphrase => true,
            ProductMethod::VaultMakeRecoveryCode => true,
            ProductMethod::VaultConfirmRecoveryCode => true,
            ProductMethod::VaultUnlockWithRecoveryCode => true,
            ProductMethod::VaultLock => true,
            ProductMethod::BoatStatus => false,
            ProductMethod::BoatSave => true,
            ProductMethod::BoatSignIn => true,
            ProductMethod::BoatCancelSignIn => true,
            ProductMethod::BoatDisconnect => true,
            ProductMethod::Agent37Status => false,
            ProductMethod::Agent37Save => true,
            ProductMethod::Agent37Disconnect => true,
            ProductMethod::CloudRead => false,
            ProductMethod::CloudChoose => true,
            ProductMethod::PreviewOpen => true,
            ProductMethod::CloudAwsProfiles => false,
            ProductMethod::CloudAwsBegin => true,
            ProductMethod::CloudAwsRead => false,
            ProductMethod::CloudAwsPlan => true,
            ProductMethod::CloudAwsBack => true,
            ProductMethod::CloudAwsApprove => true,
            ProductMethod::CloudAwsRemove => true,
            ProductMethod::CloudAwsAgain => true,
            ProductMethod::CloudAwsClose => true,
            ProductMethod::CloudAwsGateway => false,
            ProductMethod::CloudBoxesList => false,
            ProductMethod::CloudBoxesCreate => true,
            ProductMethod::CloudBoxesEnsure => true,
            ProductMethod::CloudBoxesWake => true,
            ProductMethod::CloudBoxesSleep => true,
            ProductMethod::CloudBoxesRename => true,
            ProductMethod::CloudBoxesDelete => true,
            ProductMethod::CloudBoxesRemove => true,
            ProductMethod::ConversationWebhookCursor => true,
            ProductMethod::ConversationWebhookReset => true,
            ProductMethod::ConversationResetSandbox => true,
            ProductMethod::VoiceStatus => false,
            ProductMethod::VoiceSaveKey => true,
            ProductMethod::VoiceForgetKey => true,
            ProductMethod::VoiceStartCall => true,
            ProductMethod::VoiceRead => false,
            ProductMethod::VoiceRenewCall => true,
            ProductMethod::VoiceEndCall => true,
            ProductMethod::TerminalOpen => true,
            ProductMethod::TerminalList => false,
            ProductMethod::TerminalAttach => true,
            ProductMethod::TerminalFocus => true,
            ProductMethod::TerminalFit => true,
            ProductMethod::TerminalDetach => true,
            ProductMethod::TerminalInput => true,
            ProductMethod::TerminalHistory => false,
            ProductMethod::TerminalRead => false,
            ProductMethod::TerminalClose => true,
            ProductMethod::TerminalRename => true,
            ProductMethod::TerminalResumeSettings => false,
            ProductMethod::TerminalSetResumeSettings => true,
            ProductMethod::TerminalForgetSaved => true,
            ProductMethod::IssueCreate => true,
            ProductMethod::IssueList => false,
            ProductMethod::IssueRead => false,
            ProductMethod::IssueSlot => true,
            ProductMethod::IssueSlotCall => true,
            ProductMethod::IssueSlotClose => true,
            ProductMethod::IssueReadText => false,
            ProductMethod::IssueUpdate => true,
            ProductMethod::IssueSetStatus => true,
            ProductMethod::IssueHandOff => true,
            ProductMethod::IssueSetHelper => true,
            ProductMethod::IssueComment => true,
            ProductMethod::IssueLinkExternal => true,
            ProductMethod::ChangesRead => false,
            ProductMethod::ChangesFile => false,
            ProductMethod::ChangesGuideRead => false,
            ProductMethod::ChangesGuideSet => true,
            ProductMethod::IssueReadSource => false,
            ProductMethod::IssueSetSource => true,
            ProductMethod::IssueSync => true,
            ProductMethod::IssueReadGithub => false,
            ProductMethod::IssueFollow => false,
            ProductMethod::IssueChildren => false,
            ProductMethod::ShareGrant => true,
            ProductMethod::ShareRevoke => true,
            ProductMethod::ShareList => false,
            ProductMethod::ShareReceived => false,
            ProductMethod::ShareChats => false,
            ProductMethod::ShareCandidates => false,
            ProductMethod::OrgKeys => false,
            ProductMethod::OrgAttestGateway => true,
            ProductMethod::OrgAttestSession => true,
            ProductMethod::ShareOffer => true,
            ProductMethod::ShareOfferRevoke => true,
            ProductMethod::ShareOffers => false,
            ProductMethod::OrgLink => true,
            ProductMethod::OrgGatewayProof => false,
            ProductMethod::OrgUnlink => true,
            ProductMethod::EnterpriseStatus => false,
            ProductMethod::EnterpriseLeave => true,
            ProductMethod::EnterpriseInspectInvite => false,
            ProductMethod::EnterpriseJoin => true,
            ProductMethod::EnterpriseRepin => true,
            ProductMethod::EnterpriseInvites => false,
            ProductMethod::EnterprisePrepareAdmin => false,
            ProductMethod::EnterpriseInvite => true,
            ProductMethod::EnterpriseWithdrawInvite => true,
            ProductMethod::EnterpriseRemoveOrg => true,
            ProductMethod::EnterpriseSetPolicy => true,
            ProductMethod::EnterpriseSetIdentity => true,
            ProductMethod::EnterpriseAdminsSet => true,
            ProductMethod::EnterprisePersonRename => true,
            ProductMethod::EnterprisePersonSuspend => true,
            ProductMethod::EnterprisePersonRemove => true,
            ProductMethod::EnterprisePersonRestore => true,
            ProductMethod::EnterprisePeople => false,
            ProductMethod::OrgPolicyGet => false,
            ProductMethod::OrgPolicySet => true,
            ProductMethod::DirectorySearch => false,
            ProductMethod::DirectoryTeams => false,
            ProductMethod::OrgLinkStatus => false,
            ProductMethod::GuestRefresh => true,
            ProductMethod::GuestKey => false,
            ProductMethod::GuestDial => true,
            ProductMethod::GuestHangUp => true,
            ProductMethod::VisitorStatement => true,
            ProductMethod::BudgetList => false,
            ProductMethod::BudgetSet => true,
            ProductMethod::BudgetRemove => true,
            ProductMethod::ModelUsageList => false,
            ProductMethod::UsageSummary => false,
            ProductMethod::ModelAccountGet => false,
            ProductMethod::ModelAccountSetKey => true,
            ProductMethod::ModelAccountClearKey => true,
            ProductMethod::ProfileList => false,
            ProductMethod::ProfileSave => true,
            ProductMethod::ProfileRemove => true,
            ProductMethod::ProfileAttachConnector => true,
            ProductMethod::ProfileDetachConnector => true,
            ProductMethod::ConnectorList => false,
            ProductMethod::ConnectorCreate => true,
            ProductMethod::ConnectorRemove => true,
            ProductMethod::ConversationSetProfile => true,
            ProductMethod::ConnectorAuthorize => true,
            ProductMethod::ConnectorRevoke => true,
            ProductMethod::GithubAppRead => false,
            ProductMethod::GithubAppRegister => true,
            ProductMethod::NessaCloudStatus => false,
            ProductMethod::NessaCloudSignIn => true,
            ProductMethod::NessaCloudCancelSignIn => true,
            ProductMethod::NessaCloudDisconnect => true,
            ProductMethod::NessaCloudHooksList => false,
            ProductMethod::NessaCloudHooksCreate => true,
            ProductMethod::NessaCloudHooksSetSigningSecret => true,
            ProductMethod::NessaCloudHooksRevoke => true,
            ProductMethod::NessaCloudHooksDeadLetters => false,
            ProductMethod::NessaCloudHooksDismissDeadLetter => true,
            ProductMethod::ArtifactCreate => true,
            ProductMethod::ArtifactRename => true,
            ProductMethod::ArtifactMove => true,
            ProductMethod::ArtifactDelete => true,
            ProductMethod::ArtifactChats => false,
            ProductMethod::ArtifactLink => true,
            ProductMethod::ArtifactUnlink => true,
            ProductMethod::ArtifactFollow => false,
            ProductMethod::FolderList => false,
            ProductMethod::FolderCreate => true,
            ProductMethod::FolderRename => true,
            ProductMethod::FolderMove => true,
            ProductMethod::FolderDelete => true,
            ProductMethod::DocJoin => true,
            ProductMethod::DocKeep => true,
            ProductMethod::DocPersonKey => true,
            ProductMethod::DocPart => false,
            ProductMethod::DocChange => true,
            ProductMethod::DocPresence => true,
            ProductMethod::DocDone => true,
            ProductMethod::DocLeave => true,
            ProductMethod::PageList => false,
            ProductMethod::PageFind => false,
            ProductMethod::PageRead => false,
            ProductMethod::PageReleases => false,
            ProductMethod::PageSaves => false,
            ProductMethod::PageVisits => false,
            ProductMethod::PagePublish => true,
            ProductMethod::PageRestore => true,
            ProductMethod::PageRestoreSave => true,
            ProductMethod::PageSetAccess => true,
            ProductMethod::PageReplaceLink => true,
            ProductMethod::PageSetOptions => true,
            ProductMethod::PageSetLive => true,
            ProductMethod::PageSetServerUnlock => true,
            ProductMethod::PageTakeDown => true,
            ProductMethod::PageDelete => true,
            ProductMethod::PageInvite => true,
            ProductMethod::PageSetRole => true,
            ProductMethod::PageRemovePerson => true,
            ProductMethod::PagePublishDraft => true,
            ProductMethod::PageCloseDraft => true,
            ProductMethod::PagePeople => false,
            ProductMethod::PageCopy => true,
            ProductMethod::PageCheckOut => true,
            ProductMethod::PageStanding => false,
            ProductMethod::CopiesStatus => false,
            ProductMethod::CopiesSet => true,
            ProductMethod::CopiesSetArtifact => true,
            ProductMethod::CopiesComputers => false,
            ProductMethod::CopiesList => false,
            ProductMethod::CopiesFind => false,
            ProductMethod::CopiesRead => false,
            ProductMethod::AccountKeyStatus => false,
            ProductMethod::AccountKeyCreate => true,
            ProductMethod::AccountKeyRequestApproval => true,
            ProductMethod::AccountKeyConfirmRequest => true,
            ProductMethod::AccountKeyCancelRequest => true,
            ProductMethod::AccountKeyApprovals => false,
            ProductMethod::AccountKeyApprove => true,
            ProductMethod::AccountKeyDeny => true,
            ProductMethod::AccountKeyRecover => true,
            ProductMethod::AccountKeyDevices => false,
            ProductMethod::AccountKeyRemoveDevice => true,
            ProductMethod::AccountKeySignOutDevice => true,
            ProductMethod::AccountKeyReplaceCode => true,
            ProductMethod::AccountKeyAcceptReplaced => true,
            ProductMethod::AccountKeySetServerAccess => true,
            ProductMethod::AccountKeyUnlocks => false,
            ProductMethod::NessaCloudUsage => false,
            ProductMethod::ComputeAccounts => false,
            ProductMethod::ComputeConnect => true,
            ProductMethod::ComputeDisconnect => true,
            ProductMethod::ComputePrices => false,
            ProductMethod::ComputeOffers => false,
            ProductMethod::ComputeGroups => false,
            ProductMethod::ComputeGroup => false,
            ProductMethod::ComputeStart => true,
            ProductMethod::ComputeStop => true,
            ProductMethod::ComputeAddresses => false,
            ProductMethod::ComputeRun => true,
            ProductMethod::ComputeStartJob => true,
            ProductMethod::ComputeReadJob => false,
            ProductMethod::ComputeStopJob => true,
        }
    }

    pub const fn lane(self) -> ProductLane {
        match self {
            ProductMethod::SessionAuthenticate => ProductLane::Requests,
            ProductMethod::AuthSession => ProductLane::Requests,
            ProductMethod::SessionRefresh => ProductLane::Requests,
            ProductMethod::ServerHealth => ProductLane::Requests,
            ProductMethod::ServerReach => ProductLane::Requests,
            ProductMethod::ProvidersCloseIssue => ProductLane::Requests,
            ProductMethod::ProvidersProbe => ProductLane::Requests,
            ProductMethod::ServerActivity => ProductLane::Requests,
            ProductMethod::ServerDrain => ProductLane::Requests,
            ProductMethod::ServerReopen => ProductLane::Requests,
            ProductMethod::CredentialIssue => ProductLane::Requests,
            ProductMethod::CredentialIssueWindow => ProductLane::Requests,
            ProductMethod::CredentialList => ProductLane::Requests,
            ProductMethod::CredentialRevoke => ProductLane::Requests,
            ProductMethod::GroupList => ProductLane::Requests,
            ProductMethod::GroupMembers => ProductLane::Requests,
            ProductMethod::GroupCreate => ProductLane::Requests,
            ProductMethod::PersonRename => ProductLane::Requests,
            ProductMethod::PersonMembership => ProductLane::Requests,
            ProductMethod::PersonInvite => ProductLane::Requests,
            ProductMethod::PersonInvites => ProductLane::Requests,
            ProductMethod::PersonWithdrawInvite => ProductLane::Requests,
            ProductMethod::PersonRemove => ProductLane::Requests,
            ProductMethod::PersonRestore => ProductLane::Requests,
            ProductMethod::PersonSetRole => ProductLane::Requests,
            ProductMethod::GroupRename => ProductLane::Requests,
            ProductMethod::GroupMove => ProductLane::Requests,
            ProductMethod::GroupDelete => ProductLane::Requests,
            ProductMethod::GroupAddMember => ProductLane::Requests,
            ProductMethod::GroupRemoveMember => ProductLane::Requests,
            ProductMethod::BrowserLoginCode => ProductLane::Requests,
            ProductMethod::ConversationCreate => ProductLane::Requests,
            ProductMethod::ConversationRead => ProductLane::Requests,
            ProductMethod::ConversationRecordsHead => ProductLane::RecordReads,
            ProductMethod::ConversationRecordsPage => ProductLane::RecordReads,
            ProductMethod::ConversationList => ProductLane::Requests,
            ProductMethod::ConversationObserve => ProductLane::Requests,
            ProductMethod::ConversationSend => ProductLane::Requests,
            ProductMethod::ConversationSteer => ProductLane::Requests,
            ProductMethod::ConversationRemove => ProductLane::Controls,
            ProductMethod::ConversationStop => ProductLane::Controls,
            ProductMethod::ConversationReceipt => ProductLane::Requests,
            ProductMethod::ConversationMessage => ProductLane::Requests,
            ProductMethod::ConversationMessageStatus => ProductLane::Requests,
            ProductMethod::ConversationAnswer => ProductLane::Controls,
            ProductMethod::ConversationPermissionReview => ProductLane::Controls,
            ProductMethod::ConversationQuestionReview => ProductLane::Controls,
            ProductMethod::ConversationAnswerQuestion => ProductLane::Controls,
            ProductMethod::ConversationCancel => ProductLane::Controls,
            ProductMethod::ConversationClose => ProductLane::Controls,
            ProductMethod::ConversationArchive => ProductLane::Controls,
            ProductMethod::ConversationUnarchive => ProductLane::Controls,
            ProductMethod::ConversationRename => ProductLane::Controls,
            ProductMethod::ConversationDecisions => ProductLane::Requests,
            ProductMethod::ConversationPauseAutoPick => ProductLane::Requests,
            ProductMethod::DecisionExplain => ProductLane::Requests,
            ProductMethod::DecisionLog => ProductLane::Requests,
            ProductMethod::DecisionOverview => ProductLane::Requests,
            ProductMethod::DecisionHelperSettings => ProductLane::Requests,
            ProductMethod::DecisionSetHelper => ProductLane::Requests,
            ProductMethod::DecisionHelperQueue => ProductLane::Requests,
            ProductMethod::DecisionShowAnyway => ProductLane::Requests,
            ProductMethod::DecisionForgetNote => ProductLane::Requests,
            ProductMethod::ProjectRules => ProductLane::Requests,
            ProductMethod::RuleChange => ProductLane::Requests,
            ProductMethod::ConversationDelete => ProductLane::Deletions,
            ProductMethod::ConversationReorder => ProductLane::Controls,
            ProductMethod::ArtifactRead => ProductLane::ArtifactReads,
            ProductMethod::ArtifactGet => ProductLane::Requests,
            ProductMethod::ArtifactVersions => ProductLane::Requests,
            ProductMethod::ArtifactLibrary => ProductLane::Requests,
            ProductMethod::ArtifactOpened => ProductLane::Controls,
            ProductMethod::ArtifactRevise => ProductLane::Controls,
            ProductMethod::ArtifactSave => ProductLane::Controls,
            ProductMethod::TabOpen => ProductLane::Controls,
            ProductMethod::RecordList => ProductLane::Controls,
            ProductMethod::RecordRead => ProductLane::Controls,
            ProductMethod::RecordWrite => ProductLane::Controls,
            ProductMethod::RecordDelete => ProductLane::Controls,
            ProductMethod::ReferenceOpen => ProductLane::Controls,
            ProductMethod::ArtifactComments => ProductLane::Requests,
            ProductMethod::ArtifactReplies => ProductLane::Requests,
            ProductMethod::ArtifactComment => ProductLane::Requests,
            ProductMethod::ArtifactReply => ProductLane::Requests,
            ProductMethod::ArtifactResolve => ProductLane::Requests,
            ProductMethod::AttachmentBegin => ProductLane::UploadBegins,
            ProductMethod::AttachmentWrite => ProductLane::Requests,
            ProductMethod::AgentAccountList => ProductLane::Requests,
            ProductMethod::AgentAccountAdd => ProductLane::Requests,
            ProductMethod::AgentAccountRename => ProductLane::Requests,
            ProductMethod::AgentAccountSetDefault => ProductLane::Requests,
            ProductMethod::AgentAccountSetKey => ProductLane::Requests,
            ProductMethod::AgentAccountRemove => ProductLane::Requests,
            ProductMethod::AgentAccountSignInCommand => ProductLane::Requests,
            ProductMethod::AwayKeyList => ProductLane::Requests,
            ProductMethod::AwayKeySave => ProductLane::Requests,
            ProductMethod::AwayKeyForget => ProductLane::Requests,
            ProductMethod::AwayKeyLend => ProductLane::Requests,
            ProductMethod::AgentsList => ProductLane::Requests,
            ProductMethod::AgentsDescribe => ProductLane::Requests,
            ProductMethod::AgentsApplyLaunchSources => ProductLane::Requests,
            ProductMethod::AgentsSetLaunchSource => ProductLane::Requests,
            ProductMethod::AgentsSetNativeHooks => ProductLane::Requests,
            ProductMethod::AgentsFollow => ProductLane::Requests,
            ProductMethod::FollowsStop => ProductLane::Requests,
            ProductMethod::AgentsRuntimeStatus => ProductLane::Requests,
            ProductMethod::AgentsRecheckRuntimes => ProductLane::Requests,
            ProductMethod::AgentsSetExecutablePath => ProductLane::Requests,
            ProductMethod::AgentsSetEnabled => ProductLane::Requests,
            ProductMethod::ConversationSetApprovalMode => ProductLane::Requests,
            ProductMethod::ConversationSetUsageLimitAutoContinue => ProductLane::Requests,
            ProductMethod::ConversationCatalogueHead => ProductLane::RecordReads,
            ProductMethod::ConversationCatalogueManifest => ProductLane::RecordReads,
            ProductMethod::ConversationCatalogueResolve => ProductLane::RecordReads,
            ProductMethod::McpCallTool => ProductLane::AppCalls,
            ProductMethod::McpReadResource => ProductLane::AppCalls,
            ProductMethod::McpReleaseApp => ProductLane::Controls,
            ProductMethod::McpSendMessage => ProductLane::AppCalls,
            ProductMethod::McpUpdateModelContext => ProductLane::AppCalls,
            ProductMethod::McpServersList => ProductLane::Requests,
            ProductMethod::McpServersSave => ProductLane::Requests,
            ProductMethod::McpServersRemove => ProductLane::Requests,
            ProductMethod::McpServersInspect => ProductLane::Requests,
            ProductMethod::McpServersAuthorize => ProductLane::Requests,
            ProductMethod::McpServersRevoke => ProductLane::Requests,
            ProductMethod::AppsTrusted => ProductLane::Requests,
            ProductMethod::AppsUntrust => ProductLane::Requests,
            ProductMethod::AppsStarter => ProductLane::Requests,
            ProductMethod::AppsReview => ProductLane::Requests,
            ProductMethod::AppsInstall => ProductLane::Requests,
            ProductMethod::AppsUpdate => ProductLane::Requests,
            ProductMethod::AppsInstalled => ProductLane::Requests,
            ProductMethod::AppsRead => ProductLane::Requests,
            ProductMethod::AppsCatalogue => ProductLane::Requests,
            ProductMethod::AppsCatalogueRead => ProductLane::Requests,
            ProductMethod::AppsUninstall => ProductLane::Requests,
            ProductMethod::AppsApproveVersion => ProductLane::Requests,
            ProductMethod::AppsBlockSource => ProductLane::Requests,
            ProductMethod::AppsSetMounted => ProductLane::Requests,
            ProductMethod::AppsPermissions => ProductLane::Requests,
            ProductMethod::AppsSetPermission => ProductLane::Requests,
            ProductMethod::AppsIssueCredential => ProductLane::Requests,
            ProductMethod::AppsRevokeCredentials => ProductLane::Requests,
            ProductMethod::AppsStop => ProductLane::Requests,
            ProductMethod::AppsTransferBegin => ProductLane::Requests,
            ProductMethod::AppsTransferWrite => ProductLane::Requests,
            ProductMethod::AppsTransferRead => ProductLane::Requests,
            ProductMethod::PhoneEndpoint => ProductLane::Requests,
            ProductMethod::PhoneAuthorize => ProductLane::Requests,
            ProductMethod::PhoneStatus => ProductLane::Requests,
            ProductMethod::PairingCreate => ProductLane::Requests,
            ProductMethod::PairingPending => ProductLane::Requests,
            ProductMethod::PairingStatus => ProductLane::Requests,
            ProductMethod::PairingApprove => ProductLane::Requests,
            ProductMethod::PairingDeny => ProductLane::Controls,
            ProductMethod::PairingCancel => ProductLane::Controls,
            ProductMethod::PairingSetLinking => ProductLane::Requests,
            ProductMethod::PairingSetTunnel => ProductLane::Requests,
            ProductMethod::PairingTunnel => ProductLane::Requests,
            ProductMethod::GithubLiveEvents => ProductLane::Requests,
            ProductMethod::GithubStatus => ProductLane::Requests,
            ProductMethod::GithubConnect => ProductLane::Requests,
            ProductMethod::DevicesList => ProductLane::Requests,
            ProductMethod::GithubCancel => ProductLane::Requests,
            ProductMethod::GithubDisconnect => ProductLane::Requests,
            ProductMethod::GithubRepositories => ProductLane::Requests,
            ProductMethod::GithubFeed => ProductLane::Requests,
            ProductMethod::GithubComments => ProductLane::Requests,
            ProductMethod::GithubAddComment => ProductLane::Requests,
            ProductMethod::GithubReactComment => ProductLane::Requests,
            ProductMethod::GithubUnreactComment => ProductLane::Requests,
            ProductMethod::PeerEnroll => ProductLane::Requests,
            ProductMethod::PeerList => ProductLane::Requests,
            ProductMethod::PeerForget => ProductLane::Requests,
            ProductMethod::PeerRelay => ProductLane::Requests,
            ProductMethod::PeerFollow => ProductLane::Requests,
            ProductMethod::RemoteList => ProductLane::Requests,
            ProductMethod::RemoteAdd => ProductLane::Requests,
            ProductMethod::RemoteRemove => ProductLane::Requests,
            ProductMethod::RemoteCredential => ProductLane::Requests,
            ProductMethod::GrantsFollow => ProductLane::Requests,
            ProductMethod::ConversationSubscribe => ProductLane::Requests,
            ProductMethod::ConversationFollowList => ProductLane::Requests,
            ProductMethod::ConversationUnsubscribe => ProductLane::Requests,
            ProductMethod::ConversationShare => ProductLane::Requests,
            ProductMethod::ConversationUnshare => ProductLane::Requests,
            ProductMethod::ConversationShares => ProductLane::Requests,
            ProductMethod::DirectoryShare => ProductLane::Requests,
            ProductMethod::DirectoryRevoke => ProductLane::Requests,
            ProductMethod::DirectoryGrants => ProductLane::Requests,
            ProductMethod::ConversationPermissionRules => ProductLane::Requests,
            ProductMethod::ConversationRevokePermissionRule => ProductLane::Requests,
            ProductMethod::WorkspacePublish => ProductLane::Requests,
            ProductMethod::WorkspaceAnswer => ProductLane::Requests,
            ProductMethod::WorkspaceRead => ProductLane::Requests,
            ProductMethod::WorkspaceArrange => ProductLane::Requests,
            ProductMethod::WorkspaceClosePane => ProductLane::Requests,
            ProductMethod::ChannelCreate => ProductLane::Requests,
            ProductMethod::OwnerTransfer => ProductLane::Requests,
            ProductMethod::OwnerChoices => ProductLane::Requests,
            ProductMethod::OwnerPeople => ProductLane::Requests,
            ProductMethod::ChannelList => ProductLane::Requests,
            ProductMethod::ChannelSetCoordinator => ProductLane::Requests,
            ProductMethod::ChannelSetDefaults => ProductLane::Requests,
            ProductMethod::ChannelSetHome => ProductLane::Requests,
            ProductMethod::ChannelFolderPack => ProductLane::Requests,
            ProductMethod::ChannelFolderRead => ProductLane::Requests,
            ProductMethod::ChannelIcon => ProductLane::Requests,
            ProductMethod::ChannelFolderSeed => ProductLane::Requests,
            ProductMethod::ReplyStyleRead => ProductLane::Requests,
            ProductMethod::ReplyStyleSet => ProductLane::Requests,
            ProductMethod::ConversationSubscribeEvents => ProductLane::Requests,
            ProductMethod::ConversationReadEarlier => ProductLane::Requests,
            ProductMethod::ConversationWhoami => ProductLane::Requests,
            ProductMethod::ConversationReadTranscript => ProductLane::Requests,
            ProductMethod::ConversationSearchTranscript => ProductLane::Requests,
            ProductMethod::ConversationReadAttachment => ProductLane::ArtifactReads,
            ProductMethod::ConversationPeek => ProductLane::Requests,
            ProductMethod::ConversationSetModel => ProductLane::Requests,
            ProductMethod::ConversationSwitchAgent => ProductLane::Requests,
            ProductMethod::ConversationStartFresh => ProductLane::Requests,
            ProductMethod::ConversationFork => ProductLane::Requests,
            ProductMethod::VaultStatus => ProductLane::Requests,
            ProductMethod::VaultSetup => ProductLane::Requests,
            ProductMethod::VaultUnlock => ProductLane::Requests,
            ProductMethod::VaultChangePassphrase => ProductLane::Requests,
            ProductMethod::VaultMakeRecoveryCode => ProductLane::Requests,
            ProductMethod::VaultConfirmRecoveryCode => ProductLane::Requests,
            ProductMethod::VaultUnlockWithRecoveryCode => ProductLane::Requests,
            ProductMethod::VaultLock => ProductLane::Requests,
            ProductMethod::BoatStatus => ProductLane::Requests,
            ProductMethod::BoatSave => ProductLane::Requests,
            ProductMethod::BoatSignIn => ProductLane::Requests,
            ProductMethod::BoatCancelSignIn => ProductLane::Requests,
            ProductMethod::BoatDisconnect => ProductLane::Requests,
            ProductMethod::Agent37Status => ProductLane::Requests,
            ProductMethod::Agent37Save => ProductLane::Requests,
            ProductMethod::Agent37Disconnect => ProductLane::Requests,
            ProductMethod::CloudRead => ProductLane::Requests,
            ProductMethod::CloudChoose => ProductLane::Requests,
            ProductMethod::PreviewOpen => ProductLane::Requests,
            ProductMethod::CloudAwsProfiles => ProductLane::Requests,
            ProductMethod::CloudAwsBegin => ProductLane::Requests,
            ProductMethod::CloudAwsRead => ProductLane::Requests,
            ProductMethod::CloudAwsPlan => ProductLane::Requests,
            ProductMethod::CloudAwsBack => ProductLane::Requests,
            ProductMethod::CloudAwsApprove => ProductLane::Requests,
            ProductMethod::CloudAwsRemove => ProductLane::Requests,
            ProductMethod::CloudAwsAgain => ProductLane::Requests,
            ProductMethod::CloudAwsClose => ProductLane::Requests,
            ProductMethod::CloudAwsGateway => ProductLane::Requests,
            ProductMethod::CloudBoxesList => ProductLane::Requests,
            ProductMethod::CloudBoxesCreate => ProductLane::Requests,
            ProductMethod::CloudBoxesEnsure => ProductLane::Requests,
            ProductMethod::CloudBoxesWake => ProductLane::Requests,
            ProductMethod::CloudBoxesSleep => ProductLane::Requests,
            ProductMethod::CloudBoxesRename => ProductLane::Requests,
            ProductMethod::CloudBoxesDelete => ProductLane::Requests,
            ProductMethod::CloudBoxesRemove => ProductLane::Requests,
            ProductMethod::ConversationWebhookCursor => ProductLane::Requests,
            ProductMethod::ConversationWebhookReset => ProductLane::Requests,
            ProductMethod::ConversationResetSandbox => ProductLane::Requests,
            ProductMethod::VoiceStatus => ProductLane::Requests,
            ProductMethod::VoiceSaveKey => ProductLane::Requests,
            ProductMethod::VoiceForgetKey => ProductLane::Requests,
            ProductMethod::VoiceStartCall => ProductLane::Requests,
            ProductMethod::VoiceRead => ProductLane::Requests,
            ProductMethod::VoiceRenewCall => ProductLane::Requests,
            ProductMethod::VoiceEndCall => ProductLane::Requests,
            ProductMethod::TerminalOpen => ProductLane::Requests,
            ProductMethod::TerminalList => ProductLane::Requests,
            ProductMethod::TerminalAttach => ProductLane::Requests,
            ProductMethod::TerminalFocus => ProductLane::Requests,
            ProductMethod::TerminalFit => ProductLane::Requests,
            ProductMethod::TerminalDetach => ProductLane::Requests,
            ProductMethod::TerminalInput => ProductLane::Requests,
            ProductMethod::TerminalHistory => ProductLane::Requests,
            ProductMethod::TerminalRead => ProductLane::Requests,
            ProductMethod::TerminalClose => ProductLane::Requests,
            ProductMethod::TerminalRename => ProductLane::Requests,
            ProductMethod::TerminalResumeSettings => ProductLane::Requests,
            ProductMethod::TerminalSetResumeSettings => ProductLane::Requests,
            ProductMethod::TerminalForgetSaved => ProductLane::Requests,
            ProductMethod::IssueCreate => ProductLane::Requests,
            ProductMethod::IssueList => ProductLane::Requests,
            ProductMethod::IssueRead => ProductLane::Requests,
            ProductMethod::IssueSlot => ProductLane::Requests,
            ProductMethod::IssueSlotCall => ProductLane::Requests,
            ProductMethod::IssueSlotClose => ProductLane::Requests,
            ProductMethod::IssueReadText => ProductLane::Requests,
            ProductMethod::IssueUpdate => ProductLane::Requests,
            ProductMethod::IssueSetStatus => ProductLane::Requests,
            ProductMethod::IssueHandOff => ProductLane::Requests,
            ProductMethod::IssueSetHelper => ProductLane::Requests,
            ProductMethod::IssueComment => ProductLane::Requests,
            ProductMethod::IssueLinkExternal => ProductLane::Requests,
            ProductMethod::ChangesRead => ProductLane::ChangeReads,
            ProductMethod::ChangesFile => ProductLane::ChangeReads,
            ProductMethod::ChangesGuideRead => ProductLane::ChangeReads,
            ProductMethod::ChangesGuideSet => ProductLane::ChangeReads,
            ProductMethod::IssueReadSource => ProductLane::Requests,
            ProductMethod::IssueSetSource => ProductLane::Requests,
            ProductMethod::IssueSync => ProductLane::Requests,
            ProductMethod::IssueReadGithub => ProductLane::Requests,
            ProductMethod::IssueFollow => ProductLane::Requests,
            ProductMethod::IssueChildren => ProductLane::Requests,
            ProductMethod::ShareGrant => ProductLane::Requests,
            ProductMethod::ShareRevoke => ProductLane::Requests,
            ProductMethod::ShareList => ProductLane::Requests,
            ProductMethod::ShareReceived => ProductLane::Requests,
            ProductMethod::ShareChats => ProductLane::Requests,
            ProductMethod::ShareCandidates => ProductLane::Requests,
            ProductMethod::OrgKeys => ProductLane::Requests,
            ProductMethod::OrgAttestGateway => ProductLane::Requests,
            ProductMethod::OrgAttestSession => ProductLane::Requests,
            ProductMethod::ShareOffer => ProductLane::Requests,
            ProductMethod::ShareOfferRevoke => ProductLane::Requests,
            ProductMethod::ShareOffers => ProductLane::Requests,
            ProductMethod::OrgLink => ProductLane::Requests,
            ProductMethod::OrgGatewayProof => ProductLane::Requests,
            ProductMethod::OrgUnlink => ProductLane::Requests,
            ProductMethod::EnterpriseStatus => ProductLane::Requests,
            ProductMethod::EnterpriseLeave => ProductLane::Requests,
            ProductMethod::EnterpriseInspectInvite => ProductLane::Requests,
            ProductMethod::EnterpriseJoin => ProductLane::Requests,
            ProductMethod::EnterpriseRepin => ProductLane::Requests,
            ProductMethod::EnterpriseInvites => ProductLane::Requests,
            ProductMethod::EnterprisePrepareAdmin => ProductLane::Requests,
            ProductMethod::EnterpriseInvite => ProductLane::Requests,
            ProductMethod::EnterpriseWithdrawInvite => ProductLane::Requests,
            ProductMethod::EnterpriseRemoveOrg => ProductLane::Requests,
            ProductMethod::EnterpriseSetPolicy => ProductLane::Requests,
            ProductMethod::EnterpriseSetIdentity => ProductLane::Requests,
            ProductMethod::EnterpriseAdminsSet => ProductLane::Requests,
            ProductMethod::EnterprisePersonRename => ProductLane::Requests,
            ProductMethod::EnterprisePersonSuspend => ProductLane::Requests,
            ProductMethod::EnterprisePersonRemove => ProductLane::Requests,
            ProductMethod::EnterprisePersonRestore => ProductLane::Requests,
            ProductMethod::EnterprisePeople => ProductLane::Requests,
            ProductMethod::OrgPolicyGet => ProductLane::Requests,
            ProductMethod::OrgPolicySet => ProductLane::Requests,
            ProductMethod::DirectorySearch => ProductLane::Requests,
            ProductMethod::DirectoryTeams => ProductLane::Requests,
            ProductMethod::OrgLinkStatus => ProductLane::Requests,
            ProductMethod::GuestRefresh => ProductLane::Requests,
            ProductMethod::GuestKey => ProductLane::Requests,
            ProductMethod::GuestDial => ProductLane::Requests,
            ProductMethod::GuestHangUp => ProductLane::Requests,
            ProductMethod::VisitorStatement => ProductLane::Requests,
            ProductMethod::BudgetList => ProductLane::Requests,
            ProductMethod::BudgetSet => ProductLane::Requests,
            ProductMethod::BudgetRemove => ProductLane::Requests,
            ProductMethod::ModelUsageList => ProductLane::Requests,
            ProductMethod::UsageSummary => ProductLane::Requests,
            ProductMethod::ModelAccountGet => ProductLane::Requests,
            ProductMethod::ModelAccountSetKey => ProductLane::Requests,
            ProductMethod::ModelAccountClearKey => ProductLane::Requests,
            ProductMethod::ProfileList => ProductLane::Requests,
            ProductMethod::ProfileSave => ProductLane::Requests,
            ProductMethod::ProfileRemove => ProductLane::Requests,
            ProductMethod::ProfileAttachConnector => ProductLane::Requests,
            ProductMethod::ProfileDetachConnector => ProductLane::Requests,
            ProductMethod::ConnectorList => ProductLane::Requests,
            ProductMethod::ConnectorCreate => ProductLane::Requests,
            ProductMethod::ConnectorRemove => ProductLane::Requests,
            ProductMethod::ConversationSetProfile => ProductLane::Requests,
            ProductMethod::ConnectorAuthorize => ProductLane::Requests,
            ProductMethod::ConnectorRevoke => ProductLane::Requests,
            ProductMethod::GithubAppRead => ProductLane::Requests,
            ProductMethod::GithubAppRegister => ProductLane::Requests,
            ProductMethod::NessaCloudStatus => ProductLane::Requests,
            ProductMethod::NessaCloudSignIn => ProductLane::Requests,
            ProductMethod::NessaCloudCancelSignIn => ProductLane::Requests,
            ProductMethod::NessaCloudDisconnect => ProductLane::Requests,
            ProductMethod::NessaCloudHooksList => ProductLane::Requests,
            ProductMethod::NessaCloudHooksCreate => ProductLane::Requests,
            ProductMethod::NessaCloudHooksSetSigningSecret => ProductLane::Requests,
            ProductMethod::NessaCloudHooksRevoke => ProductLane::Requests,
            ProductMethod::NessaCloudHooksDeadLetters => ProductLane::Requests,
            ProductMethod::NessaCloudHooksDismissDeadLetter => ProductLane::Requests,
            ProductMethod::ArtifactCreate => ProductLane::Controls,
            ProductMethod::ArtifactRename => ProductLane::Controls,
            ProductMethod::ArtifactMove => ProductLane::Controls,
            ProductMethod::ArtifactDelete => ProductLane::Controls,
            ProductMethod::ArtifactChats => ProductLane::Requests,
            ProductMethod::ArtifactLink => ProductLane::Controls,
            ProductMethod::ArtifactUnlink => ProductLane::Controls,
            ProductMethod::ArtifactFollow => ProductLane::Requests,
            ProductMethod::FolderList => ProductLane::Requests,
            ProductMethod::FolderCreate => ProductLane::Controls,
            ProductMethod::FolderRename => ProductLane::Controls,
            ProductMethod::FolderMove => ProductLane::Controls,
            ProductMethod::FolderDelete => ProductLane::Controls,
            ProductMethod::DocJoin => ProductLane::ArtifactReads,
            ProductMethod::DocKeep => ProductLane::ArtifactReads,
            ProductMethod::DocPersonKey => ProductLane::Requests,
            ProductMethod::DocPart => ProductLane::ArtifactReads,
            ProductMethod::DocChange => ProductLane::Requests,
            ProductMethod::DocPresence => ProductLane::Requests,
            ProductMethod::DocDone => ProductLane::Requests,
            ProductMethod::DocLeave => ProductLane::Requests,
            ProductMethod::PageList => ProductLane::Requests,
            ProductMethod::PageFind => ProductLane::Requests,
            ProductMethod::PageRead => ProductLane::Requests,
            ProductMethod::PageReleases => ProductLane::Requests,
            ProductMethod::PageSaves => ProductLane::Requests,
            ProductMethod::PageVisits => ProductLane::Requests,
            ProductMethod::PagePublish => ProductLane::Requests,
            ProductMethod::PageRestore => ProductLane::Requests,
            ProductMethod::PageRestoreSave => ProductLane::Requests,
            ProductMethod::PageSetAccess => ProductLane::Requests,
            ProductMethod::PageReplaceLink => ProductLane::Requests,
            ProductMethod::PageSetOptions => ProductLane::Requests,
            ProductMethod::PageSetLive => ProductLane::Requests,
            ProductMethod::PageSetServerUnlock => ProductLane::Requests,
            ProductMethod::PageTakeDown => ProductLane::Requests,
            ProductMethod::PageDelete => ProductLane::Requests,
            ProductMethod::PageInvite => ProductLane::Requests,
            ProductMethod::PageSetRole => ProductLane::Requests,
            ProductMethod::PageRemovePerson => ProductLane::Requests,
            ProductMethod::PagePublishDraft => ProductLane::Requests,
            ProductMethod::PageCloseDraft => ProductLane::Requests,
            ProductMethod::PagePeople => ProductLane::Requests,
            ProductMethod::PageCopy => ProductLane::Requests,
            ProductMethod::PageCheckOut => ProductLane::Requests,
            ProductMethod::PageStanding => ProductLane::Requests,
            ProductMethod::CopiesStatus => ProductLane::Requests,
            ProductMethod::CopiesSet => ProductLane::Requests,
            ProductMethod::CopiesSetArtifact => ProductLane::Requests,
            ProductMethod::CopiesComputers => ProductLane::Requests,
            ProductMethod::CopiesList => ProductLane::Requests,
            ProductMethod::CopiesFind => ProductLane::Requests,
            ProductMethod::CopiesRead => ProductLane::ArtifactReads,
            ProductMethod::AccountKeyStatus => ProductLane::Requests,
            ProductMethod::AccountKeyCreate => ProductLane::Requests,
            ProductMethod::AccountKeyRequestApproval => ProductLane::Requests,
            ProductMethod::AccountKeyConfirmRequest => ProductLane::Requests,
            ProductMethod::AccountKeyCancelRequest => ProductLane::Requests,
            ProductMethod::AccountKeyApprovals => ProductLane::Requests,
            ProductMethod::AccountKeyApprove => ProductLane::Requests,
            ProductMethod::AccountKeyDeny => ProductLane::Requests,
            ProductMethod::AccountKeyRecover => ProductLane::Requests,
            ProductMethod::AccountKeyDevices => ProductLane::Requests,
            ProductMethod::AccountKeyRemoveDevice => ProductLane::Requests,
            ProductMethod::AccountKeySignOutDevice => ProductLane::Requests,
            ProductMethod::AccountKeyReplaceCode => ProductLane::Requests,
            ProductMethod::AccountKeyAcceptReplaced => ProductLane::Requests,
            ProductMethod::AccountKeySetServerAccess => ProductLane::Requests,
            ProductMethod::AccountKeyUnlocks => ProductLane::Requests,
            ProductMethod::NessaCloudUsage => ProductLane::Requests,
            ProductMethod::ComputeAccounts => ProductLane::Requests,
            ProductMethod::ComputeConnect => ProductLane::Requests,
            ProductMethod::ComputeDisconnect => ProductLane::Requests,
            ProductMethod::ComputePrices => ProductLane::Requests,
            ProductMethod::ComputeOffers => ProductLane::Requests,
            ProductMethod::ComputeGroups => ProductLane::Requests,
            ProductMethod::ComputeGroup => ProductLane::Requests,
            ProductMethod::ComputeStart => ProductLane::Requests,
            ProductMethod::ComputeStop => ProductLane::Controls,
            ProductMethod::ComputeAddresses => ProductLane::Requests,
            ProductMethod::ComputeRun => ProductLane::Requests,
            ProductMethod::ComputeStartJob => ProductLane::Requests,
            ProductMethod::ComputeReadJob => ProductLane::Requests,
            ProductMethod::ComputeStopJob => ProductLane::Controls,
        }
    }

    pub const fn answered_within(self) -> TimeLimit {
        match self {
            ProductMethod::ProvidersCloseIssue => {
                within::<nessa_contract_work::methods::ProvidersCloseIssue>()
            }
            ProductMethod::ProvidersProbe => {
                within::<nessa_contract_work::methods::ProvidersProbe>()
            }
            ProductMethod::CredentialIssue => {
                within::<nessa_contract_people::methods::CredentialIssue>()
            }
            ProductMethod::ConversationCreate => {
                within::<nessa_contract_sessions::methods::ConversationCreate>()
            }
            ProductMethod::ConversationRecordsHead => {
                within::<nessa_contract_sessions::methods::ConversationRecordsHead>()
            }
            ProductMethod::ConversationRecordsPage => {
                within::<nessa_contract_sessions::methods::ConversationRecordsPage>()
            }
            ProductMethod::ConversationSend => {
                within::<nessa_contract_sessions::methods::ConversationSend>()
            }
            ProductMethod::ConversationSteer => {
                within::<nessa_contract_sessions::methods::ConversationSteer>()
            }
            ProductMethod::ConversationRemove => {
                within::<nessa_contract_sessions::methods::ConversationRemove>()
            }
            ProductMethod::ConversationStop => {
                within::<nessa_contract_sessions::methods::ConversationStop>()
            }
            ProductMethod::ConversationMessage => {
                within::<nessa_contract_sessions::methods::ConversationMessage>()
            }
            ProductMethod::ConversationClose => {
                within::<nessa_contract_sessions::methods::ConversationClose>()
            }
            ProductMethod::ConversationDelete => {
                within::<nessa_contract_sessions::methods::ConversationDelete>()
            }
            ProductMethod::ConversationReorder => {
                within::<nessa_contract_sessions::methods::ConversationReorder>()
            }
            ProductMethod::ArtifactSave => within::<nessa_contract_work::methods::ArtifactSave>(),
            ProductMethod::AttachmentBegin => {
                within::<nessa_contract_sessions::methods::AttachmentBegin>()
            }
            ProductMethod::AttachmentWrite => {
                within::<nessa_contract_sessions::methods::AttachmentWrite>()
            }
            ProductMethod::ConversationSetApprovalMode => {
                within::<nessa_contract_sessions::methods::ConversationSetApprovalMode>()
            }
            ProductMethod::ConversationCatalogueHead => {
                within::<nessa_contract_sessions::methods::ConversationCatalogueHead>()
            }
            ProductMethod::ConversationCatalogueManifest => {
                within::<nessa_contract_sessions::methods::ConversationCatalogueManifest>()
            }
            ProductMethod::ConversationCatalogueResolve => {
                within::<nessa_contract_sessions::methods::ConversationCatalogueResolve>()
            }
            ProductMethod::McpCallTool => within::<nessa_contract_work::methods::McpCallTool>(),
            ProductMethod::McpReadResource => {
                within::<nessa_contract_work::methods::McpReadResource>()
            }
            ProductMethod::McpSendMessage => {
                within::<nessa_contract_work::methods::McpSendMessage>()
            }
            ProductMethod::McpUpdateModelContext => {
                within::<nessa_contract_work::methods::McpUpdateModelContext>()
            }
            ProductMethod::McpServersSave => {
                within::<nessa_contract_work::methods::McpServersSave>()
            }
            ProductMethod::McpServersRemove => {
                within::<nessa_contract_work::methods::McpServersRemove>()
            }
            ProductMethod::McpServersInspect => {
                within::<nessa_contract_work::methods::McpServersInspect>()
            }
            ProductMethod::McpServersAuthorize => {
                within::<nessa_contract_work::methods::McpServersAuthorize>()
            }
            ProductMethod::McpServersRevoke => {
                within::<nessa_contract_work::methods::McpServersRevoke>()
            }
            ProductMethod::AppsUpdate => within::<nessa_contract_work::methods::AppsUpdate>(),
            ProductMethod::AppsUninstall => within::<nessa_contract_work::methods::AppsUninstall>(),
            ProductMethod::AppsBlockSource => {
                within::<nessa_contract_work::methods::AppsBlockSource>()
            }
            ProductMethod::AppsSetPermission => {
                within::<nessa_contract_work::methods::AppsSetPermission>()
            }
            ProductMethod::AppsRevokeCredentials => {
                within::<nessa_contract_work::methods::AppsRevokeCredentials>()
            }
            ProductMethod::AppsStop => within::<nessa_contract_work::methods::AppsStop>(),
            ProductMethod::GithubLiveEvents => {
                within::<nessa_contract_work::methods::GithubLiveEvents>()
            }
            ProductMethod::GithubStatus => within::<nessa_contract_work::methods::GithubStatus>(),
            ProductMethod::GithubConnect => within::<nessa_contract_work::methods::GithubConnect>(),
            ProductMethod::GithubCancel => within::<nessa_contract_work::methods::GithubCancel>(),
            ProductMethod::GithubDisconnect => {
                within::<nessa_contract_work::methods::GithubDisconnect>()
            }
            ProductMethod::GithubRepositories => {
                within::<nessa_contract_work::methods::GithubRepositories>()
            }
            ProductMethod::GithubFeed => within::<nessa_contract_work::methods::GithubFeed>(),
            ProductMethod::GithubComments => {
                within::<nessa_contract_work::methods::GithubComments>()
            }
            ProductMethod::GithubAddComment => {
                within::<nessa_contract_work::methods::GithubAddComment>()
            }
            ProductMethod::GithubReactComment => {
                within::<nessa_contract_work::methods::GithubReactComment>()
            }
            ProductMethod::GithubUnreactComment => {
                within::<nessa_contract_work::methods::GithubUnreactComment>()
            }
            ProductMethod::PeerEnroll => within::<nessa_contract_machines::methods::PeerEnroll>(),
            ProductMethod::PeerForget => within::<nessa_contract_machines::methods::PeerForget>(),
            ProductMethod::PeerRelay => within::<nessa_contract_machines::methods::PeerRelay>(),
            ProductMethod::PeerFollow => within::<nessa_contract_machines::methods::PeerFollow>(),
            ProductMethod::ConversationSubscribe => {
                within::<nessa_contract_sessions::methods::ConversationSubscribe>()
            }
            ProductMethod::ChannelCreate => {
                within::<nessa_contract_sessions::methods::ChannelCreate>()
            }
            ProductMethod::ChannelFolderPack => {
                within::<nessa_contract_sessions::methods::ChannelFolderPack>()
            }
            ProductMethod::ChannelFolderSeed => {
                within::<nessa_contract_sessions::methods::ChannelFolderSeed>()
            }
            ProductMethod::ConversationSubscribeEvents => {
                within::<nessa_contract_sessions::methods::ConversationSubscribeEvents>()
            }
            ProductMethod::ConversationPeek => {
                within::<nessa_contract_sessions::methods::ConversationPeek>()
            }
            ProductMethod::ConversationSetModel => {
                within::<nessa_contract_sessions::methods::ConversationSetModel>()
            }
            ProductMethod::ConversationSwitchAgent => {
                within::<nessa_contract_sessions::methods::ConversationSwitchAgent>()
            }
            ProductMethod::ConversationStartFresh => {
                within::<nessa_contract_sessions::methods::ConversationStartFresh>()
            }
            ProductMethod::ConversationFork => {
                within::<nessa_contract_sessions::methods::ConversationFork>()
            }
            ProductMethod::VaultSetup => within::<nessa_contract_machines::methods::VaultSetup>(),
            ProductMethod::VaultUnlock => within::<nessa_contract_machines::methods::VaultUnlock>(),
            ProductMethod::VaultChangePassphrase => {
                within::<nessa_contract_machines::methods::VaultChangePassphrase>()
            }
            ProductMethod::VaultUnlockWithRecoveryCode => {
                within::<nessa_contract_machines::methods::VaultUnlockWithRecoveryCode>()
            }
            ProductMethod::BoatStatus => within::<nessa_contract_machines::methods::BoatStatus>(),
            ProductMethod::BoatSave => within::<nessa_contract_machines::methods::BoatSave>(),
            ProductMethod::BoatSignIn => within::<nessa_contract_machines::methods::BoatSignIn>(),
            ProductMethod::BoatCancelSignIn => {
                within::<nessa_contract_machines::methods::BoatCancelSignIn>()
            }
            ProductMethod::BoatDisconnect => {
                within::<nessa_contract_machines::methods::BoatDisconnect>()
            }
            ProductMethod::Agent37Save => within::<nessa_contract_machines::methods::Agent37Save>(),
            ProductMethod::CloudChoose => within::<nessa_contract_machines::methods::CloudChoose>(),
            ProductMethod::CloudAwsBegin => {
                within::<nessa_contract_machines::methods::CloudAwsBegin>()
            }
            ProductMethod::CloudAwsGateway => {
                within::<nessa_contract_machines::methods::CloudAwsGateway>()
            }
            ProductMethod::CloudBoxesCreate => {
                within::<nessa_contract_machines::methods::CloudBoxesCreate>()
            }
            ProductMethod::CloudBoxesEnsure => {
                within::<nessa_contract_machines::methods::CloudBoxesEnsure>()
            }
            ProductMethod::CloudBoxesWake => {
                within::<nessa_contract_machines::methods::CloudBoxesWake>()
            }
            ProductMethod::CloudBoxesSleep => {
                within::<nessa_contract_machines::methods::CloudBoxesSleep>()
            }
            ProductMethod::CloudBoxesDelete => {
                within::<nessa_contract_machines::methods::CloudBoxesDelete>()
            }
            ProductMethod::CloudBoxesRemove => {
                within::<nessa_contract_machines::methods::CloudBoxesRemove>()
            }
            ProductMethod::ConversationWebhookCursor => {
                within::<nessa_contract_sessions::methods::ConversationWebhookCursor>()
            }
            ProductMethod::ConversationResetSandbox => {
                within::<nessa_contract_sessions::methods::ConversationResetSandbox>()
            }
            ProductMethod::IssueCreate => within::<nessa_contract_work::methods::IssueCreate>(),
            ProductMethod::IssueSlot => within::<nessa_contract_work::methods::IssueSlot>(),
            ProductMethod::IssueSlotCall => within::<nessa_contract_work::methods::IssueSlotCall>(),
            ProductMethod::IssueHandOff => within::<nessa_contract_work::methods::IssueHandOff>(),
            ProductMethod::ChangesRead => within::<nessa_contract_sessions::methods::ChangesRead>(),
            ProductMethod::ChangesFile => within::<nessa_contract_sessions::methods::ChangesFile>(),
            ProductMethod::ChangesGuideRead => {
                within::<nessa_contract_sessions::methods::ChangesGuideRead>()
            }
            ProductMethod::ChangesGuideSet => {
                within::<nessa_contract_sessions::methods::ChangesGuideSet>()
            }
            ProductMethod::IssueSetSource => {
                within::<nessa_contract_work::methods::IssueSetSource>()
            }
            ProductMethod::IssueSync => within::<nessa_contract_work::methods::IssueSync>(),
            ProductMethod::IssueReadGithub => {
                within::<nessa_contract_work::methods::IssueReadGithub>()
            }
            ProductMethod::EnterpriseJoin => {
                within::<nessa_contract_people::methods::EnterpriseJoin>()
            }
            ProductMethod::EnterpriseRepin => {
                within::<nessa_contract_people::methods::EnterpriseRepin>()
            }
            ProductMethod::ModelAccountSetKey => {
                within::<nessa_contract_machines::methods::ModelAccountSetKey>()
            }
            ProductMethod::ConnectorCreate => {
                within::<nessa_contract_people::methods::ConnectorCreate>()
            }
            ProductMethod::ConnectorRemove => {
                within::<nessa_contract_people::methods::ConnectorRemove>()
            }
            ProductMethod::ConnectorAuthorize => {
                within::<nessa_contract_people::methods::ConnectorAuthorize>()
            }
            ProductMethod::ConnectorRevoke => {
                within::<nessa_contract_people::methods::ConnectorRevoke>()
            }
            ProductMethod::PagePublish => within::<nessa_contract_cloud::methods::PagePublish>(),
            ProductMethod::PageSetAccess => {
                within::<nessa_contract_cloud::methods::PageSetAccess>()
            }
            ProductMethod::PagePublishDraft => {
                within::<nessa_contract_cloud::methods::PagePublishDraft>()
            }
            ProductMethod::PageCopy => within::<nessa_contract_cloud::methods::PageCopy>(),
            ProductMethod::PageCheckOut => within::<nessa_contract_cloud::methods::PageCheckOut>(),
            ProductMethod::ComputeAccounts => {
                within::<nessa_contract_machines::methods::ComputeAccounts>()
            }
            ProductMethod::ComputeConnect => {
                within::<nessa_contract_machines::methods::ComputeConnect>()
            }
            ProductMethod::ComputeDisconnect => {
                within::<nessa_contract_machines::methods::ComputeDisconnect>()
            }
            ProductMethod::ComputeOffers => {
                within::<nessa_contract_machines::methods::ComputeOffers>()
            }
            ProductMethod::ComputeGroups => {
                within::<nessa_contract_machines::methods::ComputeGroups>()
            }
            ProductMethod::ComputeGroup => {
                within::<nessa_contract_machines::methods::ComputeGroup>()
            }
            ProductMethod::ComputeStart => {
                within::<nessa_contract_machines::methods::ComputeStart>()
            }
            ProductMethod::ComputeStop => within::<nessa_contract_machines::methods::ComputeStop>(),
            ProductMethod::ComputeAddresses => {
                within::<nessa_contract_machines::methods::ComputeAddresses>()
            }
            ProductMethod::ComputeRun => within::<nessa_contract_machines::methods::ComputeRun>(),
            ProductMethod::ComputeStartJob => {
                within::<nessa_contract_machines::methods::ComputeStartJob>()
            }
            ProductMethod::ComputeReadJob => {
                within::<nessa_contract_machines::methods::ComputeReadJob>()
            }
            ProductMethod::ComputeStopJob => {
                within::<nessa_contract_machines::methods::ComputeStopJob>()
            }
            _ => TimeLimit::Ordinary,
        }
    }

    #[cfg(test)]
    pub fn takes(self, params: serde_json::Value) -> bool {
        match self {
            ProductMethod::SessionAuthenticate => {
                decodes::<nessa_contract_desk::methods::SessionAuthenticate>(params)
            }
            ProductMethod::AuthSession => {
                decodes::<nessa_contract_desk::methods::AuthSession>(params)
            }
            ProductMethod::SessionRefresh => {
                decodes::<nessa_contract_desk::methods::SessionRefresh>(params)
            }
            ProductMethod::ServerHealth => {
                decodes::<nessa_contract_desk::methods::ServerHealth>(params)
            }
            ProductMethod::ServerReach => {
                decodes::<nessa_contract_desk::methods::ServerReach>(params)
            }
            ProductMethod::ProvidersCloseIssue => {
                decodes::<nessa_contract_work::methods::ProvidersCloseIssue>(params)
            }
            ProductMethod::ProvidersProbe => {
                decodes::<nessa_contract_work::methods::ProvidersProbe>(params)
            }
            ProductMethod::ServerActivity => {
                decodes::<nessa_contract_desk::methods::ServerActivity>(params)
            }
            ProductMethod::ServerDrain => {
                decodes::<nessa_contract_desk::methods::ServerDrain>(params)
            }
            ProductMethod::ServerReopen => {
                decodes::<nessa_contract_desk::methods::ServerReopen>(params)
            }
            ProductMethod::CredentialIssue => {
                decodes::<nessa_contract_people::methods::CredentialIssue>(params)
            }
            ProductMethod::CredentialIssueWindow => {
                decodes::<nessa_contract_people::methods::CredentialIssueWindow>(params)
            }
            ProductMethod::CredentialList => {
                decodes::<nessa_contract_people::methods::CredentialList>(params)
            }
            ProductMethod::CredentialRevoke => {
                decodes::<nessa_contract_people::methods::CredentialRevoke>(params)
            }
            ProductMethod::GroupList => {
                decodes::<nessa_contract_people::methods::GroupList>(params)
            }
            ProductMethod::GroupMembers => {
                decodes::<nessa_contract_people::methods::GroupMembers>(params)
            }
            ProductMethod::GroupCreate => {
                decodes::<nessa_contract_people::methods::GroupCreate>(params)
            }
            ProductMethod::PersonRename => {
                decodes::<nessa_contract_people::methods::PersonRename>(params)
            }
            ProductMethod::PersonMembership => {
                decodes::<nessa_contract_people::methods::PersonMembership>(params)
            }
            ProductMethod::PersonInvite => {
                decodes::<nessa_contract_people::methods::PersonInvite>(params)
            }
            ProductMethod::PersonInvites => {
                decodes::<nessa_contract_people::methods::PersonInvites>(params)
            }
            ProductMethod::PersonWithdrawInvite => {
                decodes::<nessa_contract_people::methods::PersonWithdrawInvite>(params)
            }
            ProductMethod::PersonRemove => {
                decodes::<nessa_contract_people::methods::PersonRemove>(params)
            }
            ProductMethod::PersonRestore => {
                decodes::<nessa_contract_people::methods::PersonRestore>(params)
            }
            ProductMethod::PersonSetRole => {
                decodes::<nessa_contract_people::methods::PersonSetRole>(params)
            }
            ProductMethod::GroupRename => {
                decodes::<nessa_contract_people::methods::GroupRename>(params)
            }
            ProductMethod::GroupMove => {
                decodes::<nessa_contract_people::methods::GroupMove>(params)
            }
            ProductMethod::GroupDelete => {
                decodes::<nessa_contract_people::methods::GroupDelete>(params)
            }
            ProductMethod::GroupAddMember => {
                decodes::<nessa_contract_people::methods::GroupAddMember>(params)
            }
            ProductMethod::GroupRemoveMember => {
                decodes::<nessa_contract_people::methods::GroupRemoveMember>(params)
            }
            ProductMethod::BrowserLoginCode => {
                decodes::<nessa_contract_people::methods::BrowserLoginCode>(params)
            }
            ProductMethod::ConversationCreate => {
                decodes::<nessa_contract_sessions::methods::ConversationCreate>(params)
            }
            ProductMethod::ConversationRead => {
                decodes::<nessa_contract_sessions::methods::ConversationRead>(params)
            }
            ProductMethod::ConversationRecordsHead => {
                decodes::<nessa_contract_sessions::methods::ConversationRecordsHead>(params)
            }
            ProductMethod::ConversationRecordsPage => {
                decodes::<nessa_contract_sessions::methods::ConversationRecordsPage>(params)
            }
            ProductMethod::ConversationList => {
                decodes::<nessa_contract_sessions::methods::ConversationList>(params)
            }
            ProductMethod::ConversationObserve => {
                decodes::<nessa_contract_sessions::methods::ConversationObserve>(params)
            }
            ProductMethod::ConversationSend => {
                decodes::<nessa_contract_sessions::methods::ConversationSend>(params)
            }
            ProductMethod::ConversationSteer => {
                decodes::<nessa_contract_sessions::methods::ConversationSteer>(params)
            }
            ProductMethod::ConversationRemove => {
                decodes::<nessa_contract_sessions::methods::ConversationRemove>(params)
            }
            ProductMethod::ConversationStop => {
                decodes::<nessa_contract_sessions::methods::ConversationStop>(params)
            }
            ProductMethod::ConversationReceipt => {
                decodes::<nessa_contract_sessions::methods::ConversationReceipt>(params)
            }
            ProductMethod::ConversationMessage => {
                decodes::<nessa_contract_sessions::methods::ConversationMessage>(params)
            }
            ProductMethod::ConversationMessageStatus => {
                decodes::<nessa_contract_sessions::methods::ConversationMessageStatus>(params)
            }
            ProductMethod::ConversationAnswer => {
                decodes::<nessa_contract_sessions::methods::ConversationAnswer>(params)
            }
            ProductMethod::ConversationPermissionReview => {
                decodes::<nessa_contract_sessions::methods::ConversationPermissionReview>(params)
            }
            ProductMethod::ConversationQuestionReview => {
                decodes::<nessa_contract_sessions::methods::ConversationQuestionReview>(params)
            }
            ProductMethod::ConversationAnswerQuestion => {
                decodes::<nessa_contract_sessions::methods::ConversationAnswerQuestion>(params)
            }
            ProductMethod::ConversationCancel => {
                decodes::<nessa_contract_sessions::methods::ConversationCancel>(params)
            }
            ProductMethod::ConversationClose => {
                decodes::<nessa_contract_sessions::methods::ConversationClose>(params)
            }
            ProductMethod::ConversationArchive => {
                decodes::<nessa_contract_sessions::methods::ConversationArchive>(params)
            }
            ProductMethod::ConversationUnarchive => {
                decodes::<nessa_contract_sessions::methods::ConversationUnarchive>(params)
            }
            ProductMethod::ConversationRename => {
                decodes::<nessa_contract_sessions::methods::ConversationRename>(params)
            }
            ProductMethod::ConversationDecisions => {
                decodes::<nessa_contract_sessions::methods::ConversationDecisions>(params)
            }
            ProductMethod::ConversationPauseAutoPick => {
                decodes::<nessa_contract_sessions::methods::ConversationPauseAutoPick>(params)
            }
            ProductMethod::DecisionExplain => {
                decodes::<nessa_contract_sessions::methods::DecisionExplain>(params)
            }
            ProductMethod::DecisionLog => {
                decodes::<nessa_contract_sessions::methods::DecisionLog>(params)
            }
            ProductMethod::DecisionOverview => {
                decodes::<nessa_contract_sessions::methods::DecisionOverview>(params)
            }
            ProductMethod::DecisionHelperSettings => {
                decodes::<nessa_contract_sessions::methods::DecisionHelperSettings>(params)
            }
            ProductMethod::DecisionSetHelper => {
                decodes::<nessa_contract_sessions::methods::DecisionSetHelper>(params)
            }
            ProductMethod::DecisionHelperQueue => {
                decodes::<nessa_contract_sessions::methods::DecisionHelperQueue>(params)
            }
            ProductMethod::DecisionShowAnyway => {
                decodes::<nessa_contract_sessions::methods::DecisionShowAnyway>(params)
            }
            ProductMethod::DecisionForgetNote => {
                decodes::<nessa_contract_sessions::methods::DecisionForgetNote>(params)
            }
            ProductMethod::ProjectRules => {
                decodes::<nessa_contract_sessions::methods::ProjectRules>(params)
            }
            ProductMethod::RuleChange => {
                decodes::<nessa_contract_sessions::methods::RuleChange>(params)
            }
            ProductMethod::ConversationDelete => {
                decodes::<nessa_contract_sessions::methods::ConversationDelete>(params)
            }
            ProductMethod::ConversationReorder => {
                decodes::<nessa_contract_sessions::methods::ConversationReorder>(params)
            }
            ProductMethod::ArtifactRead => {
                decodes::<nessa_contract_work::methods::ArtifactRead>(params)
            }
            ProductMethod::ArtifactGet => {
                decodes::<nessa_contract_work::methods::ArtifactGet>(params)
            }
            ProductMethod::ArtifactVersions => {
                decodes::<nessa_contract_work::methods::ArtifactVersions>(params)
            }
            ProductMethod::ArtifactLibrary => {
                decodes::<nessa_contract_work::methods::ArtifactLibrary>(params)
            }
            ProductMethod::ArtifactOpened => {
                decodes::<nessa_contract_work::methods::ArtifactOpened>(params)
            }
            ProductMethod::ArtifactRevise => {
                decodes::<nessa_contract_work::methods::ArtifactRevise>(params)
            }
            ProductMethod::ArtifactSave => {
                decodes::<nessa_contract_work::methods::ArtifactSave>(params)
            }
            ProductMethod::TabOpen => decodes::<nessa_contract_desk::methods::TabOpen>(params),
            ProductMethod::RecordList => {
                decodes::<nessa_contract_work::methods::RecordList>(params)
            }
            ProductMethod::RecordRead => {
                decodes::<nessa_contract_work::methods::RecordRead>(params)
            }
            ProductMethod::RecordWrite => {
                decodes::<nessa_contract_work::methods::RecordWrite>(params)
            }
            ProductMethod::RecordDelete => {
                decodes::<nessa_contract_work::methods::RecordDelete>(params)
            }
            ProductMethod::ReferenceOpen => {
                decodes::<nessa_contract_desk::methods::ReferenceOpen>(params)
            }
            ProductMethod::ArtifactComments => {
                decodes::<nessa_contract_work::methods::ArtifactComments>(params)
            }
            ProductMethod::ArtifactReplies => {
                decodes::<nessa_contract_work::methods::ArtifactReplies>(params)
            }
            ProductMethod::ArtifactComment => {
                decodes::<nessa_contract_work::methods::ArtifactComment>(params)
            }
            ProductMethod::ArtifactReply => {
                decodes::<nessa_contract_work::methods::ArtifactReply>(params)
            }
            ProductMethod::ArtifactResolve => {
                decodes::<nessa_contract_work::methods::ArtifactResolve>(params)
            }
            ProductMethod::AttachmentBegin => {
                decodes::<nessa_contract_sessions::methods::AttachmentBegin>(params)
            }
            ProductMethod::AttachmentWrite => {
                decodes::<nessa_contract_sessions::methods::AttachmentWrite>(params)
            }
            ProductMethod::AgentAccountList => {
                decodes::<nessa_contract_machines::methods::AgentAccountList>(params)
            }
            ProductMethod::AgentAccountAdd => {
                decodes::<nessa_contract_machines::methods::AgentAccountAdd>(params)
            }
            ProductMethod::AgentAccountRename => {
                decodes::<nessa_contract_machines::methods::AgentAccountRename>(params)
            }
            ProductMethod::AgentAccountSetDefault => {
                decodes::<nessa_contract_machines::methods::AgentAccountSetDefault>(params)
            }
            ProductMethod::AgentAccountSetKey => {
                decodes::<nessa_contract_machines::methods::AgentAccountSetKey>(params)
            }
            ProductMethod::AgentAccountRemove => {
                decodes::<nessa_contract_machines::methods::AgentAccountRemove>(params)
            }
            ProductMethod::AgentAccountSignInCommand => {
                decodes::<nessa_contract_machines::methods::AgentAccountSignInCommand>(params)
            }
            ProductMethod::AwayKeyList => {
                decodes::<nessa_contract_machines::methods::AwayKeyList>(params)
            }
            ProductMethod::AwayKeySave => {
                decodes::<nessa_contract_machines::methods::AwayKeySave>(params)
            }
            ProductMethod::AwayKeyForget => {
                decodes::<nessa_contract_machines::methods::AwayKeyForget>(params)
            }
            ProductMethod::AwayKeyLend => {
                decodes::<nessa_contract_machines::methods::AwayKeyLend>(params)
            }
            ProductMethod::AgentsList => {
                decodes::<nessa_contract_machines::methods::AgentsList>(params)
            }
            ProductMethod::AgentsDescribe => {
                decodes::<nessa_contract_machines::methods::AgentsDescribe>(params)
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
            ProductMethod::FollowsStop => {
                decodes::<nessa_contract_desk::methods::FollowsStop>(params)
            }
            ProductMethod::AgentsRuntimeStatus => {
                decodes::<nessa_contract_machines::methods::AgentsRuntimeStatus>(params)
            }
            ProductMethod::AgentsRecheckRuntimes => {
                decodes::<nessa_contract_machines::methods::AgentsRecheckRuntimes>(params)
            }
            ProductMethod::AgentsSetExecutablePath => {
                decodes::<nessa_contract_machines::methods::AgentsSetExecutablePath>(params)
            }
            ProductMethod::AgentsSetEnabled => {
                decodes::<nessa_contract_machines::methods::AgentsSetEnabled>(params)
            }
            ProductMethod::ConversationSetApprovalMode => {
                decodes::<nessa_contract_sessions::methods::ConversationSetApprovalMode>(params)
            }
            ProductMethod::ConversationSetUsageLimitAutoContinue => decodes::<
                nessa_contract_desk::methods::ConversationSetUsageLimitAutoContinue,
            >(params),
            ProductMethod::ConversationCatalogueHead => {
                decodes::<nessa_contract_sessions::methods::ConversationCatalogueHead>(params)
            }
            ProductMethod::ConversationCatalogueManifest => {
                decodes::<nessa_contract_sessions::methods::ConversationCatalogueManifest>(params)
            }
            ProductMethod::ConversationCatalogueResolve => {
                decodes::<nessa_contract_sessions::methods::ConversationCatalogueResolve>(params)
            }
            ProductMethod::McpCallTool => {
                decodes::<nessa_contract_work::methods::McpCallTool>(params)
            }
            ProductMethod::McpReadResource => {
                decodes::<nessa_contract_work::methods::McpReadResource>(params)
            }
            ProductMethod::McpReleaseApp => {
                decodes::<nessa_contract_work::methods::McpReleaseApp>(params)
            }
            ProductMethod::McpSendMessage => {
                decodes::<nessa_contract_work::methods::McpSendMessage>(params)
            }
            ProductMethod::McpUpdateModelContext => {
                decodes::<nessa_contract_work::methods::McpUpdateModelContext>(params)
            }
            ProductMethod::McpServersList => {
                decodes::<nessa_contract_work::methods::McpServersList>(params)
            }
            ProductMethod::McpServersSave => {
                decodes::<nessa_contract_work::methods::McpServersSave>(params)
            }
            ProductMethod::McpServersRemove => {
                decodes::<nessa_contract_work::methods::McpServersRemove>(params)
            }
            ProductMethod::McpServersInspect => {
                decodes::<nessa_contract_work::methods::McpServersInspect>(params)
            }
            ProductMethod::McpServersAuthorize => {
                decodes::<nessa_contract_work::methods::McpServersAuthorize>(params)
            }
            ProductMethod::McpServersRevoke => {
                decodes::<nessa_contract_work::methods::McpServersRevoke>(params)
            }
            ProductMethod::AppsTrusted => {
                decodes::<nessa_contract_work::methods::AppsTrusted>(params)
            }
            ProductMethod::AppsUntrust => {
                decodes::<nessa_contract_work::methods::AppsUntrust>(params)
            }
            ProductMethod::AppsStarter => {
                decodes::<nessa_contract_work::methods::AppsStarter>(params)
            }
            ProductMethod::AppsReview => {
                decodes::<nessa_contract_work::methods::AppsReview>(params)
            }
            ProductMethod::AppsInstall => {
                decodes::<nessa_contract_work::methods::AppsInstall>(params)
            }
            ProductMethod::AppsUpdate => {
                decodes::<nessa_contract_work::methods::AppsUpdate>(params)
            }
            ProductMethod::AppsInstalled => {
                decodes::<nessa_contract_work::methods::AppsInstalled>(params)
            }
            ProductMethod::AppsRead => decodes::<nessa_contract_work::methods::AppsRead>(params),
            ProductMethod::AppsCatalogue => {
                decodes::<nessa_contract_work::methods::AppsCatalogue>(params)
            }
            ProductMethod::AppsCatalogueRead => {
                decodes::<nessa_contract_work::methods::AppsCatalogueRead>(params)
            }
            ProductMethod::AppsUninstall => {
                decodes::<nessa_contract_work::methods::AppsUninstall>(params)
            }
            ProductMethod::AppsApproveVersion => {
                decodes::<nessa_contract_work::methods::AppsApproveVersion>(params)
            }
            ProductMethod::AppsBlockSource => {
                decodes::<nessa_contract_work::methods::AppsBlockSource>(params)
            }
            ProductMethod::AppsSetMounted => {
                decodes::<nessa_contract_work::methods::AppsSetMounted>(params)
            }
            ProductMethod::AppsPermissions => {
                decodes::<nessa_contract_work::methods::AppsPermissions>(params)
            }
            ProductMethod::AppsSetPermission => {
                decodes::<nessa_contract_work::methods::AppsSetPermission>(params)
            }
            ProductMethod::AppsIssueCredential => {
                decodes::<nessa_contract_work::methods::AppsIssueCredential>(params)
            }
            ProductMethod::AppsRevokeCredentials => {
                decodes::<nessa_contract_work::methods::AppsRevokeCredentials>(params)
            }
            ProductMethod::AppsStop => decodes::<nessa_contract_work::methods::AppsStop>(params),
            ProductMethod::AppsTransferBegin => {
                decodes::<nessa_contract_work::methods::AppsTransferBegin>(params)
            }
            ProductMethod::AppsTransferWrite => {
                decodes::<nessa_contract_work::methods::AppsTransferWrite>(params)
            }
            ProductMethod::AppsTransferRead => {
                decodes::<nessa_contract_work::methods::AppsTransferRead>(params)
            }
            ProductMethod::PhoneEndpoint => {
                decodes::<nessa_contract_machines::methods::PhoneEndpoint>(params)
            }
            ProductMethod::PhoneAuthorize => {
                decodes::<nessa_contract_machines::methods::PhoneAuthorize>(params)
            }
            ProductMethod::PhoneStatus => {
                decodes::<nessa_contract_machines::methods::PhoneStatus>(params)
            }
            ProductMethod::PairingCreate => {
                decodes::<nessa_contract_machines::methods::PairingCreate>(params)
            }
            ProductMethod::PairingPending => {
                decodes::<nessa_contract_machines::methods::PairingPending>(params)
            }
            ProductMethod::PairingStatus => {
                decodes::<nessa_contract_machines::methods::PairingStatus>(params)
            }
            ProductMethod::PairingApprove => {
                decodes::<nessa_contract_machines::methods::PairingApprove>(params)
            }
            ProductMethod::PairingDeny => {
                decodes::<nessa_contract_machines::methods::PairingDeny>(params)
            }
            ProductMethod::PairingCancel => {
                decodes::<nessa_contract_machines::methods::PairingCancel>(params)
            }
            ProductMethod::PairingSetLinking => {
                decodes::<nessa_contract_machines::methods::PairingSetLinking>(params)
            }
            ProductMethod::PairingSetTunnel => {
                decodes::<nessa_contract_machines::methods::PairingSetTunnel>(params)
            }
            ProductMethod::PairingTunnel => {
                decodes::<nessa_contract_machines::methods::PairingTunnel>(params)
            }
            ProductMethod::GithubLiveEvents => {
                decodes::<nessa_contract_work::methods::GithubLiveEvents>(params)
            }
            ProductMethod::GithubStatus => {
                decodes::<nessa_contract_work::methods::GithubStatus>(params)
            }
            ProductMethod::GithubConnect => {
                decodes::<nessa_contract_work::methods::GithubConnect>(params)
            }
            ProductMethod::DevicesList => {
                decodes::<nessa_contract_machines::methods::DevicesList>(params)
            }
            ProductMethod::GithubCancel => {
                decodes::<nessa_contract_work::methods::GithubCancel>(params)
            }
            ProductMethod::GithubDisconnect => {
                decodes::<nessa_contract_work::methods::GithubDisconnect>(params)
            }
            ProductMethod::GithubRepositories => {
                decodes::<nessa_contract_work::methods::GithubRepositories>(params)
            }
            ProductMethod::GithubFeed => {
                decodes::<nessa_contract_work::methods::GithubFeed>(params)
            }
            ProductMethod::GithubComments => {
                decodes::<nessa_contract_work::methods::GithubComments>(params)
            }
            ProductMethod::GithubAddComment => {
                decodes::<nessa_contract_work::methods::GithubAddComment>(params)
            }
            ProductMethod::GithubReactComment => {
                decodes::<nessa_contract_work::methods::GithubReactComment>(params)
            }
            ProductMethod::GithubUnreactComment => {
                decodes::<nessa_contract_work::methods::GithubUnreactComment>(params)
            }
            ProductMethod::PeerEnroll => {
                decodes::<nessa_contract_machines::methods::PeerEnroll>(params)
            }
            ProductMethod::PeerList => {
                decodes::<nessa_contract_machines::methods::PeerList>(params)
            }
            ProductMethod::PeerForget => {
                decodes::<nessa_contract_machines::methods::PeerForget>(params)
            }
            ProductMethod::PeerRelay => {
                decodes::<nessa_contract_machines::methods::PeerRelay>(params)
            }
            ProductMethod::PeerFollow => {
                decodes::<nessa_contract_machines::methods::PeerFollow>(params)
            }
            ProductMethod::RemoteList => {
                decodes::<nessa_contract_machines::methods::RemoteList>(params)
            }
            ProductMethod::RemoteAdd => {
                decodes::<nessa_contract_machines::methods::RemoteAdd>(params)
            }
            ProductMethod::RemoteRemove => {
                decodes::<nessa_contract_machines::methods::RemoteRemove>(params)
            }
            ProductMethod::RemoteCredential => {
                decodes::<nessa_contract_machines::methods::RemoteCredential>(params)
            }
            ProductMethod::GrantsFollow => {
                decodes::<nessa_contract_people::methods::GrantsFollow>(params)
            }
            ProductMethod::ConversationSubscribe => {
                decodes::<nessa_contract_sessions::methods::ConversationSubscribe>(params)
            }
            ProductMethod::ConversationFollowList => {
                decodes::<nessa_contract_sessions::methods::ConversationFollowList>(params)
            }
            ProductMethod::ConversationUnsubscribe => {
                decodes::<nessa_contract_sessions::methods::ConversationUnsubscribe>(params)
            }
            ProductMethod::ConversationShare => {
                decodes::<nessa_contract_people::methods::ConversationShare>(params)
            }
            ProductMethod::ConversationUnshare => {
                decodes::<nessa_contract_people::methods::ConversationUnshare>(params)
            }
            ProductMethod::ConversationShares => {
                decodes::<nessa_contract_people::methods::ConversationShares>(params)
            }
            ProductMethod::DirectoryShare => {
                decodes::<nessa_contract_people::methods::DirectoryShare>(params)
            }
            ProductMethod::DirectoryRevoke => {
                decodes::<nessa_contract_people::methods::DirectoryRevoke>(params)
            }
            ProductMethod::DirectoryGrants => {
                decodes::<nessa_contract_people::methods::DirectoryGrants>(params)
            }
            ProductMethod::ConversationPermissionRules => {
                decodes::<nessa_contract_sessions::methods::ConversationPermissionRules>(params)
            }
            ProductMethod::ConversationRevokePermissionRule => decodes::<
                nessa_contract_sessions::methods::ConversationRevokePermissionRule,
            >(params),
            ProductMethod::WorkspacePublish => {
                decodes::<nessa_contract_desk::methods::WorkspacePublish>(params)
            }
            ProductMethod::WorkspaceAnswer => {
                decodes::<nessa_contract_desk::methods::WorkspaceAnswer>(params)
            }
            ProductMethod::WorkspaceRead => {
                decodes::<nessa_contract_desk::methods::WorkspaceRead>(params)
            }
            ProductMethod::WorkspaceArrange => {
                decodes::<nessa_contract_desk::methods::WorkspaceArrange>(params)
            }
            ProductMethod::WorkspaceClosePane => {
                decodes::<nessa_contract_desk::methods::WorkspaceClosePane>(params)
            }
            ProductMethod::ChannelCreate => {
                decodes::<nessa_contract_sessions::methods::ChannelCreate>(params)
            }
            ProductMethod::OwnerTransfer => {
                decodes::<nessa_contract_people::methods::OwnerTransfer>(params)
            }
            ProductMethod::OwnerChoices => {
                decodes::<nessa_contract_people::methods::OwnerChoices>(params)
            }
            ProductMethod::OwnerPeople => {
                decodes::<nessa_contract_people::methods::OwnerPeople>(params)
            }
            ProductMethod::ChannelList => {
                decodes::<nessa_contract_sessions::methods::ChannelList>(params)
            }
            ProductMethod::ChannelSetCoordinator => {
                decodes::<nessa_contract_sessions::methods::ChannelSetCoordinator>(params)
            }
            ProductMethod::ChannelSetDefaults => {
                decodes::<nessa_contract_sessions::methods::ChannelSetDefaults>(params)
            }
            ProductMethod::ChannelSetHome => {
                decodes::<nessa_contract_sessions::methods::ChannelSetHome>(params)
            }
            ProductMethod::ChannelFolderPack => {
                decodes::<nessa_contract_sessions::methods::ChannelFolderPack>(params)
            }
            ProductMethod::ChannelFolderRead => {
                decodes::<nessa_contract_sessions::methods::ChannelFolderRead>(params)
            }
            ProductMethod::ChannelIcon => {
                decodes::<nessa_contract_sessions::methods::ChannelIcon>(params)
            }
            ProductMethod::ChannelFolderSeed => {
                decodes::<nessa_contract_sessions::methods::ChannelFolderSeed>(params)
            }
            ProductMethod::ReplyStyleRead => {
                decodes::<nessa_contract_sessions::methods::ReplyStyleRead>(params)
            }
            ProductMethod::ReplyStyleSet => {
                decodes::<nessa_contract_sessions::methods::ReplyStyleSet>(params)
            }
            ProductMethod::ConversationSubscribeEvents => {
                decodes::<nessa_contract_sessions::methods::ConversationSubscribeEvents>(params)
            }
            ProductMethod::ConversationReadEarlier => {
                decodes::<nessa_contract_sessions::methods::ConversationReadEarlier>(params)
            }
            ProductMethod::ConversationWhoami => {
                decodes::<nessa_contract_sessions::methods::ConversationWhoami>(params)
            }
            ProductMethod::ConversationReadTranscript => {
                decodes::<nessa_contract_sessions::methods::ConversationReadTranscript>(params)
            }
            ProductMethod::ConversationSearchTranscript => {
                decodes::<nessa_contract_sessions::methods::ConversationSearchTranscript>(params)
            }
            ProductMethod::ConversationReadAttachment => {
                decodes::<nessa_contract_sessions::methods::ConversationReadAttachment>(params)
            }
            ProductMethod::ConversationPeek => {
                decodes::<nessa_contract_sessions::methods::ConversationPeek>(params)
            }
            ProductMethod::ConversationSetModel => {
                decodes::<nessa_contract_sessions::methods::ConversationSetModel>(params)
            }
            ProductMethod::ConversationSwitchAgent => {
                decodes::<nessa_contract_sessions::methods::ConversationSwitchAgent>(params)
            }
            ProductMethod::ConversationStartFresh => {
                decodes::<nessa_contract_sessions::methods::ConversationStartFresh>(params)
            }
            ProductMethod::ConversationFork => {
                decodes::<nessa_contract_sessions::methods::ConversationFork>(params)
            }
            ProductMethod::VaultStatus => {
                decodes::<nessa_contract_machines::methods::VaultStatus>(params)
            }
            ProductMethod::VaultSetup => {
                decodes::<nessa_contract_machines::methods::VaultSetup>(params)
            }
            ProductMethod::VaultUnlock => {
                decodes::<nessa_contract_machines::methods::VaultUnlock>(params)
            }
            ProductMethod::VaultChangePassphrase => {
                decodes::<nessa_contract_machines::methods::VaultChangePassphrase>(params)
            }
            ProductMethod::VaultMakeRecoveryCode => {
                decodes::<nessa_contract_machines::methods::VaultMakeRecoveryCode>(params)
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
            ProductMethod::BoatStatus => {
                decodes::<nessa_contract_machines::methods::BoatStatus>(params)
            }
            ProductMethod::BoatSave => {
                decodes::<nessa_contract_machines::methods::BoatSave>(params)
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
            ProductMethod::Agent37Status => {
                decodes::<nessa_contract_machines::methods::Agent37Status>(params)
            }
            ProductMethod::Agent37Save => {
                decodes::<nessa_contract_machines::methods::Agent37Save>(params)
            }
            ProductMethod::Agent37Disconnect => {
                decodes::<nessa_contract_machines::methods::Agent37Disconnect>(params)
            }
            ProductMethod::CloudRead => {
                decodes::<nessa_contract_machines::methods::CloudRead>(params)
            }
            ProductMethod::CloudChoose => {
                decodes::<nessa_contract_machines::methods::CloudChoose>(params)
            }
            ProductMethod::PreviewOpen => {
                decodes::<nessa_contract_desk::methods::PreviewOpen>(params)
            }
            ProductMethod::CloudAwsProfiles => {
                decodes::<nessa_contract_machines::methods::CloudAwsProfiles>(params)
            }
            ProductMethod::CloudAwsBegin => {
                decodes::<nessa_contract_machines::methods::CloudAwsBegin>(params)
            }
            ProductMethod::CloudAwsRead => {
                decodes::<nessa_contract_machines::methods::CloudAwsRead>(params)
            }
            ProductMethod::CloudAwsPlan => {
                decodes::<nessa_contract_machines::methods::CloudAwsPlan>(params)
            }
            ProductMethod::CloudAwsBack => {
                decodes::<nessa_contract_machines::methods::CloudAwsBack>(params)
            }
            ProductMethod::CloudAwsApprove => {
                decodes::<nessa_contract_machines::methods::CloudAwsApprove>(params)
            }
            ProductMethod::CloudAwsRemove => {
                decodes::<nessa_contract_machines::methods::CloudAwsRemove>(params)
            }
            ProductMethod::CloudAwsAgain => {
                decodes::<nessa_contract_machines::methods::CloudAwsAgain>(params)
            }
            ProductMethod::CloudAwsClose => {
                decodes::<nessa_contract_machines::methods::CloudAwsClose>(params)
            }
            ProductMethod::CloudAwsGateway => {
                decodes::<nessa_contract_machines::methods::CloudAwsGateway>(params)
            }
            ProductMethod::CloudBoxesList => {
                decodes::<nessa_contract_machines::methods::CloudBoxesList>(params)
            }
            ProductMethod::CloudBoxesCreate => {
                decodes::<nessa_contract_machines::methods::CloudBoxesCreate>(params)
            }
            ProductMethod::CloudBoxesEnsure => {
                decodes::<nessa_contract_machines::methods::CloudBoxesEnsure>(params)
            }
            ProductMethod::CloudBoxesWake => {
                decodes::<nessa_contract_machines::methods::CloudBoxesWake>(params)
            }
            ProductMethod::CloudBoxesSleep => {
                decodes::<nessa_contract_machines::methods::CloudBoxesSleep>(params)
            }
            ProductMethod::CloudBoxesRename => {
                decodes::<nessa_contract_machines::methods::CloudBoxesRename>(params)
            }
            ProductMethod::CloudBoxesDelete => {
                decodes::<nessa_contract_machines::methods::CloudBoxesDelete>(params)
            }
            ProductMethod::CloudBoxesRemove => {
                decodes::<nessa_contract_machines::methods::CloudBoxesRemove>(params)
            }
            ProductMethod::ConversationWebhookCursor => {
                decodes::<nessa_contract_sessions::methods::ConversationWebhookCursor>(params)
            }
            ProductMethod::ConversationWebhookReset => {
                decodes::<nessa_contract_sessions::methods::ConversationWebhookReset>(params)
            }
            ProductMethod::ConversationResetSandbox => {
                decodes::<nessa_contract_sessions::methods::ConversationResetSandbox>(params)
            }
            ProductMethod::VoiceStatus => {
                decodes::<nessa_contract_sessions::methods::VoiceStatus>(params)
            }
            ProductMethod::VoiceSaveKey => {
                decodes::<nessa_contract_sessions::methods::VoiceSaveKey>(params)
            }
            ProductMethod::VoiceForgetKey => {
                decodes::<nessa_contract_sessions::methods::VoiceForgetKey>(params)
            }
            ProductMethod::VoiceStartCall => {
                decodes::<nessa_contract_sessions::methods::VoiceStartCall>(params)
            }
            ProductMethod::VoiceRead => {
                decodes::<nessa_contract_sessions::methods::VoiceRead>(params)
            }
            ProductMethod::VoiceRenewCall => {
                decodes::<nessa_contract_sessions::methods::VoiceRenewCall>(params)
            }
            ProductMethod::VoiceEndCall => {
                decodes::<nessa_contract_sessions::methods::VoiceEndCall>(params)
            }
            ProductMethod::TerminalOpen => {
                decodes::<nessa_contract_desk::methods::TerminalOpen>(params)
            }
            ProductMethod::TerminalList => {
                decodes::<nessa_contract_desk::methods::TerminalList>(params)
            }
            ProductMethod::TerminalAttach => {
                decodes::<nessa_contract_desk::methods::TerminalAttach>(params)
            }
            ProductMethod::TerminalFocus => {
                decodes::<nessa_contract_desk::methods::TerminalFocus>(params)
            }
            ProductMethod::TerminalFit => {
                decodes::<nessa_contract_desk::methods::TerminalFit>(params)
            }
            ProductMethod::TerminalDetach => {
                decodes::<nessa_contract_desk::methods::TerminalDetach>(params)
            }
            ProductMethod::TerminalInput => {
                decodes::<nessa_contract_desk::methods::TerminalInput>(params)
            }
            ProductMethod::TerminalHistory => {
                decodes::<nessa_contract_desk::methods::TerminalHistory>(params)
            }
            ProductMethod::TerminalRead => {
                decodes::<nessa_contract_desk::methods::TerminalRead>(params)
            }
            ProductMethod::TerminalClose => {
                decodes::<nessa_contract_desk::methods::TerminalClose>(params)
            }
            ProductMethod::TerminalRename => {
                decodes::<nessa_contract_desk::methods::TerminalRename>(params)
            }
            ProductMethod::TerminalResumeSettings => {
                decodes::<nessa_contract_desk::methods::TerminalResumeSettings>(params)
            }
            ProductMethod::TerminalSetResumeSettings => {
                decodes::<nessa_contract_desk::methods::TerminalSetResumeSettings>(params)
            }
            ProductMethod::TerminalForgetSaved => {
                decodes::<nessa_contract_desk::methods::TerminalForgetSaved>(params)
            }
            ProductMethod::IssueCreate => {
                decodes::<nessa_contract_work::methods::IssueCreate>(params)
            }
            ProductMethod::IssueList => decodes::<nessa_contract_work::methods::IssueList>(params),
            ProductMethod::IssueRead => decodes::<nessa_contract_work::methods::IssueRead>(params),
            ProductMethod::IssueSlot => decodes::<nessa_contract_work::methods::IssueSlot>(params),
            ProductMethod::IssueSlotCall => {
                decodes::<nessa_contract_work::methods::IssueSlotCall>(params)
            }
            ProductMethod::IssueSlotClose => {
                decodes::<nessa_contract_work::methods::IssueSlotClose>(params)
            }
            ProductMethod::IssueReadText => {
                decodes::<nessa_contract_work::methods::IssueReadText>(params)
            }
            ProductMethod::IssueUpdate => {
                decodes::<nessa_contract_work::methods::IssueUpdate>(params)
            }
            ProductMethod::IssueSetStatus => {
                decodes::<nessa_contract_work::methods::IssueSetStatus>(params)
            }
            ProductMethod::IssueHandOff => {
                decodes::<nessa_contract_work::methods::IssueHandOff>(params)
            }
            ProductMethod::IssueSetHelper => {
                decodes::<nessa_contract_work::methods::IssueSetHelper>(params)
            }
            ProductMethod::IssueComment => {
                decodes::<nessa_contract_work::methods::IssueComment>(params)
            }
            ProductMethod::IssueLinkExternal => {
                decodes::<nessa_contract_work::methods::IssueLinkExternal>(params)
            }
            ProductMethod::ChangesRead => {
                decodes::<nessa_contract_sessions::methods::ChangesRead>(params)
            }
            ProductMethod::ChangesFile => {
                decodes::<nessa_contract_sessions::methods::ChangesFile>(params)
            }
            ProductMethod::ChangesGuideRead => {
                decodes::<nessa_contract_sessions::methods::ChangesGuideRead>(params)
            }
            ProductMethod::ChangesGuideSet => {
                decodes::<nessa_contract_sessions::methods::ChangesGuideSet>(params)
            }
            ProductMethod::IssueReadSource => {
                decodes::<nessa_contract_work::methods::IssueReadSource>(params)
            }
            ProductMethod::IssueSetSource => {
                decodes::<nessa_contract_work::methods::IssueSetSource>(params)
            }
            ProductMethod::IssueSync => decodes::<nessa_contract_work::methods::IssueSync>(params),
            ProductMethod::IssueReadGithub => {
                decodes::<nessa_contract_work::methods::IssueReadGithub>(params)
            }
            ProductMethod::IssueFollow => {
                decodes::<nessa_contract_work::methods::IssueFollow>(params)
            }
            ProductMethod::IssueChildren => {
                decodes::<nessa_contract_work::methods::IssueChildren>(params)
            }
            ProductMethod::ShareGrant => {
                decodes::<nessa_contract_people::methods::ShareGrant>(params)
            }
            ProductMethod::ShareRevoke => {
                decodes::<nessa_contract_people::methods::ShareRevoke>(params)
            }
            ProductMethod::ShareList => {
                decodes::<nessa_contract_people::methods::ShareList>(params)
            }
            ProductMethod::ShareReceived => {
                decodes::<nessa_contract_people::methods::ShareReceived>(params)
            }
            ProductMethod::ShareChats => {
                decodes::<nessa_contract_people::methods::ShareChats>(params)
            }
            ProductMethod::ShareCandidates => {
                decodes::<nessa_contract_people::methods::ShareCandidates>(params)
            }
            ProductMethod::OrgKeys => decodes::<nessa_contract_people::methods::OrgKeys>(params),
            ProductMethod::OrgAttestGateway => {
                decodes::<nessa_contract_people::methods::OrgAttestGateway>(params)
            }
            ProductMethod::OrgAttestSession => {
                decodes::<nessa_contract_people::methods::OrgAttestSession>(params)
            }
            ProductMethod::ShareOffer => {
                decodes::<nessa_contract_people::methods::ShareOffer>(params)
            }
            ProductMethod::ShareOfferRevoke => {
                decodes::<nessa_contract_people::methods::ShareOfferRevoke>(params)
            }
            ProductMethod::ShareOffers => {
                decodes::<nessa_contract_people::methods::ShareOffers>(params)
            }
            ProductMethod::OrgLink => decodes::<nessa_contract_people::methods::OrgLink>(params),
            ProductMethod::OrgGatewayProof => {
                decodes::<nessa_contract_people::methods::OrgGatewayProof>(params)
            }
            ProductMethod::OrgUnlink => {
                decodes::<nessa_contract_people::methods::OrgUnlink>(params)
            }
            ProductMethod::EnterpriseStatus => {
                decodes::<nessa_contract_people::methods::EnterpriseStatus>(params)
            }
            ProductMethod::EnterpriseLeave => {
                decodes::<nessa_contract_people::methods::EnterpriseLeave>(params)
            }
            ProductMethod::EnterpriseInspectInvite => {
                decodes::<nessa_contract_people::methods::EnterpriseInspectInvite>(params)
            }
            ProductMethod::EnterpriseJoin => {
                decodes::<nessa_contract_people::methods::EnterpriseJoin>(params)
            }
            ProductMethod::EnterpriseRepin => {
                decodes::<nessa_contract_people::methods::EnterpriseRepin>(params)
            }
            ProductMethod::EnterpriseInvites => {
                decodes::<nessa_contract_people::methods::EnterpriseInvites>(params)
            }
            ProductMethod::EnterprisePrepareAdmin => {
                decodes::<nessa_contract_people::methods::EnterprisePrepareAdmin>(params)
            }
            ProductMethod::EnterpriseInvite => {
                decodes::<nessa_contract_people::methods::EnterpriseInvite>(params)
            }
            ProductMethod::EnterpriseWithdrawInvite => {
                decodes::<nessa_contract_people::methods::EnterpriseWithdrawInvite>(params)
            }
            ProductMethod::EnterpriseRemoveOrg => {
                decodes::<nessa_contract_people::methods::EnterpriseRemoveOrg>(params)
            }
            ProductMethod::EnterpriseSetPolicy => {
                decodes::<nessa_contract_people::methods::EnterpriseSetPolicy>(params)
            }
            ProductMethod::EnterpriseSetIdentity => {
                decodes::<nessa_contract_people::methods::EnterpriseSetIdentity>(params)
            }
            ProductMethod::EnterpriseAdminsSet => {
                decodes::<nessa_contract_people::methods::EnterpriseAdminsSet>(params)
            }
            ProductMethod::EnterprisePersonRename => {
                decodes::<nessa_contract_people::methods::EnterprisePersonRename>(params)
            }
            ProductMethod::EnterprisePersonSuspend => {
                decodes::<nessa_contract_people::methods::EnterprisePersonSuspend>(params)
            }
            ProductMethod::EnterprisePersonRemove => {
                decodes::<nessa_contract_people::methods::EnterprisePersonRemove>(params)
            }
            ProductMethod::EnterprisePersonRestore => {
                decodes::<nessa_contract_people::methods::EnterprisePersonRestore>(params)
            }
            ProductMethod::EnterprisePeople => {
                decodes::<nessa_contract_people::methods::EnterprisePeople>(params)
            }
            ProductMethod::OrgPolicyGet => {
                decodes::<nessa_contract_people::methods::OrgPolicyGet>(params)
            }
            ProductMethod::OrgPolicySet => {
                decodes::<nessa_contract_people::methods::OrgPolicySet>(params)
            }
            ProductMethod::DirectorySearch => {
                decodes::<nessa_contract_people::methods::DirectorySearch>(params)
            }
            ProductMethod::DirectoryTeams => {
                decodes::<nessa_contract_people::methods::DirectoryTeams>(params)
            }
            ProductMethod::OrgLinkStatus => {
                decodes::<nessa_contract_people::methods::OrgLinkStatus>(params)
            }
            ProductMethod::GuestRefresh => {
                decodes::<nessa_contract_people::methods::GuestRefresh>(params)
            }
            ProductMethod::GuestKey => decodes::<nessa_contract_people::methods::GuestKey>(params),
            ProductMethod::GuestDial => {
                decodes::<nessa_contract_people::methods::GuestDial>(params)
            }
            ProductMethod::GuestHangUp => {
                decodes::<nessa_contract_people::methods::GuestHangUp>(params)
            }
            ProductMethod::VisitorStatement => {
                decodes::<nessa_contract_people::methods::VisitorStatement>(params)
            }
            ProductMethod::BudgetList => {
                decodes::<nessa_contract_machines::methods::BudgetList>(params)
            }
            ProductMethod::BudgetSet => {
                decodes::<nessa_contract_machines::methods::BudgetSet>(params)
            }
            ProductMethod::BudgetRemove => {
                decodes::<nessa_contract_machines::methods::BudgetRemove>(params)
            }
            ProductMethod::ModelUsageList => {
                decodes::<nessa_contract_machines::methods::ModelUsageList>(params)
            }
            ProductMethod::UsageSummary => {
                decodes::<nessa_contract_machines::methods::UsageSummary>(params)
            }
            ProductMethod::ModelAccountGet => {
                decodes::<nessa_contract_machines::methods::ModelAccountGet>(params)
            }
            ProductMethod::ModelAccountSetKey => {
                decodes::<nessa_contract_machines::methods::ModelAccountSetKey>(params)
            }
            ProductMethod::ModelAccountClearKey => {
                decodes::<nessa_contract_machines::methods::ModelAccountClearKey>(params)
            }
            ProductMethod::ProfileList => {
                decodes::<nessa_contract_people::methods::ProfileList>(params)
            }
            ProductMethod::ProfileSave => {
                decodes::<nessa_contract_people::methods::ProfileSave>(params)
            }
            ProductMethod::ProfileRemove => {
                decodes::<nessa_contract_people::methods::ProfileRemove>(params)
            }
            ProductMethod::ProfileAttachConnector => {
                decodes::<nessa_contract_people::methods::ProfileAttachConnector>(params)
            }
            ProductMethod::ProfileDetachConnector => {
                decodes::<nessa_contract_people::methods::ProfileDetachConnector>(params)
            }
            ProductMethod::ConnectorList => {
                decodes::<nessa_contract_people::methods::ConnectorList>(params)
            }
            ProductMethod::ConnectorCreate => {
                decodes::<nessa_contract_people::methods::ConnectorCreate>(params)
            }
            ProductMethod::ConnectorRemove => {
                decodes::<nessa_contract_people::methods::ConnectorRemove>(params)
            }
            ProductMethod::ConversationSetProfile => {
                decodes::<nessa_contract_sessions::methods::ConversationSetProfile>(params)
            }
            ProductMethod::ConnectorAuthorize => {
                decodes::<nessa_contract_people::methods::ConnectorAuthorize>(params)
            }
            ProductMethod::ConnectorRevoke => {
                decodes::<nessa_contract_people::methods::ConnectorRevoke>(params)
            }
            ProductMethod::GithubAppRead => {
                decodes::<nessa_contract_people::methods::GithubAppRead>(params)
            }
            ProductMethod::GithubAppRegister => {
                decodes::<nessa_contract_people::methods::GithubAppRegister>(params)
            }
            ProductMethod::NessaCloudStatus => {
                decodes::<nessa_contract_cloud::methods::NessaCloudStatus>(params)
            }
            ProductMethod::NessaCloudSignIn => {
                decodes::<nessa_contract_cloud::methods::NessaCloudSignIn>(params)
            }
            ProductMethod::NessaCloudCancelSignIn => {
                decodes::<nessa_contract_cloud::methods::NessaCloudCancelSignIn>(params)
            }
            ProductMethod::NessaCloudDisconnect => {
                decodes::<nessa_contract_cloud::methods::NessaCloudDisconnect>(params)
            }
            ProductMethod::NessaCloudHooksList => {
                decodes::<nessa_contract_cloud::methods::NessaCloudHooksList>(params)
            }
            ProductMethod::NessaCloudHooksCreate => {
                decodes::<nessa_contract_cloud::methods::NessaCloudHooksCreate>(params)
            }
            ProductMethod::NessaCloudHooksSetSigningSecret => {
                decodes::<nessa_contract_cloud::methods::NessaCloudHooksSetSigningSecret>(params)
            }
            ProductMethod::NessaCloudHooksRevoke => {
                decodes::<nessa_contract_cloud::methods::NessaCloudHooksRevoke>(params)
            }
            ProductMethod::NessaCloudHooksDeadLetters => {
                decodes::<nessa_contract_cloud::methods::NessaCloudHooksDeadLetters>(params)
            }
            ProductMethod::NessaCloudHooksDismissDeadLetter => {
                decodes::<nessa_contract_cloud::methods::NessaCloudHooksDismissDeadLetter>(params)
            }
            ProductMethod::ArtifactCreate => {
                decodes::<nessa_contract_work::methods::ArtifactCreate>(params)
            }
            ProductMethod::ArtifactRename => {
                decodes::<nessa_contract_work::methods::ArtifactRename>(params)
            }
            ProductMethod::ArtifactMove => {
                decodes::<nessa_contract_work::methods::ArtifactMove>(params)
            }
            ProductMethod::ArtifactDelete => {
                decodes::<nessa_contract_work::methods::ArtifactDelete>(params)
            }
            ProductMethod::ArtifactChats => {
                decodes::<nessa_contract_work::methods::ArtifactChats>(params)
            }
            ProductMethod::ArtifactLink => {
                decodes::<nessa_contract_work::methods::ArtifactLink>(params)
            }
            ProductMethod::ArtifactUnlink => {
                decodes::<nessa_contract_work::methods::ArtifactUnlink>(params)
            }
            ProductMethod::ArtifactFollow => {
                decodes::<nessa_contract_work::methods::ArtifactFollow>(params)
            }
            ProductMethod::FolderList => {
                decodes::<nessa_contract_work::methods::FolderList>(params)
            }
            ProductMethod::FolderCreate => {
                decodes::<nessa_contract_work::methods::FolderCreate>(params)
            }
            ProductMethod::FolderRename => {
                decodes::<nessa_contract_work::methods::FolderRename>(params)
            }
            ProductMethod::FolderMove => {
                decodes::<nessa_contract_work::methods::FolderMove>(params)
            }
            ProductMethod::FolderDelete => {
                decodes::<nessa_contract_work::methods::FolderDelete>(params)
            }
            ProductMethod::DocJoin => decodes::<nessa_contract_cloud::methods::DocJoin>(params),
            ProductMethod::DocKeep => decodes::<nessa_contract_cloud::methods::DocKeep>(params),
            ProductMethod::DocPersonKey => {
                decodes::<nessa_contract_cloud::methods::DocPersonKey>(params)
            }
            ProductMethod::DocPart => decodes::<nessa_contract_cloud::methods::DocPart>(params),
            ProductMethod::DocChange => decodes::<nessa_contract_cloud::methods::DocChange>(params),
            ProductMethod::DocPresence => {
                decodes::<nessa_contract_cloud::methods::DocPresence>(params)
            }
            ProductMethod::DocDone => decodes::<nessa_contract_cloud::methods::DocDone>(params),
            ProductMethod::DocLeave => decodes::<nessa_contract_cloud::methods::DocLeave>(params),
            ProductMethod::PageList => decodes::<nessa_contract_cloud::methods::PageList>(params),
            ProductMethod::PageFind => decodes::<nessa_contract_cloud::methods::PageFind>(params),
            ProductMethod::PageRead => decodes::<nessa_contract_cloud::methods::PageRead>(params),
            ProductMethod::PageReleases => {
                decodes::<nessa_contract_cloud::methods::PageReleases>(params)
            }
            ProductMethod::PageSaves => decodes::<nessa_contract_cloud::methods::PageSaves>(params),
            ProductMethod::PageVisits => {
                decodes::<nessa_contract_cloud::methods::PageVisits>(params)
            }
            ProductMethod::PagePublish => {
                decodes::<nessa_contract_cloud::methods::PagePublish>(params)
            }
            ProductMethod::PageRestore => {
                decodes::<nessa_contract_cloud::methods::PageRestore>(params)
            }
            ProductMethod::PageRestoreSave => {
                decodes::<nessa_contract_cloud::methods::PageRestoreSave>(params)
            }
            ProductMethod::PageSetAccess => {
                decodes::<nessa_contract_cloud::methods::PageSetAccess>(params)
            }
            ProductMethod::PageReplaceLink => {
                decodes::<nessa_contract_cloud::methods::PageReplaceLink>(params)
            }
            ProductMethod::PageSetOptions => {
                decodes::<nessa_contract_cloud::methods::PageSetOptions>(params)
            }
            ProductMethod::PageSetLive => {
                decodes::<nessa_contract_cloud::methods::PageSetLive>(params)
            }
            ProductMethod::PageSetServerUnlock => {
                decodes::<nessa_contract_cloud::methods::PageSetServerUnlock>(params)
            }
            ProductMethod::PageTakeDown => {
                decodes::<nessa_contract_cloud::methods::PageTakeDown>(params)
            }
            ProductMethod::PageDelete => {
                decodes::<nessa_contract_cloud::methods::PageDelete>(params)
            }
            ProductMethod::PageInvite => {
                decodes::<nessa_contract_cloud::methods::PageInvite>(params)
            }
            ProductMethod::PageSetRole => {
                decodes::<nessa_contract_cloud::methods::PageSetRole>(params)
            }
            ProductMethod::PageRemovePerson => {
                decodes::<nessa_contract_cloud::methods::PageRemovePerson>(params)
            }
            ProductMethod::PagePublishDraft => {
                decodes::<nessa_contract_cloud::methods::PagePublishDraft>(params)
            }
            ProductMethod::PageCloseDraft => {
                decodes::<nessa_contract_cloud::methods::PageCloseDraft>(params)
            }
            ProductMethod::PagePeople => {
                decodes::<nessa_contract_cloud::methods::PagePeople>(params)
            }
            ProductMethod::PageCopy => decodes::<nessa_contract_cloud::methods::PageCopy>(params),
            ProductMethod::PageCheckOut => {
                decodes::<nessa_contract_cloud::methods::PageCheckOut>(params)
            }
            ProductMethod::PageStanding => {
                decodes::<nessa_contract_cloud::methods::PageStanding>(params)
            }
            ProductMethod::CopiesStatus => {
                decodes::<nessa_contract_cloud::methods::CopiesStatus>(params)
            }
            ProductMethod::CopiesSet => decodes::<nessa_contract_cloud::methods::CopiesSet>(params),
            ProductMethod::CopiesSetArtifact => {
                decodes::<nessa_contract_cloud::methods::CopiesSetArtifact>(params)
            }
            ProductMethod::CopiesComputers => {
                decodes::<nessa_contract_cloud::methods::CopiesComputers>(params)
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
            ProductMethod::AccountKeyStatus => {
                decodes::<nessa_contract_cloud::methods::AccountKeyStatus>(params)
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
            ProductMethod::AccountKeyApprovals => {
                decodes::<nessa_contract_cloud::methods::AccountKeyApprovals>(params)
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
            ProductMethod::AccountKeyDevices => {
                decodes::<nessa_contract_cloud::methods::AccountKeyDevices>(params)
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
            ProductMethod::AccountKeySetServerAccess => {
                decodes::<nessa_contract_cloud::methods::AccountKeySetServerAccess>(params)
            }
            ProductMethod::AccountKeyUnlocks => {
                decodes::<nessa_contract_cloud::methods::AccountKeyUnlocks>(params)
            }
            ProductMethod::NessaCloudUsage => {
                decodes::<nessa_contract_cloud::methods::NessaCloudUsage>(params)
            }
            ProductMethod::ComputeAccounts => {
                decodes::<nessa_contract_machines::methods::ComputeAccounts>(params)
            }
            ProductMethod::ComputeConnect => {
                decodes::<nessa_contract_machines::methods::ComputeConnect>(params)
            }
            ProductMethod::ComputeDisconnect => {
                decodes::<nessa_contract_machines::methods::ComputeDisconnect>(params)
            }
            ProductMethod::ComputePrices => {
                decodes::<nessa_contract_machines::methods::ComputePrices>(params)
            }
            ProductMethod::ComputeOffers => {
                decodes::<nessa_contract_machines::methods::ComputeOffers>(params)
            }
            ProductMethod::ComputeGroups => {
                decodes::<nessa_contract_machines::methods::ComputeGroups>(params)
            }
            ProductMethod::ComputeGroup => {
                decodes::<nessa_contract_machines::methods::ComputeGroup>(params)
            }
            ProductMethod::ComputeStart => {
                decodes::<nessa_contract_machines::methods::ComputeStart>(params)
            }
            ProductMethod::ComputeStop => {
                decodes::<nessa_contract_machines::methods::ComputeStop>(params)
            }
            ProductMethod::ComputeAddresses => {
                decodes::<nessa_contract_machines::methods::ComputeAddresses>(params)
            }
            ProductMethod::ComputeRun => {
                decodes::<nessa_contract_machines::methods::ComputeRun>(params)
            }
            ProductMethod::ComputeStartJob => {
                decodes::<nessa_contract_machines::methods::ComputeStartJob>(params)
            }
            ProductMethod::ComputeReadJob => {
                decodes::<nessa_contract_machines::methods::ComputeReadJob>(params)
            }
            ProductMethod::ComputeStopJob => {
                decodes::<nessa_contract_machines::methods::ComputeStopJob>(params)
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
