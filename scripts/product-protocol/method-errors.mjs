/**
 * Which error enum of the product schema each method's handler answers from,
 * until the manifest lists every method's own errors (#2634). A key ending in
 * a dot covers the methods under it and the longest key wins. A method with
 * no entry gets `UnlistedCode`.
 */
export const methodErrorEnums = {
  AccountKeyErrorCode: ["accountKey."],
  Agent37ErrorCode: ["agent37."],
  AgentRuntimeCommandErrorCode: [
    "agents.recheckRuntimes",
    "agents.setExecutablePath",
    "agents.setEnabled",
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
  CloudBoxErrorCode: ["cloud.boxes."],
  CloudErrorCode: ["cloud.read", "cloud.choose"],
  CloudUsageErrorCode: ["nessaCloud.usage"],
  ConnectorErrorCode: ["connector.", "githubApp."],
  CopiesErrorCode: ["copies."],
  DirectoryErrorCode: ["directory.search", "directory.teams"],
  DocErrorCode: ["doc."],
  GithubErrorCode: ["github."],
  GroupErrorCode: ["group."],
  GuestDialErrorCode: ["guest.key", "guest.dial", "guest.hangUp"],
  GuestErrorCode: ["guest.refresh"],
  LibraryErrorCode: [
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
  OrgLinkErrorCode: ["org.link", "org.unlink", "org.linkStatus", "org.gatewayProof"],
  PageErrorCode: ["page."],
  PairingErrorCode: ["pairing.", "phone."],
  PeerErrorCode: ["peer."],
  PersonErrorCode: ["person."],
  ProfileErrorCode: ["profile."],
  RecordReadErrorCode: ["conversation.recordsHead", "conversation.recordsPage"],
  ShareErrorCode: ["share."],
  TabErrorCode: ["tab.open"],
  VaultErrorCode: ["vault."],
}

/**
 * @param {string[]} methods
 * @param {Record<string, { enum?: string[] }>} defs
 * @param {Record<string, string[]>} [table]
 * @returns {Record<string, string | null>}
 */
export function errorEnumByMethod(methods, defs, table = methodErrorEnums) {
  /** @type {Map<string, string>} */
  const owners = new Map()
  for (const [name, keys] of Object.entries(table)) {
    if (!Object.hasOwn(defs, name) || !Array.isArray(defs[name].enum))
      throw new Error(`Method errors name ${name}, which is not an enum of the schema`)
    for (const key of keys) {
      if (owners.has(key)) throw new Error(`Method errors name ${key} twice`)
      if (!methods.some((method) => covers(key, method)))
        throw new Error(`Method errors name ${key}, which covers no manifest method`)
      owners.set(key, name)
    }
  }
  return Object.fromEntries(
    methods.map((method) => {
      const [longest] = [...owners.keys()]
        .filter((key) => covers(key, method))
        .sort((a, b) => b.length - a.length)
      return [method, longest === undefined ? null : owners.get(longest)]
    }),
  )
}

/** @param {string} key @param {string} method */
function covers(key, method) {
  return key.endsWith(".") ? method.startsWith(key) : method === key
}
