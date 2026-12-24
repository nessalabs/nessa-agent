const enterpriseInviteMethods = [
  "enterprise.inspectInvite",
  "enterprise.join",
  "enterprise.repin",
]

const enterpriseAdminMethods = [
  "enterprise.invite",
  "enterprise.withdrawInvite",
  "enterprise.removeOrg",
  "enterprise.setPolicy",
  "enterprise.setIdentity",
  "enterprise.admins.set",
  "enterprise.person.",
  "enterprise.people",
]

const voiceMethodsOfChats = ["voice.startCall", "voice.read"]

export const methodErrorEnums = {
  AccountKeyErrorCode: ["accountKey."],
  Agent37ErrorCode: ["agent37."],
  AgentAccountErrorCode: ["agentAccount."],
  AgentRuntimeCommandErrorCode: [
    "agents.list",
    "agents.applyLaunchSources",
    "agents.setLaunchSource",
    "agents.setNativeHooks",
    "agents.recheckRuntimes",
    "agents.setExecutablePath",
    "agents.setEnabled",
  ],
  AppRecordErrorCode: ["record."],
  ArtifactErrorCode: [
    "artifact.read",
    "artifact.get",
    "artifact.versions",
    "artifact.comments",
    "artifact.replies",
    "artifact.comment",
    "artifact.reply",
    "artifact.resolve",
    "artifact.revise",
  ],
  AppsErrorCode: [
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
    "record.",
  ],
  AwsSetupErrorCode: ["cloud.aws."],
  BoatErrorCode: ["boat."],
  BudgetErrorCode: ["budget.", "modelUsage.", "usage."],
  CatalogueReadErrorCode: [
    "conversation.catalogueHead",
    "conversation.catalogueManifest",
    "conversation.catalogueResolve",
  ],
  ChangesErrorCode: ["changes."],
  ChannelErrorCode: ["channel.", "owner."],
  DeviceGrantErrorCode: [
    "conversation.share",
    "conversation.unshare",
    "conversation.shares",
  ],
  CloudBoxErrorCode: ["cloud.boxes."],
  ComputeErrorCode: ["compute."],
  CloudErrorCode: ["cloud.read", "cloud.choose"],
  CredentialErrorCode: ["credential.", "browser.loginCode"],
  CloudUsageErrorCode: ["nessaCloud.usage"],
  ConnectorErrorCode: ["connector.", "githubApp."],
  ConversationErrorCode: [
    "artifact.save",
    "artifact.read",
    "mcp.",
    "conversation.send",
    "conversation.setModel",
    "conversation.switchAgent",
    "conversation.setApprovalMode",
    "conversation.startFresh",
    "conversation.reorder",
    "conversation.remove",
    "conversation.close",
    "conversation.resetSandbox",
    ...voiceMethodsOfChats,
  ],
  CopiesErrorCode: ["copies."],
  DirectoryErrorCode: ["directory.search", "directory.teams"],
  DocErrorCode: ["doc."],
  EnterpriseErrorCode: [
    "enterprise.",
    "enterprise.leave",
    ...enterpriseInviteMethods,
    ...enterpriseAdminMethods,
  ],
  EnterpriseLeaveErrorCode: ["enterprise.leave"],
  EnterpriseJoinErrorCode: enterpriseInviteMethods,
  EnterpriseAdminErrorCode: enterpriseAdminMethods,
  FolderGrantErrorCode: ["directory.share", "directory.revoke", "directory.grants"],
  FollowErrorCode: [
    "agents.follow",
    "artifact.follow",
    "conversation.followList",
    "grants.follow",
    "issue.follow",
  ],
  GithubErrorCode: ["github."],
  GroupErrorCode: ["group."],
  GuestDialErrorCode: ["guest.key", "guest.dial", "guest.hangUp"],
  GuestErrorCode: ["guest.refresh"],
  IssueErrorCode: [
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
    "issue.children",
    "issue.readSource",
    "issue.setSource",
    "issue.sync",
    "issue.readGithub",
    "providers.closeIssue",
  ],
  LibraryErrorCode: [
    "artifact.library",
    "artifact.opened",
    "artifact.create",
    "artifact.rename",
    "artifact.move",
    "artifact.delete",
    "artifact.chats",
    "artifact.link",
    "artifact.unlink",
    "folder.",
  ],
  McpServersErrorCode: ["mcpServers."],
  ModelAccountErrorCode: ["modelAccount."],
  NessaCloudErrorCode: ["nessaCloud."],
  NessaCloudHooksErrorCode: ["nessaCloudHooks."],
  OrgErrorCode: [
    "org.keys",
    "org.attestGateway",
    "org.attestSession",
    "share.offer",
    "share.offerRevoke",
    "share.offers",
  ],
  OrgPolicyErrorCode: ["org.policy."],
  OrgLinkErrorCode: ["org.link", "org.unlink", "org.linkStatus", "org.gatewayProof"],
  PageErrorCode: ["page."],
  PairingErrorCode: ["pairing.", "phone."],
  PeerErrorCode: ["peer."],
  PersonErrorCode: ["person."],
  ProfileErrorCode: ["profile."],
  PreviewErrorCode: ["preview."],
  ProviderProbeErrorCode: ["providers.probe"],
  RecordReadErrorCode: ["conversation.recordsHead", "conversation.recordsPage"],
  ShareErrorCode: ["share."],
  ReferenceErrorCode: ["reference.open"],
  TabErrorCode: ["tab.open"],
  TerminalErrorCode: ["terminal."],
  VaultErrorCode: ["vault."],
  VisitorStatementErrorCode: ["visitor.statement"],
  VoiceErrorCode: ["voice.", ...voiceMethodsOfChats],
  WindowErrorCode: ["workspace.arrange", "workspace.closePane"],
  WorkspaceCommandRefusal: ["workspace.arrange", "workspace.closePane"],
}

export function errorEnumsByMethod(methods, defs, table = methodErrorEnums) {
  const owners = new Map()
  for (const [name, keys] of Object.entries(table)) {
    if (!Object.hasOwn(defs, name) || !Array.isArray(defs[name].enum))
      throw new Error(`Method errors name ${name}, which is not an enum of the schema`)
    if (new Set(keys).size !== keys.length)
      throw new Error(`Method errors of ${name} name a method twice`)
    for (const key of keys) {
      if (!methods.some((method) => covers(key, method)))
        throw new Error(`Method errors name ${key}, which covers no manifest method`)
      owners.set(key, [...(owners.get(key) ?? []), name])
    }
  }
  return Object.fromEntries(
    methods.map((method) => {
      const [longest] = [...owners.keys()]
        .filter((key) => covers(key, method))
        .sort((a, b) => b.length - a.length)
      return [method, owners.get(longest) ?? []]
    }),
  )
}

function covers(key, method) {
  return key.endsWith(".") ? method.startsWith(key) : method === key
}
