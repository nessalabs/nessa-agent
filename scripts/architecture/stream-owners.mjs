import { clientCall } from "../product-protocol/names.mjs"
import { loadProductProtocol } from "../product-protocol/load-product.mjs"

const { names } = loadProductProtocol()

export const streamOwners = [
  {
    stream: "a conversation's read and live view",
    owners: {
      "src/desktop/": "src/desktop/workspace/adapters/gateway/gateway-source.ts",
      "src/": "src/conversation/adapters/gateway/effects.ts",
    },
    fakes: [
      "src/desktop/workspace/adapters/gateway/fake-gateway.ts",
      "src/desktop/workspace/adapters/in-memory/in-memory-source.ts",
    ],
    patterns: [
      /\bsessions\s*(?:\(\s*\))?\s*\??\.\s*follow(?:View|List)?\s*\(/,
      /\{[^}]*\bfollow(?:View|List)?\b[^}]*\}\s*=\s*[^;\n]*\bsessions\b/,
      /\{[^}]*\b(?:get|getEarlier)\b[^}]*\}\s*=\s*[^;\n]*\bsessions\b/,
      /\b(?:createConversationReadTools)\b/,
      /["'`]sessions\.(?:getEarlier|follow|followView|followList|followEvents|listAll)["'`]/,
      /\bmethod\s*:\s*["'`]sessions\.get["'`]/,
      ...groupedCalls(["sessions.get", "sessions.getEarlier"]),
    ],
  },
  {
    stream: "a change of a chat's model",
    owners: { "src/": "src/chat-core/adapters/ask-for-model.ts" },
    fakes: ["src/desktop/workspace/adapters/gateway/fake-gateway.ts"],
    patterns: [
      /\bchat\s*(?:\(\s*\))?\s*\??\.\s*(?:setModel|setAgent)\s*\(/,
      ...groupedCalls(["sessions.setModel", "sessions.setAgent"]),
    ],
  },
  {
    stream: "a conversation's messages and notes",
    owners: {
      "src/desktop/": "src/desktop/workspace/adapters/gateway/gateway-source.ts",
      "src/": "src/conversation/adapters/gateway/effects.ts",
    },
    fakes: ["src/desktop/workspace/adapters/gateway/fake-gateway.ts"],
    patterns: [
      /(?<!\bextra\.)\bconversation\s*\.\s*(?:message|submit)\s*\(/,
      /\bchat\s*(?:\(\s*\))?\s*\??\.\s*(?:send|addNote)\s*\(/,
      /\bPick<\s*ClientChat\s*,[^>]*["'`](?:send|addNote)["'`]/,
      /["'`]record_only["'`]/,
      /["'`]sessions\.(?:addNote|send|steer)["'`]/,
      ...groupedCalls(["sessions.addNote"]),
    ],
  },
  {
    stream:
      "a chat's services, their logs, starting, stopping and removing one, and the servers found in its folder",
    owners: {
      "src/desktop/": "src/desktop/services/adapters/gateway/services.ts",
      "src/": null,
    },
    fakes: [],
    patterns: [
      ...callsOf([
        "services.list",
        "services.start",
        "services.stop",
        "services.remove",
        "services.getLog",
        "services.listFound",
      ]),
    ],
  },
  {
    stream: "which chats are set aside, and until when",
    owners: {
      "src/desktop/": "src/desktop/reminders/adapters/gateway-reminders.ts",
      "src/": null,
    },
    fakes: [],
    patterns: [
      ...callsOf([
        "reminders.list",
        "reminders.follow",
        "reminders.set",
        "reminders.delete",
      ]),
    ],
  },
  {
    stream: "the databases of a chat's project, their tables and rows",
    owners: {
      "src/desktop/": "src/desktop/databases/adapters/databases-gateway.ts",
      "src/": null,
    },
    fakes: [],
    patterns: [
      ...callsOf([
        "databases.list",
        "databases.listTables",
        "databases.listRows",
        "databases.setBack",
      ]),
    ],
  },
  {
    stream: "the requests in a project's files",
    owners: {
      "src/desktop/": "src/desktop/requests/adapters/requests-gateway.ts",
      "src/": null,
    },
    fakes: [],
    patterns: [...callsOf(["apiRequests.list", "apiRequests.get"])],
  },
  {
    stream: "a request to a server on this computer and the rest of its answer",
    owners: {
      "src/desktop/": "src/desktop/requests/adapters/requests-gateway.ts",
      "src/": null,
    },
    fakes: [],
    patterns: [
      ...callsOf(["localPages.request", "localPages.read"]),
      /\b(?:requestLocalPage|readLocalPage)\b\s*\(/,
    ],
  },
  {
    stream:
      "a session's artifact reads and writes, their versions and comments, and the Library's listing",
    owners: {
      "src/desktop/": "src/desktop/workspace/adapters/gateway/artifacts-gateway.ts",
      "src/": null,
    },
    fakes: ["src/desktop/workspace/adapters/gateway/fake-gateway.ts"],
    patterns: [
      ...callsOf([
        "artifacts.get",
        "artifacts.listVersions",
        "artifacts.addVersion",
        "artifacts.listComments",
        "artifacts.addComment",
        "artifacts.addReply",
        "artifacts.resolveComment",
        "artifacts.list",
      ]),
    ],
  },
  {
    stream: "the Library's folders, and where its artifacts are",
    owners: {
      "src/desktop/": "src/desktop/library/adapters/gateway/folders.ts",
      "src/": null,
    },
    fakes: ["src/desktop/library/adapters/in-memory/in-memory-folders.ts"],
    patterns: [
      ...callsOf([
        "folders.list",
        "folders.create",
        "folders.rename",
        "folders.move",
        "folders.delete",
        "artifacts.createBlank",
        "artifacts.rename",
        "artifacts.move",
      ]),
    ],
  },
  {
    stream: "an issue's reads and comments",
    owners: {
      "src/desktop/": "src/desktop/issues/adapters/gateway/issue-gateway.ts",
      "src/": null,
    },
    fakes: [],
    patterns: [
      /\bissues\s*\.\s*(?:read|readText|comment)\s*\(/,
      ...callsOf(["issues.get", "issues.getText", "issues.addComment"]),
    ],
  },
  {
    stream: "a live document's joins, changes and events",
    owners: {
      "src/desktop/": [
        "src/desktop/live-docs/adapters/gateway/doc-session.ts",
        "src/desktop/live-docs/adapters/gateway/gateway-docs.ts",
      ],
      "src/": null,
    },
    fakes: ["src/desktop/live-docs/testing/docs-room.ts"],
    patterns: [
      /["'`]docs\.(?:changed|followEnded|follow)["'`]/,
      /\bdocs\s*\??\.\s*follow\s*\(/,
      ...callsOf([
        "docs.join",
        "docs.getPart",
        "docs.change",
        "docs.setPresence",
        "docs.saveVersion",
        "docs.leave",
      ]),
    ],
  },
  {
    stream: "the one issue view",
    owners: { "src/desktop/": "src/desktop/issues/ui/issue-detail.tsx" },
    fakes: [],
    patterns: [/\buseIssueDetail\s*\(/],
  },
  {
    stream: "the one chat view",
    owners: {
      "src/desktop/": [
        "src/desktop/workspace/ui/panes/conversation.tsx",
        "src/desktop/subagents/ui/subagents-panel.tsx",
      ],
    },
    fakes: [],
    patterns: [/<(?:Transcript|ReadOnlyTranscript)\s+(?:[A-Za-z{]|\/>)/],
  },
  {
    stream: "the one chat composer",
    owners: {
      "src/desktop/": [
        "src/desktop/workspace/ui/panes/conversation.tsx",
        "src/desktop/ui/home.tsx",
      ],
    },
    fakes: ["src/desktop/fixture/dictation-preview.tsx"],
    patterns: [/<Composer\s+(?:[A-Za-z{]|\/>)/],
  },
  {
    stream: "a project's issue feed",
    owners: {
      "src/desktop/": "src/desktop/issues/adapters/gateway/issue-gateway.ts",
      "src/": null,
    },
    fakes: [],
    patterns: [/\.\s*issues\s*\??\.\s*follow\s*\(/, /["'`]issues\.follow["'`]/],
  },
  {
    stream: "an artifact followed by itself",
    owners: {
      "src/desktop/": "src/desktop/workspace/adapters/gateway/artifact-changes.ts",
      "src/": null,
    },
    fakes: [],
    patterns: [/\bartifacts\s*\??\.\s*follow\s*\(/, /["'`]artifacts\.follow["'`]/],
  },
  {
    stream: "the gateway's agent catalogue",
    owners: {
      "src/desktop/": "src/desktop/workspace/adapters/gateway/gateway-source.ts",
      "src/": "src/panel/adapters/agent-choices.ts",
    },
    fakes: ["src/desktop/workspace/adapters/gateway/fake-gateway.ts"],
    patterns: [
      /\bagents\s*\??\.\s*follow\s*\(/,
      /["'`]agents\.follow["'`]/,
      ...callsOf(["agents.list"]),
    ],
  },
  {
    stream: "the phones waiting for the owner's Allow",
    owners: {
      "src/desktop/": "src/desktop/devices/adapters/devices-gateway.ts",
      "src/": null,
    },
    fakes: ["src/desktop/workspace/adapters/gateway/fake-gateway.ts"],
    patterns: [/["'`]pairings\.waitingChanged["'`]/, /\bpairingWaiting\s*\(/],
  },
  {
    stream: "Nessa Cloud webhooks",
    owners: {
      "src/desktop/": "src/desktop/settings/adapters/nessa-cloud-webhooks-gateway.ts",
      "src/": null,
    },
    fakes: [],
    patterns: [
      ...callsOf([
        "webhooks.list",
        "webhooks.create",
        "webhooks.setSigningSecret",
        "webhooks.revoke",
        "webhooks.listDeadLetters",
        "webhooks.removeDeadLetter",
      ]),
    ],
  },
  {
    stream: "the gateway's agent descriptions",
    owners: { "src/": "src/onboarding/adapters/agents.ts" },
    fakes: [],
    patterns: [...callsOf(["agents.listDetails"])],
  },
  {
    stream: "the GitHub issues and pull requests feed",
    owners: {
      "src/desktop/": "src/desktop/github-issues/adapters/github-feed-gateway.ts",
      "src/": "src/conversation/adapters/gateway/pull-checks.ts",
    },
    fakes: [],
    patterns: [
      ...callsOf([
        "github.getFeed",
        "github.listIssues",
        "github.getDescription",
        "github.findPull",
        "github.getPull",
        "github.listPullFiles",
        "pullGuides.get",
        "github.mergePull",
        "github.createIssue",
        "github.listComments",
        "github.addComment",
        "github.addReaction",
        "github.removeReaction",
      ]),
    ],
  },
  {
    stream: "the Mac's organization link status",
    owners: {
      "src/desktop/": [
        "src/desktop/org-link/ui/org-link-context.tsx",
        "src/desktop/org-link/application/link-mac.ts",
        "src/desktop/org-link/application/offer-keeper.ts",
        "src/desktop/org-link/adapters/link-clients.ts",
        "src/desktop/shares/adapters/reached-ports.ts",
      ],
      "src/": null,
    },
    fakes: [],
    patterns: [...callsOf(["organization.getLink"])],
  },
  {
    stream: "the installed-app inventory and sidebar mount state",
    owners: {
      "src/desktop/": [
        "src/desktop/installed-apps/ui/installed-apps-context.tsx",
        "src/desktop/installed-apps/adapters/installed-apps-gateway.ts",
      ],
      "src/": null,
    },
    fakes: ["src/desktop/workspace/adapters/gateway/fake-gateway.ts"],
    patterns: [
      /\b(?:gateway|apps)\s*\.\s*(?:installed|setMounted)\s*\(/,
      ...callsOf(["plugins.list", "plugins.setPinned"]),
    ],
  },
  {
    stream: "the catalogue of plugins the person could add",
    owners: {
      "src/desktop/": [
        "src/desktop/installed-apps/ui/use-app-catalogue.ts",
        "src/desktop/installed-apps/adapters/installed-apps-gateway.ts",
      ],
      "src/": null,
    },
    fakes: ["src/desktop/workspace/adapters/gateway/fake-gateway.ts"],
    patterns: [
      /\b(?:gateway|apps)\s*\.\s*catalogue(?:Read)?\s*\(/,
      ...callsOf(["plugins.listCatalog", "plugins.getCatalogPackage"]),
    ],
  },
  {
    stream: "the gateway's voice key, call, lease and read methods",
    owners: {
      "src/desktop/": "src/desktop/voice/adapters/voice-gateway.ts",
      "src/": null,
    },
    fakes: [],
    patterns: [
      ...callsOf([
        "voice.getStatus",
        "voice.setKey",
        "voice.deleteKey",
        "voice.startCall",
        "voice.callTool",
        "voice.renewCall",
        "voice.endCall",
      ]),
    ],
  },
  {
    stream:
      "the gateway's decision explain, log, overview, rules and helper settings methods",
    owners: {
      "src/desktop/":
        "src/desktop/workspace/adapters/gateway/decision-insights-gateway.ts",
      "src/": null,
    },
    fakes: ["src/desktop/workspace/adapters/gateway/fake-gateway.ts"],
    patterns: [
      /["'`]projects\.ruleChanged["'`]/,
      ...callsOf([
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
      ]),
    ],
  },
  {
    stream: "the gateway's stored MCP servers and what their list means",
    owners: {
      "src/desktop/": [
        "src/desktop/settings/ui/use-mcp-servers.ts",
        "src/desktop/settings/ui/settings-wiring.tsx",
        "src/desktop/settings/ui/integrations-tab.tsx",
        "src/desktop/settings/model/mcp-servers.ts",
      ],
    },
    fakes: [],
    patterns: [/\bMcpServersContext\b/, /\bmcpServersReducer\b/],
  },
  {
    stream: "each agent's native hooks choice",
    owners: {
      "src/desktop/": [
        "src/desktop/settings/ui/native-hooks-rows.tsx",
        "src/desktop/settings/ui/settings-wiring.tsx",
      ],
    },
    fakes: [],
    patterns: [/\bNativeHooksContext\b/],
  },
  {
    stream: "this computer's sign-in cookie helpers",
    owners: { "src/desktop/": "src/desktop/settings/adapters/cookie-helpers-source.ts" },
    fakes: [],
    patterns: [/\bbrowserProfile\s*\(\s*\{\s*kind\s*:\s*["'`]helpers["'`]/],
  },
  {
    stream: "which browser tabs an agent is acting in",
    owners: {
      "src/desktop/": "src/desktop/browser/agent-activity.ts",
      "src/": null,
    },
    fakes: ["src/desktop/workspace/adapters/gateway/fake-gateway.ts"],
    patterns: [...callsOf(["window.followAgentTabs"])],
  },
]

function callsOf(methods) {
  const said = methods.map((method) => method.replaceAll(".", "\\.")).join("|")
  const members = methods
    .map((method) =>
      method.replace(/(?:^|\.)([a-z])/g, (_, letter) => letter.toUpperCase()),
    )
    .join("|")
  return [
    new RegExp(`["'\`](?:${said})["'\`]`),
    new RegExp(`\\bProductMethod\\s*\\.\\s*(?:${members})\\b`),
    ...groupedCalls(methods),
  ]
}

function groupedCalls(methods) {
  const groups = new Map()
  for (const method of methods) {
    const call = Object.hasOwn(names.methods, method) && clientCall(method, names)
    if (!call) throw new Error(`A stream names ${method}, which no client group calls`)
    const [group, action] = call.split(".")
    groups.set(group, [...(groups.get(group) ?? []), action])
  }
  return [...groups].flatMap(([group, actions]) => {
    const any = `(?:${actions.join("|")})`
    return [
      new RegExp(`(?<!["'\`])\\b${group}\\s*\\??\\.\\s*${any}\\b`),
      new RegExp(`\\bClientGroups\\[["'\`]${group}["'\`]\\][^>;]*["'\`]${any}["'\`]`),
    ]
  })
}

function ownersFor(owners, path) {
  const app = Object.keys(owners)
    .filter((root) => path.startsWith(root))
    .sort((a, b) => b.length - a.length)[0]
  if (app === undefined) return undefined
  const owner = owners[app]
  return owner === null ? [] : [owner].flat()
}

export function streamOwnerViolations(path, text, table = streamOwners) {
  if (!path.startsWith("src/") || /\.test\.tsx?$|(?:^|\/)testing\.tsx?$/.test(path))
    return []
  const code = text.replace(
    /^\s*import\s+(?!\()[^;"'`()]*?\bfrom\s*["'`][^"'`]+["'`];?/gms,
    "",
  )
  const violations = []
  for (const { stream, owners, fakes, patterns } of table) {
    const allowed = ownersFor(owners, path)
    if (allowed === undefined || allowed.includes(path) || fakes.includes(path)) continue
    if (!patterns.some((pattern) => pattern.test(code))) continue
    violations.push(
      allowed.length === 0
        ? `opens ${stream}, which no module of this window opens yet. Name the one module that will own it in scripts/architecture/stream-owners.mjs, so a second one is refused. See CODING_STANDARDS.md#authority-review`
        : `opens ${stream}, which ${allowed.join(" and ")} already ${allowed.length > 1 ? "own" : "owns"} for this window. Read it through what that owner publishes (or add what you need to it) instead of a second client: a second reader keeps its own snapshot, retries and access-ended handling, and they disagree. See CODING_STANDARDS.md#authority-review`,
    )
  }
  return violations
}
