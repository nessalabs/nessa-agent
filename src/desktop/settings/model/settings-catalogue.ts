import type { WorkspaceLayoutId } from "../../model/workspace-layout"
import type { AppFeatureId } from "../../app-mode/model/app-mode"

export type SettingsCategoryKind = "device" | "workspace"

export const settingsScopes = [
  { id: "general", label: "General" },
  { id: "agents", label: "Agents" },
  { id: "teams", label: "Teams" },
] as const satisfies readonly {
  id: string
  label: string
  feature?: AppFeatureId
}[]

export type SettingsScopeId = (typeof settingsScopes)[number]["id"]

export const settingsCategories = [
  {
    id: "appearance",
    label: "Appearance",
    scope: "general",
    kind: "device",
    tabs: [
      { id: "theme", label: "Theme", keywords: "light colour color icons" },
      { id: "header", label: "Header", keywords: "picture image scene tint greeting" },
      { id: "motion", label: "Motion", keywords: "animation reduce movement" },
      { id: "new-tab", label: "New tab", keywords: "recent sites history browser" },
    ],
  },
  {
    id: "workspace",
    label: "Workspace",
    scope: "general",
    kind: "device",
    tabs: [
      { id: "layout", label: "Layout", keywords: "columns sidebar panes split" },
      { id: "sessions", label: "Sessions", keywords: "history archive conversations" },
      { id: "keyboard", label: "Keyboard", keywords: "shortcuts keys hotkeys" },
      {
        id: "installed-apps",
        label: "Apps",
        keywords: "app apps install static create review open stop uninstall remove",
      },
    ],
  },
  {
    id: "chat",
    label: "Chat",
    scope: "general",
    kind: "workspace",
    tabs: [
      {
        id: "decisions",
        label: "Decisions",
        keywords: "ask questions choices recommended wait",
      },
      {
        id: "replies",
        label: "Replies",
        keywords: "reply style plain coordinator custom tone how agents talk",
      },
    ],
  },
  {
    id: "plugins",
    label: "Plugins",
    scope: "general",
    kind: "workspace",
    tabs: [
      {
        id: "plugins",
        label: "Plugins",
        keywords:
          "plugin plugins extensions installed apps mcp servers hooks cookie helpers add",
      },
    ],
  },
  {
    id: "terminal",
    label: "Terminal",
    scope: "general",
    kind: "device",
    feature: "terminal-settings",
    tabs: [
      {
        id: "terminal-resume",
        label: "Resume",
        keywords: "osc 7577 restart restore reopen programs agent nvim filter",
      },
    ],
  },
  {
    id: "browser",
    label: "Browser",
    scope: "general",
    kind: "device",
    tabs: [
      {
        id: "browser",
        label: "Browser",
        keywords: "search engine sign-in cookies download",
      },
    ],
  },
  {
    id: "accounts",
    label: "Accounts",
    scope: "general",
    kind: "workspace",
    group: "Account",
    tabs: [
      {
        id: "accounts",
        label: "Accounts",
        keywords: "sign in github login nessa cloud boat agent37 modal lambda gpu",
      },
    ],
  },
  {
    id: "security",
    label: "Security",
    scope: "general",
    kind: "device",
    group: "Account",
    tabs: [
      {
        id: "security",
        label: "Security",
        keywords: "vault passphrase password touch id biometric lock unlock",
      },
    ],
  },
  {
    id: "devices",
    label: "Devices",
    scope: "general",
    kind: "device",
    group: "Account",
    tabs: [
      {
        id: "devices",
        label: "Linked devices",
        keywords: "pair phone fingerprint approve revoke native",
      },
    ],
  },
  {
    id: "privacy",
    label: "Privacy & Permissions",
    scope: "general",
    kind: "device",
    group: "Account",
    tabs: [
      {
        id: "access",
        label: "Access",
        keywords: "permissions approval ask shield",
      },
      {
        id: "native-hooks",
        label: "Native hooks",
        keywords: "hooks approve deny change tool call startup trust",
      },
    ],
  },
  {
    id: "advanced",
    label: "Advanced",
    scope: "general",
    kind: "device",
    group: "App",
    tabs: [
      {
        id: "mode",
        label: "Mode",
        keywords: "simple advanced mode features show hide composer model",
      },
      {
        id: "experimental",
        label: "Experimental",
        keywords: "labs preview previews experiments features try",
      },
      {
        id: "mock-agents",
        label: "Mock agents",
        keywords: "mock mocks fake test scripted launch source program restart",
        gate: "mock-agents",
      },
      {
        id: "setup",
        label: "Setup",
        keywords: "onboarding first run welcome intro tour",
      },
    ],
  },
  {
    id: "about",
    label: "About",
    scope: "general",
    kind: "device",
    group: "App",
    tabs: [{ id: "about", label: "About", keywords: "version acknowledgements licence" }],
  },
  {
    id: "agents",
    label: "Installed agents",
    scope: "agents",
    kind: "workspace",
    tabs: [
      {
        id: "agents",
        label: "Agents",
        keywords: "cli program path version update install check runtime",
      },
    ],
  },
  {
    id: "integrations",
    label: "MCP servers",
    scope: "agents",
    kind: "workspace",
    group: "Tools",
    tabs: [
      {
        id: "integrations",
        label: "MCP servers",
        keywords: "mcp servers tools integrations",
      },
    ],
  },
  {
    id: "gateways",
    label: "Gateways",
    scope: "agents",
    kind: "workspace",
    group: "Tools",
    tabs: [
      {
        id: "gateways",
        label: "Gateways",
        keywords: "remote server cloud box devbox wss connect multi gateway ssh",
      },
    ],
  },
  {
    id: "webhooks",
    label: "Webhooks",
    scope: "agents",
    kind: "workspace",
    group: "Tools",
    tabs: [
      {
        id: "webhooks",
        label: "Webhooks",
        keywords: "webhook incoming events github linear stripe sentry hmac encrypted",
      },
    ],
  },
  {
    id: "people",
    label: "People",
    scope: "teams",
    kind: "workspace",
    group: "Organization",
    tabs: [
      {
        id: "people",
        label: "People",
        keywords: "people members invite teammate admin directory",
      },
    ],
  },
  {
    id: "teams",
    label: "Teams",
    scope: "teams",
    kind: "workspace",
    group: "Organization",
    tabs: [
      {
        id: "teams",
        label: "All teams",
        keywords: "team teams group groups people members owner owns organization",
      },
    ],
  },
  {
    id: "enterprise",
    label: "Enterprise",
    scope: "teams",
    kind: "workspace",
    group: "Organization",
    tabs: [
      {
        id: "enterprise",
        label: "Enterprise",
        keywords: "enterprise organizations organization company companies",
      },
    ],
  },
  {
    id: "usage",
    label: "Usage & limits",
    scope: "teams",
    kind: "workspace",
    group: "Spend",
    gate: "usage",
    tabs: [
      {
        id: "usage",
        label: "Usage & limits",
        keywords: "usage cost spend spent limit limits budget dollars tasks chats",
        gate: "usage",
      },
    ],
  },
] as const satisfies readonly {
  id: string
  label: string
  scope: SettingsScopeId
  kind: SettingsCategoryKind
  group?: string
  feature?: AppFeatureId
  gate?: SettingsGate
  tabs: readonly [SettingsTabShape, ...SettingsTabShape[]]
}[]

interface SettingsTabShape {
  id: string
  label: string
  keywords: string
  gate?: SettingsGate
}

export type SettingsGate = "usage" | "mock-agents"
export type GateOpen = (gate: SettingsGate) => boolean

const everyGateOpen: GateOpen = () => true

function shownTabs(category: Category, open: GateOpen): readonly SettingsTabShape[] {
  return category.tabs.filter((tab) => !("gate" in tab) || open(tab.gate))
}

export type SettingsCategory = (typeof settingsCategories)[number]
type Category = SettingsCategory
export type SettingsCategoryId = Category["id"]
export type SettingsTabId = Category["tabs"][number]["id"]

interface SettingShape {
  id: string
  tab: SettingsTabId
  label: string
  detail?: string
  keywords?: string
  layouts?: readonly WorkspaceLayoutId[]
  localOnly?: boolean
}

export const settingsEntries = [
  {
    id: "theme-colour",
    tab: "theme",
    label: "Theme",
    keywords: "theme colour color light graphite ocean ember dusk",
  },
  { id: "icon-family", tab: "theme", label: "Icons", keywords: "symbols glyphs lucide" },
  {
    id: "tint-from-picture",
    tab: "header",
    label: "Tint app from header picture",
    keywords: "colour color image palette",
  },
  {
    id: "picture-in-conversations",
    tab: "header",
    label: "Show picture in conversations",
    keywords: "image scene sliver pane band",
  },
  {
    id: "show-greeting",
    tab: "header",
    label: "Show greeting",
    keywords: "hello home welcome composer",
  },
  {
    id: "new-tab-recents",
    tab: "new-tab",
    label: "Show recent sites",
    keywords: "history browser visited",
  },
  {
    id: "animations",
    tab: "motion",
    label: "Animations",
    keywords: "reduce motion transitions",
  },
  {
    id: "drifting-light",
    tab: "motion",
    label: "Drifting light",
    detail: "Subtle ambient background motion.",
    keywords: "ambient background",
  },
  {
    id: "workspace-layout",
    tab: "layout",
    label: "Layout",
    keywords: "columns sidebar issues board",
  },
  {
    id: "show-session-list",
    tab: "layout",
    layouts: ["columns"],
    label: "Show session list",
    keywords: "column sidebar sessions",
  },
  {
    id: "cmd-click-beside",
    tab: "layout",
    label: "⌘-click opens beside",
    detail: "Off replaces the focused pane.",
    keywords: "command split pane",
  },
  {
    id: "running-first",
    tab: "sessions",
    layouts: ["columns"],
    label: "Keep running sessions at the top",
    keywords: "sort order",
  },
  {
    id: "shortcuts",
    tab: "keyboard",
    label: "Shortcuts",
    keywords: "keys hotkeys",
  },
  {
    id: "auto-pick",
    tab: "decisions",
    label: "Easy-to-undo choices",
    detail: "Who settles them when you have not. Projects can set their own.",
    keywords: "autopick auto-pick recommended answer default timeout helper",
  },
  {
    id: "auto-pick-after",
    tab: "decisions",
    label: "Pick after",
    keywords: "wait minutes hours",
  },
  {
    id: "reply-style",
    tab: "replies",
    label: "Reply style",
    detail: "How agents talk in new chats.",
    keywords: "replies plain coordinator custom tone style",
  },
  {
    id: "terminal-resume",
    tab: "terminal-resume",
    label: "Resume programs after a restart",
    keywords: "osc 7577 restore reopen restart",
  },
  {
    id: "terminal-resume-programs",
    tab: "terminal-resume",
    label: "Programs",
    keywords: "allow never rules filter name path folder flags arguments",
  },
  {
    id: "terminal-resume-kept",
    tab: "terminal-resume",
    label: "Kept programs",
    detail: "Closing a terminal forgets its saved program.",
    keywords: "saved records forget",
  },
  {
    id: "nessa-cloud",
    tab: "accounts",
    label: "Nessa Cloud",
    detail: "Webhooks and device relay.",
    keywords:
      "nessa cloud account sign in google apple github email passkey webhooks relay",
  },
  {
    id: "github",
    tab: "accounts",
    label: "GitHub",
    detail: "Clone, push, and open PRs.",
    keywords: "git repository sign in connect app pull requests",
  },
  {
    id: "voice",
    tab: "accounts",
    label: "Voice",
    detail: "Talk to agents using your OpenAI key.",
    keywords: "voice talk speak microphone openai realtime key vault",
    localOnly: true,
  },
  {
    id: "boat",
    tab: "accounts",
    label: "Boat",
    detail: "Cloud workspaces using your connected agent subscriptions.",
    keywords: "cloud vm compute workspace sign in chatgpt subscription",
  },
  {
    id: "agent37",
    tab: "accounts",
    label: "Agent37",
    detail: "Cloud workspaces on your own Agent37 account.",
    keywords: "cloud vm compute workspace key agent37 instance",
  },
  {
    id: "cloud-choice",
    tab: "accounts",
    label: "Default cloud",
    detail: "Used when a channel doesn’t specify a cloud.",
    keywords: "cloud vm boat agent37 default provider workspace choose",
  },
  {
    id: "modal",
    tab: "accounts",
    label: "Modal",
    detail: "GPU machines on your own Modal account.",
    keywords: "gpu cluster rent machine compute token key",
  },
  {
    id: "lambda",
    tab: "accounts",
    label: "Lambda",
    detail: "GPU machines on your own Lambda account.",
    keywords: "gpu cluster rent machine compute api key lambda labs",
  },
  {
    id: "vault-passphrase",
    tab: "security",
    label: "Vault passphrase",
    keywords: "change password security encryption unlock credentials",
  },
  {
    id: "vault-touch-id",
    tab: "security",
    label: "Unlock with Touch ID",
    detail: "Enable on next unlock.",
    keywords: "fingerprint biometric touch id unlock password passphrase keychain",
  },
  {
    id: "mcp-servers",
    tab: "integrations",
    label: "MCP servers",
    keywords: "tools model context protocol",
  },
  {
    id: "linked-devices",
    tab: "devices",
    label: "Linked devices",
    keywords: "pair pairing phone fingerprint approve revoke native listener",
  },
  {
    id: "gateways",
    tab: "gateways",
    label: "Gateways",
    detail: "Connect remote or cloud gateways.",
    keywords: "remote server cloud box devbox wss connect multi gateway",
  },
  {
    id: "webhooks",
    tab: "webhooks",
    label: "Webhooks",
    detail: "Receive incoming webhook events in conversations.",
    keywords: "webhook incoming events github linear stripe sentry hmac encrypted",
  },
  {
    id: "teams",
    tab: "teams",
    label: "Teams",
    keywords: "team group people members owner organization",
  },
  {
    id: "enterprise",
    tab: "enterprise",
    label: "Enterprise",
    keywords: "enterprise organizations company",
  },
  {
    id: "usage",
    tab: "usage",
    label: "Usage & limits",
    keywords: "usage cost spend limit budget dollars",
  },
  {
    id: "remembered-rules",
    tab: "access",
    label: "Remembered rules",
    detail: "Tools you always allow or deny per project.",
    keywords: "allow deny permission rule revoke project",
  },
  {
    id: "installed-apps",
    tab: "installed-apps",
    label: "Installed apps",
    detail: "Open, stop or uninstall your apps.",
    keywords: "app apps installed open stop uninstall remove window",
  },
  {
    id: "create-app",
    tab: "installed-apps",
    label: "Create an app",
    detail: "Create and install a new app.",
    keywords: "app create new starter install",
  },
  {
    id: "trusted-apps",
    tab: "access",
    label: "Apps you always allow",
    detail: "Apps allowed to send messages without asking.",
    keywords: "app mcp always allow trust revoke message",
  },
  {
    id: "review-notices",
    tab: "access",
    label: "Review notifications",
    detail: "Notify when a review is waiting.",
    keywords: "notify notification desktop phone permission review waiting",
  },
  {
    id: "advanced-mode",
    tab: "mode",
    label: "Advanced mode",
    detail: "Choose which features to show.",
    keywords: "simple features show hide",
  },
  {
    id: "subagents-preview",
    tab: "experimental",
    label: "Subagents",
    detail: "Show delegated subagents panel.",
    keywords: "delegation children agents panel",
  },
  {
    id: "replay-onboarding",
    tab: "setup",
    label: "Replay onboarding",
    detail: "Run first-time setup again.",
    keywords: "onboarding setup welcome first run again restart intro",
  },
  {
    id: "search-with",
    tab: "browser",
    label: "Search with",
    keywords: "google bing duckduckgo search engine",
  },
  {
    id: "browser-sign-out",
    tab: "browser",
    label: "Sign out of all",
    keywords: "sign out sites cookies",
  },
  { id: "version", tab: "about", label: "Version", keywords: "build release" },
] as const satisfies readonly SettingShape[]

type Setting = (typeof settingsEntries)[number]
export type SettingId = Setting["id"]

export interface SettingsTab {
  id: SettingsTabId
  label: string
  category: SettingsCategoryId
  gate?: SettingsGate
}

const tabs = new Map<SettingsTabId, SettingsTab>(
  settingsCategories.flatMap((category) =>
    category.tabs.map(
      (tab) =>
        [
          tab.id,
          {
            id: tab.id,
            label: tab.label,
            category: category.id,
            ...("gate" in tab ? { gate: tab.gate } : {}),
          },
        ] as const,
    ),
  ),
)

const settings = new Map<SettingId, SettingShape>(
  settingsEntries.map((entry) => [entry.id, entry]),
)

function found<T>(value: T | undefined, what: string): T {
  if (value === undefined) throw new Error(`Settings has no ${what}`)
  return value
}

export function settingsCategory(id: SettingsCategoryId): Category {
  return found(
    settingsCategories.find((category) => category.id === id),
    `category ${id}`,
  )
}

export function settingsScope(id: SettingsScopeId) {
  return found(
    settingsScopes.find((scope) => scope.id === id),
    `scope ${id}`,
  )
}

export function scopeOfCategory(id: SettingsCategoryId): SettingsScopeId {
  return settingsCategory(id).scope
}

export function settingsCategoryKind(id: SettingsCategoryId): SettingsCategoryKind {
  return settingsCategory(id).kind
}

export function settingsKindLabel(
  kind: SettingsCategoryKind,
  workspaceName: string,
): string {
  if (kind === "device") return "This device"
  const trimmed = workspaceName.trim()
  return trimmed ? `Workspace · ${trimmed}` : "Workspace"
}

export function settingsPageTitle(
  id: SettingsCategoryId,
  workspaceName?: string,
): string {
  const category = settingsCategory(id)
  if (category.kind !== "workspace") return category.label
  const trimmed = workspaceName?.trim()
  return trimmed ? `${category.label} in ${trimmed}` : category.label
}

export function scopeFeature(id: SettingsScopeId): AppFeatureId | undefined {
  const scope: {
    readonly id: string
    readonly label: string
    readonly feature?: AppFeatureId
  } = settingsScope(id)
  return scope.feature
}

export function categoryGate(id: SettingsCategoryId): SettingsGate | undefined {
  const category = settingsCategory(id)
  return "gate" in category ? category.gate : undefined
}

export function categoryGroup(id: SettingsCategoryId): string | undefined {
  const category = settingsCategory(id)
  return "group" in category ? category.group : undefined
}

export function isSettingsTab(value: unknown): value is SettingsTabId {
  return typeof value === "string" && tabs.has(value as SettingsTabId)
}

export function settingsTab(id: SettingsTabId): SettingsTab {
  return found(tabs.get(id), `tab ${id}`)
}

export function tabsOf(
  category: SettingsCategoryId,
  open: GateOpen = everyGateOpen,
): readonly SettingsTab[] {
  return shownTabs(settingsCategory(category), open).map((tab) =>
    settingsTab(tab.id as SettingsTabId),
  )
}

export function showsTabs(
  _category: SettingsCategoryId,
  _open: GateOpen = everyGateOpen,
): boolean {
  return false
}

export function namesItsTab(id: SettingId): boolean {
  const entry = setting(id)
  return entry.label === settingsCategory(settingsTab(entry.tab).category).label
}

export function categoryFeature(id: SettingsCategoryId): AppFeatureId | undefined {
  const category = settingsCategory(id)
  return "feature" in category ? category.feature : undefined
}

export function firstTabOf(category: SettingsCategoryId): SettingsTabId {
  return settingsCategory(category).tabs[0].id
}

export function setting(id: SettingId): SettingShape {
  return found(settings.get(id), `setting ${id}`)
}

export interface SettingsMatch {
  scope: SettingsScopeId
  category: SettingsCategoryId
  tab: SettingsTabId
  setting?: SettingId
  label: string
  trail: string
}

export const settingsResultKey = (match: SettingsMatch) =>
  `${match.tab}:${match.setting ?? match.label}`

function words(query: string): string[] {
  return query.toLowerCase().trim().split(/\s+/).filter(Boolean)
}

function rank(
  terms: readonly string[],
  label: string,
  extra: string,
): number | undefined {
  const name = label.toLowerCase()
  const haystack = `${name} ${extra.toLowerCase()}`
  if (!terms.every((term) => haystack.includes(term))) return undefined
  const phrase = terms.join(" ")
  if (name.startsWith(phrase)) return 0
  if (terms.every((term) => new RegExp(`(^|[^a-z0-9])${escape(term)}`).test(name)))
    return 1
  if (terms.every((term) => name.includes(term))) return 2
  return 3
}

function escape(term: string): string {
  return term.replace(/[.*+?^${}()|[\]\\]/g, "\\$&")
}

export function searchSettings(
  query: string,
  shows: (category: SettingsCategoryId) => boolean = () => true,
  open: GateOpen = everyGateOpen,
  isLocalWorkspace = true,
): SettingsMatch[] {
  const terms = words(query)
  if (terms.length === 0) return []
  const found: { match: SettingsMatch; rank: number; order: number }[] = []
  const add = (match: SettingsMatch, score: number | undefined) => {
    if (score !== undefined) found.push({ match, rank: score, order: found.length })
  }
  for (const category of settingsCategories) {
    if (!shows(category.id)) continue
    if ("gate" in category && !open(category.gate)) continue
    const visibleTabs = shownTabs(category, open)
    const first = category.tabs[0]
    const mergedExtra: string[] = []
    if (first.label === category.label) mergedExtra.push(first.keywords)
    if (visibleTabs.length === 1) {
      for (const entry of settings.values()) {
        if (entry.localOnly && !isLocalWorkspace) continue
        if (entry.tab === first.id && entry.label === category.label) {
          if (entry.detail) mergedExtra.push(entry.detail)
          if (entry.keywords) mergedExtra.push(entry.keywords)
        }
      }
    }
    add(
      {
        scope: category.scope,
        category: category.id,
        tab: first.id,
        label: category.label,
        trail: "",
      },
      rank(terms, category.label, mergedExtra.join(" ")),
    )
    for (const tab of visibleTabs) {
      if (tab === first && tab.label === category.label) continue
      add(
        {
          scope: category.scope,
          category: category.id,
          tab: tab.id as SettingsTabId,
          label: tab.label,
          trail: category.label,
        },
        rank(terms, tab.label, tab.keywords),
      )
    }
  }
  for (const [id, entry] of settings) {
    if (entry.localOnly && !isLocalWorkspace) continue
    const tab = settingsTab(entry.tab)
    const category = settingsCategory(tab.category)
    if (!shows(category.id)) continue
    if ("gate" in category && !open(category.gate)) continue
    const visibleTabs = shownTabs(category, open)
    if (!visibleTabs.some((shown) => shown.id === tab.id)) continue
    if (entry.label === category.label && visibleTabs.length === 1) continue
    add(
      {
        scope: category.scope,
        category: category.id,
        tab: tab.id,
        setting: id,
        label: entry.label,
        trail: category.label,
      },
      rank(terms, entry.label, `${entry.detail ?? ""} ${entry.keywords ?? ""}`),
    )
  }
  return found
    .sort((a, b) => a.rank - b.rank || a.order - b.order)
    .map((entry) => entry.match)
}
