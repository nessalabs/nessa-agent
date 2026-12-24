import { readFileSync } from "node:fs"
import { clientCall } from "../product-protocol/names.mjs"

const names = JSON.parse(
  readFileSync(new URL("../../protocol/product/names.json", import.meta.url), "utf8"),
)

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
      /\bsubscriptions\s*\.\s*(?:view|events)\s*\(/,
      /\bsessions\s*(?:\(\s*\))?\s*\??\.\s*followList\s*\(/,
      /\bconversation\s*\.\s*(?:read|readEarlier)\s*\(/,
      /\bPick<\s*ConversationApi\s*,[^>]*["'`](?:read|readEarlier)["'`]/,
      /(?<!Pick)<\s*ConversationApi\b(?!\s*\[)|(?:[:=&|,]|\b(?:extends|as|satisfies))\s*ConversationApi\b(?!\s*\[)/,
      /\{[^}]*\b(?:read|readEarlier)\b[^}]*\}\s*=\s*[^;\n]*\bconversation\b/,
      /\b(?:ThreadSubscription|NessaThreadSubscriptionError|openThreadSubscription|createConversationReadTools)\b/,
      /(?:\b(?:client|nessa|gateway|connected\(\))|\))\s*\.\s*subscribe\s*\(\s*(?:conversationId|threadId|sessionId|chatId)\b/,
      /\b(?:client|nessa)\s*\.\s*subscribe\s*\(/,
      /["'`]conversation\.(?:readEarlier|subscribe|followList|subscribeEvents|observe)["'`]/,
      /\bmethod\s*:\s*["'`]conversation\.read["'`]/,
      /["'`]artifact\.changed["'`]/,
      ...groupedCalls(["conversation.read", "conversation.readEarlier"]),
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
      /\bPick<\s*ConversationApi\s*,[^>]*["'`](?:message|submit)["'`]/,
      /\bchat\s*(?:\(\s*\))?\s*\??\.\s*(?:send|addNote)\s*\(/,
      /\bPick<\s*ClientChat\s*,[^>]*["'`](?:send|addNote)["'`]/,
      /["'`]record_only["'`]/,
      /["'`]conversation\.(?:message|send|steer)["'`]/,
      ...groupedCalls(["conversation.message"]),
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
        "artifact.get",
        "artifact.versions",
        "artifact.revise",
        "artifact.comments",
        "artifact.comment",
        "artifact.reply",
        "artifact.resolve",
        "artifact.library",
      ]),
      /\bProductMethod\s*\.\s*Artifact(?:Get|Versions|Revise|Comments|Comment|Reply|Resolve|Library)\b/,
      /\bartifacts\s*\.\s*(?:get|versions|revise|comments|comment|reply|resolve|library)\s*\(/,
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
        "folder.list",
        "folder.create",
        "folder.rename",
        "folder.move",
        "folder.delete",
        "artifact.create",
        "artifact.rename",
        "artifact.move",
      ]),
      /\bProductMethod\s*\.\s*(?:Folder(?:List|Create|Rename|Move|Delete)|Artifact(?:Create|Rename|Move))\b/,
      /\blibrary\s*\??\.\s*(?:folders|createFolder|renameFolder|moveFolder|deleteFolder|createArtifact|renameArtifact|moveArtifact)\s*\(/,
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
      /\bIssueApi\b/,
      ...callsOf(["issue.read", "issue.readText", "issue.comment"]),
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
      /["'`]doc\.(?:changed|ended)["'`]/,
      ...callsOf([
        "doc.join",
        "doc.part",
        "doc.change",
        "doc.presence",
        "doc.done",
        "doc.leave",
      ]),
      /\bProductMethod\s*\.\s*Doc(?:Join|Part|Change|Presence|Done|Leave)\b/,
      /\bdocs\s*\??\.\s*(?:join|state|change|presence|follow|leave)\s*\(/,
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
    fakes: [],
    patterns: [/<Composer\s+(?:[A-Za-z{]|\/>)/],
  },
  {
    stream: "a project's issue feed",
    owners: {
      "src/desktop/": "src/desktop/issues/adapters/gateway/issue-gateway.ts",
      "src/": null,
    },
    fakes: [],
    patterns: [/\.\s*issues\s*\??\.\s*follow\s*\(/, /["'`]issue\.follow["'`]/],
  },
  {
    stream: "an artifact followed by itself",
    owners: {
      "src/desktop/": "src/desktop/workspace/adapters/gateway/artifact-changes.ts",
      "src/": null,
    },
    fakes: [],
    patterns: [/\bartifacts\s*\??\.\s*follow\s*\(/, /["'`]artifact\.follow["'`]/],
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
    stream: "the gateway's subscriptions API",
    owners: {
      "src/desktop/": "src/desktop/workspace/adapters/gateway/gateway-source.ts",
      "src/": ["src/conversation/adapters/gateway/effects.ts"],
    },
    fakes: ["src/desktop/workspace/adapters/gateway/fake-gateway.ts"],
    patterns: [
      /(?<!\bthis)\.\s*subscriptions\s*(?:\??\.\s*(?:view|list|events)\b|[;\n),]|$)/,
      /\bSubscriptionApi\b/,
      /\{[^}]*\bsubscriptions\b[^}]*\}\s*=/,
    ],
  },
  {
    stream: "the phones waiting for the owner's Allow",
    owners: {
      "src/desktop/": "src/desktop/devices/adapters/devices-gateway.ts",
      "src/": null,
    },
    fakes: ["src/desktop/workspace/adapters/gateway/fake-gateway.ts"],
    patterns: [/["'`]pairing\.waiting["'`]/, /\bpairingWaiting\s*\(/],
  },
  {
    stream: "Nessa Cloud webhooks",
    owners: {
      "src/desktop/": "src/desktop/settings/adapters/nessa-cloud-webhooks-gateway.ts",
      "src/": null,
    },
    fakes: [],
    patterns: [
      /\bnessaCloudHooks\s*\.\s*(?:list|create|setSigningSecret|revoke|deadLetters|dismissDeadLetter)\s*\(/,
      /\bNessaCloudHooksApi\b/,
      /["'`]nessaCloudHooks\.(?:list|create|setSigningSecret|revoke|deadLetters|dismissDeadLetter)["'`]/,
    ],
  },
  {
    stream: "the gateway's agent descriptions",
    owners: { "src/": "src/onboarding/adapters/agents.ts" },
    fakes: [],
    patterns: [
      /\bagents\s*\.\s*describe\s*\(/,
      /\bagentsDescribe\s*\(/,
      ...callsOf(["agents.describe"]),
    ],
  },
  {
    stream: "the GitHub issues and pull requests feed",
    owners: {
      "src/desktop/": "src/desktop/github-issues/adapters/github-feed-gateway.ts",
      "src/": null,
    },
    fakes: [],
    patterns: [
      /\bgithub\s*\.\s*(?:feed|comments|addComment|reactComment|unreactComment)\s*\(/,
      ...callsOf([
        "github.feed",
        "github.comments",
        "github.addComment",
        "github.reactComment",
        "github.unreactComment",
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
    patterns: [/\borg\s*\.\s*linkStatus\s*\(/, ...callsOf(["org.linkStatus"])],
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
      ...callsOf(["apps.installed", "apps.setMounted"]),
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
      ...callsOf(["apps.catalogue", "apps.catalogueRead"]),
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
      /\bvoice\s*\.\s*(?:status|saveKey|forgetKey|startCall|startDecisionsCall|read|renewCall|endCall)\s*\(/,
      ...callsOf([
        "voice.status",
        "voice.saveKey",
        "voice.forgetKey",
        "voice.startCall",
        "voice.read",
        "voice.renewCall",
        "voice.endCall",
      ]),
      /\bVoiceApi\b/,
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
      /\bconversation\s*\.\s*(?:explainDecision|decisionLog|decisionOverview|projectRules|changeRule|decisionHelperSettings|setDecisionHelper|decisionHelperQueue|showDecisionAnyway|forgetDecisionNote)\s*\(/,
      /["'`]rule\.changed["'`]/,
      ...callsOf([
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
      ]),
      /\bPick<\s*ConversationApi\s*,[^>]*["'`](?:explainDecision|decisionLog|decisionOverview|projectRules|changeRule|decisionHelperSettings|setDecisionHelper|decisionHelperQueue|showDecisionAnyway|forgetDecisionNote)["'`]/,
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
]

function callsOf(methods) {
  const said = methods.map((method) => method.replaceAll(".", "\\.")).join("|")
  return [new RegExp(`["'\`](?:${said})["'\`]`), ...groupedCalls(methods)]
}

function groupedCalls(methods) {
  const groups = new Map()
  for (const method of methods) {
    const name = names.methods[method]?.name
    const call = name && clientCall(name, names)
    if (!call) throw new Error(`A stream names ${method}, which no client group calls`)
    const [group, action] = call.split(".")
    groups.set(group, [...(groups.get(group) ?? []), action])
  }
  return [...groups].flatMap(([group, actions]) => {
    const any = `(?:${actions.join("|")})`
    return [
      new RegExp(`\\b${group}\\s*\\??\\.\\s*${any}\\b`),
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
