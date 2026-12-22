import type { AppFeatureId } from "../../app-mode/model/app-mode"
import { aboutPage } from "./pages/about"
import { accountsPage } from "./pages/accounts"
import { advancedPage } from "./pages/advanced"
import { agentsPage } from "./pages/agents"
import { appearancePage } from "./pages/appearance"
import { browserPage } from "./pages/browser"
import { chatPage } from "./pages/chat"
import { devicesPage } from "./pages/devices"
import { enterprisePage } from "./pages/enterprise"
import { gatewaysPage } from "./pages/gateways"
import { integrationsPage } from "./pages/integrations"
import { peoplePage } from "./pages/people"
import { pluginsPage } from "./pages/plugins"
import { privacyPage } from "./pages/privacy"
import { securityPage } from "./pages/security"
import { teamsPage } from "./pages/teams"
import { terminalPage } from "./pages/terminal"
import { usagePage } from "./pages/usage"
import { webhooksPage } from "./pages/webhooks"
import { workspacePage } from "./pages/workspace"
import {
  settingsScopes,
  type SettingShape,
  type SettingsCategoryKind,
  type SettingsGate,
  type SettingsPageShape,
  type SettingsScopeId,
  type SettingsTabShape,
} from "./settings-shape"

export {
  settingsScopes,
  type SettingsCategoryKind,
  type SettingsGate,
  type SettingsScopeId,
}

export const settingsCategories = [
  appearancePage,
  workspacePage,
  chatPage,
  pluginsPage,
  terminalPage,
  browserPage,
  accountsPage,
  securityPage,
  devicesPage,
  privacyPage,
  advancedPage,
  aboutPage,
  agentsPage,
  integrationsPage,
  gatewaysPage,
  webhooksPage,
  peoplePage,
  teamsPage,
  enterprisePage,
  usagePage,
] as const satisfies readonly SettingsPageShape[]

export type GateOpen = (gate: SettingsGate) => boolean

const everyGateOpen: GateOpen = () => true

function shownTabs(category: Category, open: GateOpen): readonly SettingsTabShape[] {
  return category.tabs.filter((tab) => !("gate" in tab) || open(tab.gate))
}

export type SettingsCategory = (typeof settingsCategories)[number]
type Category = SettingsCategory
export type SettingsCategoryId = Category["id"]
export type SettingsTabId = Category["tabs"][number]["id"]

type Tab = Category["tabs"][number]
export type SettingId = Tab["settings"][number]["id"]

interface SettingsEntry extends SettingShape {
  id: SettingId
  tab: SettingsTabId
}

export const settingsEntries: readonly SettingsEntry[] = settingsCategories.flatMap(
  (category) =>
    category.tabs.flatMap((tab) =>
      tab.settings.map((entry) => ({ ...entry, tab: tab.id })),
    ),
)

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

const settings = new Map<SettingId, SettingsEntry>(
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

export function setting(id: SettingId): SettingsEntry {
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
