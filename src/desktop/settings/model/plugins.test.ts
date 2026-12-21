import { describe, expect, it } from "vitest"
import { checkReachable, type Invariant } from "../../model/check-reachable"
import { groupsOf, sentences, type ListedServer, type ListStanding } from "./mcp-servers"
import {
  cardLine,
  isWhole,
  pluginKinds,
  pluginOwners,
  pluginsListing,
  pluginsViewAfter,
  searchPlugins,
  shownPlugin,
  type CookieHelperFacts,
  type HooksFacts,
  type InstalledAppFacts,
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
}
const butler: InstalledAppFacts = {
  appId: "repo-butler",
  name: "Repo butler",
  version: "0.1.0",
  source: "butler.example.com",
  live: false,
}
const githubOn: ListedServer = {
  name: "github",
  command: "npx",
  args: ["server-github"],
  envNames: [],
  enabled: true,
  managed: false,
}
const githubOff: ListedServer = {
  ...githubOn,
  command: "github-mcp",
  args: [],
  enabled: false,
}
const managed: ListedServer = {
  name: "nessa",
  command: "nessa",
  args: [],
  envNames: [],
  enabled: true,
  managed: true,
}
const linear: ListedServer = {
  name: "linear",
  command: "",
  args: [],
  envNames: [],
  enabled: true,
  managed: false,
  url: "https://mcp.linear.app/sse",
  remoteId: "r1",
  authorization: {
    phase: "consent_needed",
    tokenExpired: false,
    refreshFailing: false,
    scopeRequired: false,
  },
}
const sentry: ListedServer = {
  ...githubOn,
  name: "sentry",
  envNames: ["TOKEN"],
  enabled: false,
}
const claude: HooksFacts = { agent: "claude", name: "Claude", state: "On" }
const codex: HooksFacts = { agent: "codex", name: "Codex", state: "Off" }
const helper: CookieHelperFacts = {
  index: 0,
  hosts: ["github.com", "gitlab.com"],
  state: "Helper not found",
  ready: false,
}
const twin: CookieHelperFacts = { ...helper, index: 1, state: "Ready", ready: true }

const read = <T>(items: readonly T[]): Reading<T> => ({ kind: "read", items })
const listed = (servers: readonly ListedServer[]): ListStanding => ({
  kind: "read",
  ...groupsOf({
    phase: "listed",
    list: { revision: "1", servers },
    ids: servers.map((_, at) => at),
  }),
})
const absent = { kind: "absent" } as const
const reading = { kind: "reading" } as const
const unread = { kind: "unread" } as const

const options = {
  app: [absent, reading, unread, read([]), read([student]), read([student, butler])],
  mcpServer: [
    absent,
    reading,
    { kind: "none" },
    { kind: "unread", text: sentences.notAdmin },
    listed([]),
    listed([githubOn, githubOff, sentry]),
    listed([managed, linear]),
  ],
  hooks: [absent, unread, read([claude, codex])],
  cookieHelper: [absent, read([helper, twin])],
} satisfies { readonly [K in PluginKind]: readonly PluginSources[K][] }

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

function expectedNames(sources: PluginSources): string[] {
  const names: string[] = []
  if (sources.app.kind === "read")
    for (const app of sources.app.items) names.push(`app|${app.name}`)
  if (sources.mcpServer.kind === "read") {
    const servers = [
      ...sources.mcpServer.groups.flatMap((group) => group.rows),
      ...sources.mcpServer.managed,
    ].map((row) => row.server)
    const distinct = new Set(
      servers.map((server) => (server.managed ? "Nessa" : server.name)),
    )
    for (const name of distinct) names.push(`mcpServer|${name}`)
  }
  if (sources.hooks.kind === "read")
    for (const hooks of sources.hooks.items) names.push(`hooks|${hooks.name} hooks`)
  if (sources.cookieHelper.kind === "read")
    for (const each of sources.cookieHelper.items)
      names.push(`cookieHelper|${each.hosts.join(", ")}`)
  return names.sort()
}

function invariants(model: Model): Invariant<World, Action>[] {
  return [
    {
      name: "EveryReadCardListed",
      check: (world) => {
        const sources = sourcesOf(world)
        const cards = model.listing(sources).cards
        const names = cards.map((card) => `${card.kind}|${card.name}`).sort()
        return (
          new Set(cards.map((card) => card.id)).size === cards.length &&
          JSON.stringify(names) === JSON.stringify(expectedNames(sources))
        )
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
      ...[
        ...model.listing(sourcesOf(world)).cards.map((card) => card.id),
        "app:gone",
      ].map((id) => ({ type: "open" as const, id })),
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
          const shared =
            sources.mcpServer.kind === "read" &&
            sources.mcpServer.groups.some((group) => group.rows.length > 1)
          const extra = shared
            ? listing.cards
                .filter((card) => card.kind === "mcpServer")
                .map((card) => ({ ...card, id: `${card.id}:again` }))
            : []
          return { ...listing, cards: [...listing.cards, ...extra] }
        },
      },
    ],
    [
      "two cookie helpers for the same hosts are one card",
      "EveryReadCardListed",
      {
        ...real,
        listing: (sources) => {
          const listing = pluginsListing(sources)
          const seen = new Set<string>()
          return {
            ...listing,
            cards: listing.cards.filter((card) => {
              if (card.kind !== "cookieHelper") return true
              if (seen.has(card.name)) return false
              seen.add(card.name)
              return true
            }),
          }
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
                mcpServer: listed([githubOn, managed, linear]),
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
    mcpServer: listed([githubOn, githubOff, managed, linear, sentry]),
    hooks: read([claude, codex]),
    cookieHelper: read([helper]),
  }

  it("[PLUGIN-017|unit|lists-every-owner] gives each read registration one card, in its owner's words", () => {
    const listing = pluginsListing(full)
    expect(listing.cards.map((card) => [card.name, cardLine(card), card.owner])).toEqual([
      ["Claude hooks", "Hooks · On", "native-hooks"],
      ["Codex hooks", "Hooks · Off", "native-hooks"],
      ["github", `MCP server · ${sentences.sharedCount(2)}`, "integrations"],
      ["github.com, gitlab.com", "Cookie helper · Helper not found", "browser"],
      ["linear", `MCP server · ${sentences.consentNeeded}`, "integrations"],
      ["Nessa", `MCP server · ${sentences.managed}`, "integrations"],
      ["Repo butler", "App · Setup didn’t finish", "installed-apps"],
      ["sentry", `MCP server · ${sentences.notOffered}`, "integrations"],
      ["Student workspace", "App · Ready", "installed-apps"],
    ])
    expect(isWhole(listing)).toBe(true)
    const named = (name: string) => listing.cards.find((card) => card.name === name)
    expect(named("Repo butler")?.author).toBe("By butler.example.com")
    expect(named("Repo butler")?.attention).toBe(true)
    expect(named("Student workspace")?.author).toBe("Local app")
    expect(named("Nessa")?.author).toBe("By Nessa")
    expect(named("linear")?.attention).toBe(true)
    expect(named("sentry")?.attention).toBe(false)
    expect(named("Claude hooks")?.author).toBe("On this computer")
    expect(named("github.com, gitlab.com")?.author).toBe("On this computer")
    expect(
      [named("Nessa"), named("linear"), named("sentry")].map((card) => card?.place),
    ).toEqual(["managed", "remote", "local"])
    expect(pluginOwners.app).toBe("installed-apps")
  })

  it("[PLUGIN-017|unit|one-name-one-card] lists servers stored under one name as one card naming each", () => {
    const cards = pluginsListing(full).cards
    const github = cards.filter((card) => card.name === "github")
    expect(github).toHaveLength(1)
    expect(github[0]?.parts).toEqual([
      {
        kind: "mcpServer",
        items: [
          {
            name: "github",
            detail: `npx server-github · ${sentences.variables(0)}`,
            place: "local",
          },
          {
            name: "github",
            detail: `github-mcp · ${sentences.variables(0)} · ${sentences.notOffered}`,
            place: "local",
          },
        ],
      },
    ])
    expect(cards.find((card) => card.name === "sentry")?.parts[0]?.items).toEqual([
      {
        name: "sentry",
        detail: `${sentences.local} · ${sentences.variables(1)} · ${sentences.notOffered}`,
        place: "local",
      },
    ])
  })

  it("[PLUGIN-017|unit|unread-source-said] says a source is still read or could not be read, with no cards for it", () => {
    const listing = pluginsListing({
      ...full,
      mcpServer: { kind: "unread", text: sentences.listTooLarge },
      hooks: unread,
      app: reading,
      cookieHelper: absent,
    })
    expect(listing.unread).toEqual(["mcpServer", "hooks"])
    expect(listing.reading).toEqual(["app"])
    expect(listing.notes).toEqual(["Couldn’t read Hooks.", sentences.listTooLarge])
    expect(isWhole(listing)).toBe(false)
    expect(listing.cards).toEqual([])
  })

  it("[PLUGIN-017|unit|unread-source-said] lists nothing and says nothing for a gateway not managing MCP servers", () => {
    const listing = pluginsListing({ ...full, mcpServer: { kind: "none" } })
    expect(listing.cards.filter((card) => card.kind === "mcpServer")).toEqual([])
    expect(listing.notes).toEqual([])
    expect(isWhole(listing)).toBe(true)
  })

  it("[PLUGIN-017|unit|search-narrows] narrows by every word of the query in the name, kind and state", () => {
    const cards = pluginsListing(full).cards
    expect(searchPlugins(cards, "")).toBe(cards)
    expect(searchPlugins(cards, "  GIT ").map((card) => card.name)).toEqual([
      "github",
      "github.com, gitlab.com",
    ])
    expect(searchPlugins(cards, "mcp not offered").map((card) => card.name)).toEqual([
      "sentry",
    ])
    expect(searchPlugins(cards, "app setup").map((card) => card.name)).toEqual([
      "Repo butler",
    ])
    expect(searchPlugins(cards, "nothing like it")).toEqual([])
  })

  it("[PLUGIN-017|unit|focus-follows-the-page] focuses an opened page's heading, and its card again on Back", () => {
    const opened = pluginsViewAfter({}, { kind: "open", id: "app:repo-butler" })
    expect(opened).toEqual({ opened: "app:repo-butler", focus: { kind: "heading" } })
    expect(pluginsViewAfter(opened, { kind: "back" })).toEqual({
      focus: { kind: "card", id: "app:repo-butler" },
    })
    const listed = {}
    expect(pluginsViewAfter(listed, { kind: "back" })).toBe(listed)
  })

  it("[PLUGIN-017|unit|chosen-again-lists] goes back to the list without moving focus when the page leaves or Plugins is chosen again", () => {
    const opened = pluginsViewAfter({}, { kind: "open", id: "hooks:claude" })
    expect(pluginsViewAfter(opened, { kind: "left" })).toEqual({})
    const back = pluginsViewAfter(opened, { kind: "back" })
    expect(pluginsViewAfter(back, { kind: "left" })).toBe(back)
  })
})
