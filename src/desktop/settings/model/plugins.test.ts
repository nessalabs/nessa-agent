import { describe, expect, it } from "vitest"
import { checkReachable, type Invariant } from "../../model/check-reachable"
import {
  cardLine,
  isWhole,
  pluginKinds,
  pluginOwners,
  pluginsListing,
  searchPlugins,
  shownPlugin,
  type CookieHelperFacts,
  type HooksFacts,
  type InstalledAppFacts,
  type McpServerFacts,
  type PluginKind,
  type PluginSources,
  type PluginsListing,
  type Reading,
} from "./plugins"

const student: InstalledAppFacts = {
  appId: "student-workspace",
  name: "Student workspace",
  version: "1.3.0",
  live: true,
  running: false,
}
const butler: InstalledAppFacts = {
  appId: "repo-butler",
  name: "Repo butler",
  version: "0.1.0",
  source: "butler.example.com",
  live: false,
  running: false,
}
const githubOn: McpServerFacts = {
  name: "github",
  managed: false,
  enabled: true,
  where: "npx server-github",
}
const githubOff: McpServerFacts = { ...githubOn, enabled: false, where: "github-mcp" }
const managed: McpServerFacts = {
  name: "nessa",
  managed: true,
  enabled: true,
  where: "Nessa’s own tools",
}
const linear: McpServerFacts = {
  name: "linear",
  managed: false,
  enabled: true,
  where: "mcp.linear.app",
  attention: "Sign in again",
}
const claude: HooksFacts = { agent: "claude", name: "Claude", allowed: true }
const codex: HooksFacts = { agent: "codex", name: "Codex", allowed: false }
const helper: CookieHelperFacts = {
  hosts: ["github.com", "gitlab.com"],
  state: "Helper not found",
  ready: false,
}

const read = <T>(items: readonly T[]): Reading<T> => ({ kind: "read", items })
const absent = { kind: "absent" } as const
const reading = { kind: "reading" } as const
const unread = { kind: "unread" } as const

const options = {
  app: [absent, reading, unread, read([]), read([student]), read([student, butler])],
  mcpServer: [
    absent,
    reading,
    unread,
    read([]),
    read([githubOn, githubOff]),
    read([managed, linear]),
  ],
  hooks: [absent, unread, read([claude, codex])],
  cookieHelper: [absent, read([helper])],
} satisfies { readonly [K in PluginKind]: readonly PluginSources[K][] }

const allIds = [
  "app:student-workspace",
  "app:repo-butler",
  "mcpServer:name:github",
  "mcpServer:managed",
  "mcpServer:name:linear",
  "hooks:claude",
  "hooks:codex",
  "cookieHelper:github.com gitlab.com",
  "app:gone",
]

interface World {
  readonly choice: Readonly<Record<PluginKind, number>>
  readonly opened: string | undefined
}

type Action =
  | { readonly type: "source"; readonly kind: PluginKind; readonly option: number }
  | { readonly type: "open"; readonly id: string }
  | { readonly type: "back" }

interface Model {
  readonly listing: (sources: PluginSources) => PluginsListing
  readonly shown: typeof shownPlugin
}

const sourcesOf = (world: World): PluginSources => ({
  app: options.app[world.choice.app] ?? absent,
  mcpServer: options.mcpServer[world.choice.mcpServer] ?? absent,
  hooks: options.hooks[world.choice.hooks] ?? absent,
  cookieHelper: options.cookieHelper[world.choice.cookieHelper] ?? absent,
})

function expectedIds(sources: PluginSources): string[] {
  const ids = new Set<string>()
  if (sources.app.kind === "read")
    for (const app of sources.app.items) ids.add(`app:${app.appId}`)
  if (sources.mcpServer.kind === "read")
    for (const server of sources.mcpServer.items)
      ids.add(server.managed ? "mcpServer:managed" : `mcpServer:name:${server.name}`)
  if (sources.hooks.kind === "read")
    for (const hooks of sources.hooks.items) ids.add(`hooks:${hooks.agent}`)
  if (sources.cookieHelper.kind === "read")
    for (const each of sources.cookieHelper.items)
      ids.add(`cookieHelper:${each.hosts.join(" ")}`)
  return [...ids].sort()
}

function invariants(model: Model): Invariant<World, Action>[] {
  return [
    {
      name: "EveryReadCardListed",
      check: (world) => {
        const sources = sourcesOf(world)
        const ids = model.listing(sources).cards.map((card) => card.id)
        return JSON.stringify([...ids].sort()) === JSON.stringify(expectedIds(sources))
      },
    },
    {
      name: "PartialSaysSo",
      check: (world) => {
        const sources = sourcesOf(world)
        const listing = model.listing(sources)
        const said = (state: "reading" | "unread") =>
          pluginKinds.filter((kind) => sources[kind].kind === state)
        return (
          JSON.stringify(listing.reading) === JSON.stringify(said("reading")) &&
          JSON.stringify(listing.unread) === JSON.stringify(said("unread")) &&
          isWhole(listing) === (said("reading").length + said("unread").length === 0)
        )
      },
    },
    {
      name: "ShownPageIsListed",
      check: (world) => {
        const listing = model.listing(sourcesOf(world))
        const shown = model.shown(listing, world.opened)
        const listed = listing.cards.find((card) => card.id === world.opened)
        return shown === listed
      },
    },
  ]
}

function check(model: Model) {
  return checkReachable<World, Action>({
    initial: {
      choice: { app: 0, mcpServer: 0, hooks: 0, cookieHelper: 0 },
      opened: undefined,
    },
    actions: (world) => [
      ...pluginKinds.flatMap((kind) =>
        options[kind].map((_, option) => ({ type: "source" as const, kind, option })),
      ),
      ...allIds.map((id) => ({ type: "open" as const, id })),
      ...(world.opened === undefined ? [] : [{ type: "back" as const }]),
    ],
    step: (world, action) =>
      action.type === "source"
        ? { ...world, choice: { ...world.choice, [action.kind]: action.option } }
        : action.type === "open"
          ? { ...world, opened: action.id }
          : { ...world, opened: undefined },
    invariants: invariants(model),
    maxStates: 50_000,
  })
}

const real: Model = { listing: pluginsListing, shown: shownPlugin }

describe("Settings › Plugins (PLUGIN-017)", () => {
  it("[PLUGIN-017|property|page-follows-the-listing] holds every invariant in every reachable state", () => {
    const result = check(real)
    expect(result.violation).toBeUndefined()
    expect(result.truncated).toBe(false)
    expect(result.visited).toBeGreaterThan(1000)
  })

  const controls: readonly [string, string, Model][] = [
    [
      "a source that could not be read is dropped silently",
      "PartialSaysSo",
      {
        ...real,
        listing: (sources) => ({ ...pluginsListing(sources), unread: [] }),
      },
    ],
    [
      "servers under one name are two cards",
      "EveryReadCardListed",
      {
        ...real,
        listing: (sources) => {
          const listing = pluginsListing(sources)
          const extra =
            sources.mcpServer.kind === "read" && sources.mcpServer.items.length > 1
              ? listing.cards.filter((card) => card.kind === "mcpServer")
              : []
          return { ...listing, cards: [...listing.cards, ...extra] }
        },
      },
    ],
    [
      "a page stays open on a card the listing lost",
      "ShownPageIsListed",
      {
        ...real,
        shown: (listing, opened) =>
          shownPlugin(listing, opened) ??
          (opened === undefined
            ? undefined
            : pluginsListing({
                app: read([student, butler]),
                mcpServer: read([githubOn, managed, linear]),
                hooks: read([claude, codex]),
                cookieHelper: read([helper]),
              }).cards.find((card) => card.id === opened)),
      },
    ],
  ]

  it.each(controls)("catches a listing where %s", (_name, invariant, model) => {
    const result = check(model)
    expect(result.ok).toBe(false)
    expect(result.violation?.invariant).toBe(invariant)
  })

  const full: PluginSources = {
    app: read([student, butler]),
    mcpServer: read([githubOn, githubOff, managed, linear]),
    hooks: read([claude, codex]),
    cookieHelper: read([helper]),
  }

  it("[PLUGIN-017|unit|lists-every-owner] gives each read registration one card, its state and its owner", () => {
    const listing = pluginsListing(full)
    expect(listing.cards.map((card) => [card.name, cardLine(card), card.owner])).toEqual([
      ["Claude hooks", "Hooks · Allowed", "native-hooks"],
      ["Codex hooks", "Hooks · Off", "native-hooks"],
      ["github", "MCP server · On", "integrations"],
      ["github.com, gitlab.com", "Cookie helper · Helper not found", "browser"],
      ["linear", "MCP server · Sign in again", "integrations"],
      ["Nessa", "MCP server · On", "integrations"],
      ["Repo butler", "App · Setup didn’t finish", "installed-apps"],
      ["Student workspace", "App · Ready", "installed-apps"],
    ])
    expect(isWhole(listing)).toBe(true)
    const byId = (id: string) => listing.cards.find((card) => card.id === id)
    expect(byId("app:repo-butler")?.author).toBe("By butler.example.com")
    expect(byId("app:repo-butler")?.attention).toBe(true)
    expect(byId("app:student-workspace")?.author).toBe("Local app")
    expect(byId("mcpServer:managed")?.author).toBe("By Nessa")
    expect(pluginOwners.app).toBe("installed-apps")
  })

  it("[PLUGIN-017|unit|one-name-one-card] lists servers stored under one name as one card naming each", () => {
    const github = pluginsListing(full).cards.find(
      (card) => card.id === "mcpServer:name:github",
    )
    expect(github?.parts).toEqual([
      {
        kind: "mcpServer",
        items: [
          { name: "github", detail: "npx server-github" },
          { name: "github", detail: "github-mcp" },
        ],
      },
    ])
  })

  it("[PLUGIN-017|unit|unread-source-said] says a source is still read or could not be read, with no cards for it", () => {
    const listing = pluginsListing({
      ...full,
      mcpServer: unread,
      app: reading,
      cookieHelper: absent,
    })
    expect(listing.unread).toEqual(["mcpServer"])
    expect(listing.reading).toEqual(["app"])
    expect(isWhole(listing)).toBe(false)
    expect(listing.cards.map((card) => card.kind)).toEqual(["hooks", "hooks"])
  })

  it("[PLUGIN-017|unit|search-narrows] narrows by every word of the query in the name, kind and state", () => {
    const cards = pluginsListing(full).cards
    expect(searchPlugins(cards, "")).toBe(cards)
    expect(searchPlugins(cards, "  GIT ").map((card) => card.name)).toEqual([
      "github",
      "github.com, gitlab.com",
    ])
    expect(searchPlugins(cards, "mcp on").map((card) => card.name)).toEqual([
      "github",
      "Nessa",
    ])
    expect(searchPlugins(cards, "app setup").map((card) => card.name)).toEqual([
      "Repo butler",
    ])
    expect(searchPlugins(cards, "nothing like it")).toEqual([])
  })
})
