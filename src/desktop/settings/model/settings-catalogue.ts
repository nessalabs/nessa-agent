/**
 * Everything Settings holds, as data: a few categories in the sidebar, each
 * with the tabs across the top of its page, and the settings on each tab.
 * This table is the one owner of every name and description Settings shows
 * and of what its search can find; `ui/` beside it only lays them out.
 *
 * Every word here is on screen, so each earns its place: a page's title has
 * no line under it, and a setting has a `detail` only where its label alone
 * would leave someone unsure. A setting not built yet is not listed: alpha
 * shows nothing that only looks as if it works.
 *
 * ```text
 * category (sidebar) ──▶ tab (strip under the title) ──▶ setting (a row)
 * ```
 *
 * Tab ids are unique across the whole catalogue, so a tab alone says which
 * category it belongs to (`settings-catalogue.test.ts` holds them to that).
 */
import type { WorkspaceLayoutId } from "../../model/workspace-layout"
import type { AppFeatureId } from "../../app-mode/model/app-mode"

export const settingsCategories = [
  {
    id: "appearance",
    label: "Appearance",
    tabs: [
      { id: "theme", label: "Theme", keywords: "light colour color icons" },
      { id: "header", label: "Header", keywords: "picture image scene tint greeting" },
      { id: "motion", label: "Motion", keywords: "animation reduce movement" },
    ],
  },
  {
    id: "workspace",
    label: "Workspace",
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
    label: "Chat settings",
    tabs: [
      {
        id: "decisions",
        label: "Decisions",
        keywords: "auto-pick autopick ask questions choices recommended wait",
      },
    ],
  },
  {
    id: "terminal",
    label: "Terminal",
    feature: "terminal-settings",
    tabs: [
      {
        id: "terminal-resume",
        label: "Resume",
        keywords: "osc 7577 restart restore reopen programs claude nvim filter",
      },
    ],
  },
  {
    id: "connections",
    label: "Connections",
    // MCP servers first: Accounts reads the vault, so opening Connections on
    // it would ask for the passphrase before the person chose a page.
    tabs: [
      {
        id: "integrations",
        label: "MCP servers",
        keywords: "mcp servers tools integrations",
      },
      {
        id: "accounts",
        label: "Accounts",
        keywords: "sign in github login voice openai",
      },
      {
        id: "devices",
        label: "Linked devices",
        keywords: "pair phone fingerprint approve revoke native",
      },
      {
        id: "gateways",
        label: "Gateways",
        keywords: "remote server cloud box devbox wss connect multi gateway",
      },
    ],
  },
  {
    id: "privacy",
    label: "Privacy & Permissions",
    tabs: [
      {
        id: "access",
        label: "Access",
        keywords: "permissions approval ask shield",
      },
      { id: "native-hooks", label: "Native hooks", keywords: "claude codex startup" },
    ],
  },
  {
    // The app's mode and the features Advanced lets a person choose, the
    // home of previews of features not settled yet, and of first-run setup
    // for whoever wants to see it again.
    id: "advanced",
    label: "Advanced",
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
        id: "setup",
        label: "Setup",
        keywords: "onboarding first run welcome intro tour",
      },
    ],
  },
  {
    id: "about",
    label: "About",
    tabs: [{ id: "about", label: "About", keywords: "version acknowledgements licence" }],
  },
] as const satisfies readonly {
  id: string
  label: string
  /**
   * The app feature that shows the category (`app-mode`): off, Settings
   * lists it nowhere, not in the sidebar and not in search.
   */
  feature?: AppFeatureId
  tabs: readonly [SettingsTabShape, ...SettingsTabShape[]]
}[]

interface SettingsTabShape {
  id: string
  label: string
  /** Words a person might search for that the tab's label does not say. */
  keywords: string
}

type Category = (typeof settingsCategories)[number]
export type SettingsCategoryId = Category["id"]
export type SettingsTabId = Category["tabs"][number]["id"]

interface SettingShape {
  id: string
  tab: SettingsTabId
  label: string
  detail?: string
  /** Words a person might search for that the label and detail do not say. */
  keywords?: string
  /**
   * The workspace layouts it applies in — what it changes is drawn only
   * there. In any other its control is disabled and its row says where it
   * applies, so it never looks as if it works where it does nothing.
   */
  layouts?: readonly WorkspaceLayoutId[]
}

export const settingsEntries = [
  // Appearance › Theme
  {
    id: "theme-colour",
    tab: "theme",
    label: "Colour",
    keywords: "theme color light graphite ocean ember dusk",
  },
  { id: "icon-family", tab: "theme", label: "Icons", keywords: "symbols glyphs lucide" },
  // Appearance › Header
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
    detail: "A quiet band of it at the top of each conversation.",
    keywords: "image scene sliver pane band",
  },
  {
    id: "show-greeting",
    tab: "header",
    label: "Show greeting",
    detail: "A line of welcome above the composer.",
    keywords: "hello home",
  },
  // Appearance › Motion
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
    detail: "The light behind the window moves slowly.",
    keywords: "ambient background",
  },
  // Workspace › Layout
  {
    id: "workspace-layout",
    tab: "layout",
    label: "Layout",
    keywords: "columns sidebar",
  },
  {
    id: "show-session-list",
    tab: "layout",
    layouts: ["columns"],
    label: "Show session list",
    detail: "The column of sessions beside the sidebar.",
  },
  {
    id: "cmd-click-beside",
    tab: "layout",
    label: "⌘-click opens beside",
    detail: "Otherwise ⌘-click replaces the focused pane.",
    keywords: "command split pane",
  },
  // Workspace › Sessions
  {
    id: "running-first",
    tab: "sessions",
    layouts: ["columns"],
    label: "Keep running sessions at the top",
    keywords: "sort order",
  },
  // Workspace › Keyboard
  {
    id: "shortcuts",
    tab: "keyboard",
    label: "Shortcuts",
    keywords: "keys hotkeys",
  },
  // Chat settings › Decisions
  {
    id: "auto-pick",
    tab: "decisions",
    label: "Auto-pick recommended choice",
    detail: "Only for easy-to-undo choices.",
    keywords: "autopick answer default timeout",
  },
  {
    id: "auto-pick-after",
    tab: "decisions",
    label: "Pick after",
    keywords: "wait minutes hours",
  },
  // Terminal › Resume
  {
    id: "terminal-resume",
    tab: "terminal-resume",
    label: "Resume programs after a restart",
    detail: "Programs that support it come back in their terminal when Nessa restarts.",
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
    detail:
      "What comes back at the next restart. Closing a terminal forgets its program.",
    keywords: "saved records forget",
  },
  // Connections › Accounts
  {
    id: "github",
    tab: "accounts",
    label: "GitHub",
    detail: "Lets agents clone, push, and open pull requests as you.",
    keywords: "git repository sign in connect app",
  },
  {
    id: "voice",
    tab: "accounts",
    label: "Voice",
    detail:
      "Talk to your agents from the composer. Uses your OpenAI key, kept in Nessa's vault.",
    keywords: "voice talk speak microphone openai realtime key",
  },
  {
    id: "boat",
    tab: "accounts",
    label: "Boat",
    detail: "Cloud workspaces using your connected agent subscriptions.",
    keywords: "cloud vm compute workspace sign in chatgpt claude",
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
    detail:
      "Where a thread's VM is made when its channel names no cloud. Shown once two clouds are connected.",
    keywords: "cloud vm boat agent37 default provider workspace choose",
  },
  {
    id: "vault-passphrase",
    tab: "accounts",
    label: "Vault passphrase",
    detail: "Protect saved credentials on this gateway.",
    keywords: "change password security encryption unlock",
  },
  {
    id: "vault-touch-id",
    tab: "accounts",
    label: "Unlock with Touch ID",
    detail: "Turn on when you next unlock.",
    keywords: "fingerprint biometric touch id unlock password passphrase keychain",
  },
  // Connections › MCP servers
  {
    id: "mcp-servers",
    tab: "integrations",
    label: "MCP servers",
    keywords: "tools model context protocol",
  },
  // Connections › Linked devices
  {
    id: "linked-devices",
    tab: "devices",
    label: "Linked devices",
    keywords: "pair pairing phone fingerprint approve revoke native listener",
  },
  // Connections › Gateways
  {
    id: "gateways",
    tab: "gateways",
    label: "Gateways",
    detail: "Connect additional remote or cloud nessa-server gateways over wss://.",
    keywords: "remote server cloud box devbox wss connect multi gateway",
  },
  // Privacy & Permissions › Access
  {
    id: "remembered-rules",
    tab: "access",
    label: "Remembered rules",
    detail:
      "A tool you always allow or always deny in one project. Revoke one to be asked again.",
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
    detail: "Make a new app. It installs once you choose Install.",
    keywords: "app create new starter install",
  },
  {
    id: "trusted-apps",
    tab: "access",
    label: "Apps you always allow",
    detail:
      "Apps you answered Always allow send messages as you without asking. Revoke one to be asked again.",
    keywords: "app mcp always allow trust revoke message",
  },
  {
    id: "review-notices",
    tab: "access",
    label: "Review notifications",
    detail:
      "Allow notifications to hear about a review while you are away from this window.",
    keywords: "notify notification desktop phone permission review waiting",
  },
  // Privacy & Permissions › Native hooks
  {
    id: "claude-native-hooks",
    tab: "native-hooks",
    label: "Claude Code hooks",
    // Said once under the group (`native-hooks-rows.tsx`), not on each row.
    keywords:
      "native hooks claude approve deny change tool call startup .claude settings allow rules trust",
  },
  {
    id: "codex-native-hooks",
    tab: "native-hooks",
    label: "Codex hooks",
    keywords: "native hooks codex approve deny change tool call startup trust",
  },
  // Advanced › Mode
  {
    id: "advanced-mode",
    tab: "mode",
    label: "Advanced mode",
    detail: "Choose which features the app shows. Off, it stays simple.",
    keywords: "simple features show hide",
  },
  // Advanced › Experimental
  {
    id: "subagents-preview",
    tab: "experimental",
    label: "Subagents",
    detail: "A panel of the agents a conversation put to work.",
    keywords: "delegation children agents panel",
  },
  // Advanced › Experimental
  {
    id: "side-rail",
    tab: "experimental",
    label: "Side rail",
    detail: "A strip at the window's edge for places beside Agents.",
    keywords: "rail plugins places apps strip",
  },
  // Advanced › Setup
  {
    id: "replay-onboarding",
    tab: "setup",
    label: "Replay onboarding",
    detail:
      "Shows first-run setup again. Your agent and settings stay as they are unless you finish it.",
    keywords: "onboarding setup welcome first run again restart intro",
  },
  { id: "version", tab: "about", label: "Version", keywords: "build release" },
] as const satisfies readonly SettingShape[]

type Setting = (typeof settingsEntries)[number]
export type SettingId = Setting["id"]

/** A tab as the catalogue describes it, with the category that holds it. */
export interface SettingsTab {
  id: SettingsTabId
  label: string
  category: SettingsCategoryId
}

const tabs = new Map<SettingsTabId, SettingsTab>(
  settingsCategories.flatMap((category) =>
    category.tabs.map(
      (tab) => [tab.id, { id: tab.id, label: tab.label, category: category.id }] as const,
    ),
  ),
)

const settings = new Map<SettingId, SettingShape>(
  settingsEntries.map((entry) => [entry.id, entry]),
)

/**
 * The lookups below take ids typed from this table itself, so a miss is a
 * table that contradicts its own types; they throw rather than invent an entry.
 */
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

/** Whether `value` names one of Settings' tabs: what an opening may ask for. */
export function isSettingsTab(value: unknown): value is SettingsTabId {
  return typeof value === "string" && tabs.has(value as SettingsTabId)
}

export function settingsTab(id: SettingsTabId): SettingsTab {
  return found(tabs.get(id), `tab ${id}`)
}

/** The tabs of a category, in the order they sit across the top of its page. */
export function tabsOf(category: SettingsCategoryId): readonly SettingsTab[] {
  return settingsCategory(category).tabs.map((tab) => settingsTab(tab.id))
}

/**
 * Whether a category's page shows its tabs across the top: only when it has
 * more than one. A strip of one tab is a name with nothing to choose; the
 * page's title already says what is there.
 * Search names the tab in its trail by the same rule.
 */
export function showsTabs(category: SettingsCategoryId): boolean {
  return settingsCategory(category).tabs.length > 1
}

/**
 * Whether a setting has its tab's own name (Connections › Agents › Agents):
 * its group then needs no title on screen — the tab above already says it —
 * though the title still names the group for assistive technology.
 */
export function namesItsTab(id: SettingId): boolean {
  const entry = setting(id)
  return entry.label === settingsTab(entry.tab).label
}

/** The app feature a category is shown by, if any; without one it always shows. */
export function categoryFeature(id: SettingsCategoryId): AppFeatureId | undefined {
  const category = settingsCategory(id)
  return "feature" in category ? category.feature : undefined
}

/** Where a category's page opens before a tab has been chosen. */
export function firstTabOf(category: SettingsCategoryId): SettingsTabId {
  return settingsCategory(category).tabs[0].id
}

/** A setting's name and description, as every row that shows it reads them. */
export function setting(id: SettingId): SettingShape {
  return found(settings.get(id), `setting ${id}`)
}

/** One place a search can take a person: a category, a tab, or one setting on a tab. */
export interface SettingsMatch {
  category: SettingsCategoryId
  tab: SettingsTabId
  /** Absent when the match is the tab or category itself. */
  setting?: SettingId
  label: string
  /** Where it lives, e.g. `Appearance › Theme`. */
  trail: string
}

/** The identity of one search result: the list's key and the mark on the one last taken. */
export const settingsResultKey = (match: SettingsMatch) =>
  `${match.tab}:${match.setting ?? match.label}`

function words(query: string): string[] {
  return query.toLowerCase().trim().split(/\s+/).filter(Boolean)
}

/**
 * How well `label` answers the query, lower is better, or `undefined` when
 * some word of the query is in neither the label nor the extra text. A label
 * that starts with the query outranks one with a word that does, which
 * outranks a match in the label anywhere, which outranks the extra text.
 */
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

/**
 * Finds the categories, tabs, and settings a query names, best first and in
 * catalogue order within a rank. Categories and tabs answer to their own
 * label and keywords; a setting to its label, description, and keywords — not
 * to the name of the category it sits in, which would make every setting
 * there a result.
 */
export function searchSettings(
  query: string,
  /** Whether a category shows (`categoryFeature`); a hidden one is never a result. */
  shows: (category: SettingsCategoryId) => boolean = () => true,
): SettingsMatch[] {
  const terms = words(query)
  if (terms.length === 0) return []
  const found: { match: SettingsMatch; rank: number; order: number }[] = []
  const add = (match: SettingsMatch, score: number | undefined) => {
    if (score !== undefined) found.push({ match, rank: score, order: found.length })
  }
  for (const category of settingsCategories) {
    if (!shows(category.id)) continue
    const first = category.tabs[0]
    add(
      { category: category.id, tab: first.id, label: category.label, trail: "" },
      rank(terms, category.label, ""),
    )
    for (const tab of category.tabs) {
      // The first tab named like its category is the category's own result.
      if (tab === first && tab.label === category.label) continue
      add(
        { category: category.id, tab: tab.id, label: tab.label, trail: category.label },
        rank(terms, tab.label, tab.keywords),
      )
    }
  }
  for (const [id, entry] of settings) {
    const tab = settingsTab(entry.tab)
    const category = settingsCategory(tab.category)
    if (!shows(category.id)) continue
    add(
      {
        category: category.id,
        tab: tab.id,
        setting: id,
        label: entry.label,
        trail: showsTabs(category.id)
          ? `${category.label} › ${tab.label}`
          : category.label,
      },
      rank(terms, entry.label, `${entry.detail ?? ""} ${entry.keywords ?? ""}`),
    )
  }
  return found
    .sort((a, b) => a.rank - b.rank || a.order - b.order)
    .map((entry) => entry.match)
}
