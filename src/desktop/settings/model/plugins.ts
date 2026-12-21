import {
  authorizationLabel,
  commandLine,
  rowDetail,
  sentences,
  serverLabel,
  serverPlace,
  sharedRowDetail,
  type ListStanding,
  type ListedRow,
  type ServerGroup,
  type ServerPlace,
} from "./mcp-servers"
import type { SettingsTabId } from "./settings-catalogue"

export type PluginKind = "app" | "mcpServer" | "hooks" | "cookieHelper"

export const pluginKinds: readonly PluginKind[] = [
  "app",
  "mcpServer",
  "hooks",
  "cookieHelper",
]

export const pluginKindWords: Readonly<
  Record<PluginKind, { readonly one: string; readonly many: string }>
> = {
  app: { one: "App", many: "Apps" },
  mcpServer: { one: "MCP server", many: "MCP servers" },
  hooks: { one: "Hooks", many: "Hooks" },
  cookieHelper: { one: "Cookie helper", many: "Cookie helpers" },
}

export const pluginOwners: Readonly<Record<PluginKind, SettingsTabId>> = {
  app: "installed-apps",
  mcpServer: "integrations",
  hooks: "native-hooks",
  cookieHelper: "browser",
}

export type Reading<T> =
  | { readonly kind: "absent" }
  | { readonly kind: "reading" }
  | { readonly kind: "unread" }
  | { readonly kind: "read"; readonly items: readonly T[] }

export interface InstalledAppFacts {
  readonly appId: string
  readonly name: string
  readonly version: string
  readonly source?: string
  readonly live: boolean
}

export type McpServersReading = { readonly kind: "absent" } | ListStanding

export interface HooksFacts {
  readonly agent: string
  readonly name: string
  readonly state: string
}

export interface CookieHelperFacts {
  readonly index: number
  readonly hosts: readonly string[]
  readonly state: string
  readonly ready: boolean
}

export interface PluginSources {
  readonly app: Reading<InstalledAppFacts>
  readonly mcpServer: McpServersReading
  readonly hooks: Reading<HooksFacts>
  readonly cookieHelper: Reading<CookieHelperFacts>
}

export interface PluginPart {
  readonly name: string
  readonly detail: string
  readonly place?: ServerPlace
}

export interface PluginParts {
  readonly kind: PluginKind
  readonly items: readonly PluginPart[]
}

export interface PluginCard {
  readonly id: string
  readonly kind: PluginKind
  readonly name: string
  readonly state: string
  readonly attention: boolean
  readonly author: string
  readonly owner: SettingsTabId
  readonly place?: ServerPlace
  readonly parts: readonly PluginParts[]
}

export interface PluginsListing {
  readonly cards: readonly PluginCard[]
  readonly reading: readonly PluginKind[]
  readonly unread: readonly PluginKind[]
  readonly notes: readonly string[]
}

const onThisComputer = "On this computer"

function card(
  kind: PluginKind,
  key: string,
  fields: Omit<PluginCard, "id" | "kind" | "owner">,
): PluginCard {
  return { id: `${kind}:${key}`, kind, owner: pluginOwners[kind], ...fields }
}

function appCard(app: InstalledAppFacts): PluginCard {
  return card("app", app.appId, {
    name: app.name,
    state: app.live ? "Ready" : "Setup didn’t finish",
    attention: !app.live,
    author: app.source === undefined ? "Local app" : `By ${app.source}`,
    parts: [
      {
        kind: "app",
        items: [{ name: app.name, detail: `Version ${app.version}` }],
      },
    ],
  })
}

function offeredDetail(server: ListedRow["server"]): string {
  return server.enabled
    ? rowDetail(server)
    : `${rowDetail(server)} · ${sentences.notOffered}`
}

function serverCard(key: string, rows: readonly ListedRow[], author: string): PluginCard {
  const [first] = rows as [ListedRow, ...ListedRow[]]
  const shared = rows.length > 1
  const attention =
    !shared && first.server.enabled ? authorizationLabel(first.server) : undefined
  const name = serverLabel(first.server)
  return card("mcpServer", key, {
    name,
    state: shared
      ? sentences.sharedCount(rows.length)
      : first.server.enabled
        ? rowDetail(first.server)
        : sentences.notOffered,
    attention: attention !== undefined,
    author,
    place: serverPlace(first.server),
    parts: [
      {
        kind: "mcpServer",
        items: rows.map(({ server }) => ({
          name: serverLabel(server),
          detail: shared
            ? `${commandLine(server.command, server.args)} · ${sharedRowDetail(server)}`
            : offeredDetail(server),
          place: serverPlace(server),
        })),
      },
    ],
  })
}

function serverCards(
  groups: readonly ServerGroup[],
  managed: readonly ListedRow[],
): PluginCard[] {
  return [
    ...groups.map((group) =>
      serverCard(`name:${group.name}`, group.rows, "On this gateway"),
    ),
    ...(managed.length === 0 ? [] : [serverCard("managed", managed, "By Nessa")]),
  ]
}

function hooksCard(hooks: HooksFacts): PluginCard {
  const name = `${hooks.name} hooks`
  return card("hooks", hooks.agent, {
    name,
    state: hooks.state,
    attention: false,
    author: onThisComputer,
    parts: [
      {
        kind: "hooks",
        items: [{ name, detail: `Run when ${hooks.name} next starts` }],
      },
    ],
  })
}

function cookieHelperCard(helper: CookieHelperFacts): PluginCard {
  const name = helper.hosts.join(", ")
  return card("cookieHelper", String(helper.index), {
    name,
    state: helper.state,
    attention: !helper.ready,
    author: onThisComputer,
    parts: [{ kind: "cookieHelper", items: [{ name, detail: "Sign-in cookie helper" }] }],
  })
}

function cardsOf(sources: PluginSources, kind: PluginKind): PluginCard[] {
  switch (kind) {
    case "app":
      return sources.app.kind === "read" ? sources.app.items.map(appCard) : []
    case "mcpServer":
      return sources.mcpServer.kind === "read"
        ? serverCards(sources.mcpServer.groups, sources.mcpServer.managed)
        : []
    case "hooks":
      return sources.hooks.kind === "read" ? sources.hooks.items.map(hooksCard) : []
    case "cookieHelper":
      return sources.cookieHelper.kind === "read"
        ? sources.cookieHelper.items.map(cookieHelperCard)
        : []
  }
}

function byName(a: PluginCard, b: PluginCard): number {
  const named = a.name.localeCompare(b.name, "en", { sensitivity: "base" })
  if (named !== 0) return named
  return a.id < b.id ? -1 : a.id > b.id ? 1 : 0
}

export function listWords(kinds: readonly PluginKind[]): string {
  const named = kinds.map((kind) => pluginKindWords[kind].many)
  if (named.length < 2) return named.join("")
  return `${named.slice(0, -1).join(", ")} and ${named[named.length - 1]}`
}

function ownText(sources: PluginSources, kind: PluginKind): string | undefined {
  const source = sources[kind]
  return source.kind === "unread" && "text" in source ? source.text : undefined
}

function unreadNotes(sources: PluginSources, unread: readonly PluginKind[]): string[] {
  const plain = unread.filter((kind) => ownText(sources, kind) === undefined)
  return [
    ...(plain.length === 0 ? [] : [`Couldn’t read ${listWords(plain)}.`]),
    ...unread.flatMap((kind) => ownText(sources, kind) ?? []),
  ]
}

export function pluginsListing(sources: PluginSources): PluginsListing {
  const unread = pluginKinds.filter((kind) => sources[kind].kind === "unread")
  return {
    cards: pluginKinds.flatMap((kind) => cardsOf(sources, kind)).sort(byName),
    reading: pluginKinds.filter((kind) => sources[kind].kind === "reading"),
    unread,
    notes: unreadNotes(sources, unread),
  }
}

export function cardLine(card: PluginCard): string {
  return `${pluginKindWords[card.kind].one} · ${card.state}`
}

function words(query: string): string[] {
  return query.toLowerCase().trim().split(/\s+/).filter(Boolean)
}

export function searchPlugins(
  cards: readonly PluginCard[],
  query: string,
): readonly PluginCard[] {
  const terms = words(query)
  if (terms.length === 0) return cards
  return cards.filter((each) => {
    const text = `${each.name} ${cardLine(each)}`.toLowerCase()
    return terms.every((term) => text.includes(term))
  })
}

export function shownPlugin(
  listing: PluginsListing,
  opened: string | undefined,
): PluginCard | undefined {
  if (opened === undefined) return undefined
  return listing.cards.find((each) => each.id === opened)
}

export function isWhole(listing: PluginsListing): boolean {
  return listing.reading.length === 0 && listing.unread.length === 0
}

export type PluginsFocus =
  { readonly kind: "heading" } | { readonly kind: "card"; readonly id: string }

export interface PluginsView {
  readonly opened?: string
  readonly focus?: PluginsFocus
}

export type PluginsViewEvent =
  | { readonly kind: "open"; readonly id: string }
  | { readonly kind: "back" }
  | { readonly kind: "left" }

export function pluginsViewAfter(
  view: PluginsView,
  event: PluginsViewEvent,
): PluginsView {
  if (event.kind === "open") return { opened: event.id, focus: { kind: "heading" } }
  if (view.opened === undefined) return view
  if (event.kind === "back") return { focus: { kind: "card", id: view.opened } }
  return {}
}
