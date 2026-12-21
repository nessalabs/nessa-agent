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
  readonly running: boolean
}

export interface McpServerFacts {
  readonly name: string
  readonly managed: boolean
  readonly enabled: boolean
  readonly where: string
  readonly attention?: string
}

export interface HooksFacts {
  readonly agent: string
  readonly name: string
  readonly allowed: boolean
}

export interface CookieHelperFacts {
  readonly hosts: readonly string[]
  readonly state: string
  readonly ready: boolean
}

export interface PluginSources {
  readonly app: Reading<InstalledAppFacts>
  readonly mcpServer: Reading<McpServerFacts>
  readonly hooks: Reading<HooksFacts>
  readonly cookieHelper: Reading<CookieHelperFacts>
}

export interface PluginPart {
  readonly name: string
  readonly detail: string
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
  readonly parts: readonly PluginParts[]
}

export interface PluginsListing {
  readonly cards: readonly PluginCard[]
  readonly reading: readonly PluginKind[]
  readonly unread: readonly PluginKind[]
}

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
    state: !app.live ? "Setup didn’t finish" : app.running ? "Running" : "Ready",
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

function serverCards(servers: readonly McpServerFacts[]): PluginCard[] {
  const byName = new Map<string, McpServerFacts[]>()
  for (const server of servers) {
    const key = server.managed ? "managed" : `name:${server.name}`
    byName.set(key, [...(byName.get(key) ?? []), server])
  }
  return [...byName].map(([key, named]) => {
    const [first] = named as [McpServerFacts, ...McpServerFacts[]]
    const attention = named.find((server) => server.attention !== undefined)?.attention
    const name = first.managed ? "Nessa" : first.name
    return card("mcpServer", key, {
      name,
      state: attention ?? (named.some((server) => server.enabled) ? "On" : "Off"),
      attention: attention !== undefined,
      author: first.managed ? "By Nessa" : "On this gateway",
      parts: [
        {
          kind: "mcpServer",
          items: named.map((server) => ({ name, detail: server.where })),
        },
      ],
    })
  })
}

function hooksCard(hooks: HooksFacts): PluginCard {
  const name = `${hooks.name} hooks`
  return card("hooks", hooks.agent, {
    name,
    state: hooks.allowed ? "Allowed" : "Off",
    attention: false,
    author: `${hooks.name}’s own`,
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
  return card("cookieHelper", helper.hosts.join(" "), {
    name,
    state: helper.state,
    attention: !helper.ready,
    author: "On this computer",
    parts: [{ kind: "cookieHelper", items: [{ name, detail: "Sign-in cookie helper" }] }],
  })
}

function cardsOf(sources: PluginSources, kind: PluginKind): PluginCard[] {
  switch (kind) {
    case "app":
      return sources.app.kind === "read" ? sources.app.items.map(appCard) : []
    case "mcpServer":
      return sources.mcpServer.kind === "read" ? serverCards(sources.mcpServer.items) : []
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

export function pluginsListing(sources: PluginSources): PluginsListing {
  return {
    cards: pluginKinds.flatMap((kind) => cardsOf(sources, kind)).sort(byName),
    reading: pluginKinds.filter((kind) => sources[kind].kind === "reading"),
    unread: pluginKinds.filter((kind) => sources[kind].kind === "unread"),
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
