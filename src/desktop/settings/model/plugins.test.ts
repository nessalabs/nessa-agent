import { describe, expect, it } from "vitest"
import { noAppChanges } from "../../installed-apps/model/app-changes"
import { checkReachable, type Invariant } from "../../model/check-reachable"
import {
  catalogueAfter,
  catalogueShown,
  unaskedCatalogue,
  type AppOffer,
  type CatalogueReader,
  type CatalogueReading,
} from "../../installed-apps/model/app-catalogue"
import { groupsOf, sentences, type ListedServer, type ListStanding } from "./mcp-servers"
import {
  addedPlugin,
  changeShown,
  cardLine,
  isWhole,
  offerSections,
  pluginKinds,
  pluginsListing,
  pluginsViewAfter,
  searchPlugins,
  shownPlugin,
  type CookieHelperFacts,
  type HooksFacts,
  type InstalledAppFacts,
  type PluginCard,
  type PluginSources,
  type PluginsListing,
  type Reading,
} from "./plugins"

const student: InstalledAppFacts = {
  appId: "student-workspace",
  name: "Student workspace",
  version: "1.3.0",
  digest: "1".repeat(64),
  live: true,
}
const butler: InstalledAppFacts = {
  appId: "repo-butler",
  name: "Repo butler",
  version: "0.1.0",
  digest: "2".repeat(64),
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
const claude: HooksFacts = { agent: "claude", name: "Claude", on: true }
const codex: HooksFacts = { agent: "codex", name: "Codex", on: false }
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
const studentOffer: AppOffer = {
  appId: "student-workspace",
  name: "Student workspace",
  version: "0.1.0",
  digest: "a".repeat(64),
  trust: "nessa",
  description: "Courses and deadlines in one place.",
  inNessa: ["window.change", "issues.read.everywhere", "camera"],
  onComputer: ["notifications"],
}
const labOffer: AppOffer = {
  appId: "lab-notes",
  name: "Lab notes",
  version: "0.4.2",
  digest: "b".repeat(64),
  trust: "team",
  inNessa: ["sessions.read"],
  onComputer: [],
}
const newerLabOffer: AppOffer = {
  ...labOffer,
  version: "0.5.0",
  digest: "c".repeat(64),
}
const catalogueUnread = { kind: "unread", text: "Couldn’t read the plugins." } as const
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
  catalogue: [
    absent,
    reading,
    catalogueUnread,
    { kind: "read", items: [studentOffer, labOffer, newerLabOffer] },
  ],
} satisfies { readonly [K in keyof PluginSources]: readonly PluginSources[K][] }

type SourceKind = keyof PluginSources

const sourceKinds: readonly SourceKind[] = [...pluginKinds, "catalogue"]

interface World {
  readonly choice: Readonly<Record<SourceKind, number>>
  readonly opened: string | undefined
}

type Action =
  | { readonly type: "source"; readonly kind: SourceKind; readonly option: number }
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
  catalogue: options.catalogue[world.choice.catalogue] ?? absent,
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
        const listed = [...listing.cards, ...listing.offers].find(
          (card) => card.id === world.opened,
        )
        if (listed !== undefined) return shown === listed
        const offered = world.opened?.startsWith("catalogue:")
          ? world.opened.split(":")[1]
          : undefined
        return (
          shown ===
          listing.cards.find(
            (card) => offered !== undefined && card.id === `app:${offered}`,
          )
        )
      },
    },
    {
      name: "InstalledNeverOffered",
      check: (world) => {
        const sources = sourcesOf(world)
        if (sources.app.kind !== "read") return true
        const installed = sources.app.items.map((app) => app.appId)
        return model
          .listing(sources)
          .offers.every((card) => !installed.includes(card.offer?.appId ?? ""))
      },
    },
    {
      name: "EveryOfferedVersionListedOnce",
      check: (world) => {
        const { app, catalogue } = sourcesOf(world)
        const listing = model.listing(sourcesOf(world))
        const installed = app.kind === "read" ? app.items.map((each) => each.appId) : []
        const expected =
          catalogue.kind === "read"
            ? catalogue.items
                .filter((offer) => !installed.includes(offer.appId))
                .map((offer) => `${offer.trust}|${offer.appId}|${offer.digest}`)
            : []
        const drawn = offerSections(listing.offers).flatMap((section) =>
          section.cards.map(
            (card) => `${section.trust}|${card.offer?.appId}|${card.offer?.digest}`,
          ),
        )
        return (
          listing.catalogue.kind === catalogue.kind &&
          JSON.stringify(drawn.sort()) === JSON.stringify(expected.sort())
        )
      },
    },
  ]
}

function check(model: Model) {
  return checkReachable<World, Action>({
    initial: {
      choice: { app: 0, mcpServer: 0, hooks: 0, cookieHelper: 0, catalogue: 0 },
      opened: undefined,
    },
    actions: (world) => [
      ...sourceKinds.flatMap((kind) =>
        options[kind].map((_, option) => ({ type: "source" as const, kind, option })),
      ),
      ...[
        ...model.listing(sourcesOf(world)).cards.map((card) => card.id),
        ...model.listing(sourcesOf(world)).offers.map((card) => card.id),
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
  }, 30_000)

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
                catalogue: absent,
              }).cards.find((card) => card.id === opened)),
      },
    ],
    [
      "an installed app is still offered",
      "InstalledNeverOffered",
      {
        ...real,
        listing: (sources) => ({
          ...pluginsListing(sources),
          offers: pluginsListing({ ...sources, app: absent }).offers,
        }),
      },
    ],
    [
      "two versions of one app are one card",
      "EveryOfferedVersionListedOnce",
      {
        ...real,
        listing: (sources) => {
          const listing = pluginsListing(sources)
          const seen = new Set<string>()
          return {
            ...listing,
            offers: listing.offers.filter((card) => {
              if (seen.has(card.name)) return false
              seen.add(card.name)
              return true
            }),
          }
        },
      },
    ],
  ]

  it.each(controls)("catches a listing where %s", (_name, invariant, model) => {
    const result = check(model)
    expect(result.ok).toBe(false)
    expect(result.violation?.invariant).toBe(invariant)
  })

  const settler = ({ settledBy }: PluginCard) =>
    settledBy?.kind === "app" ? settledBy.appId : settledBy?.tab

  const full: PluginSources = {
    app: read([student, butler]),
    mcpServer: listed([githubOn, githubOff, managed, linear, sentry]),
    hooks: read([claude, codex]),
    cookieHelper: read([helper]),
    catalogue: absent,
  }

  it("[PLUGIN-017|unit|lists-every-owner] gives each read registration one card, in its owner's words", () => {
    const listing = pluginsListing(full)
    expect(
      listing.cards.map((card) => [card.name, cardLine(card), settler(card)]),
    ).toEqual([
      ["Claude hooks", "Hooks", "native-hooks"],
      ["Codex hooks", "Hooks · Off", "native-hooks"],
      ["github", `MCP server · ${sentences.sharedCount(2)}`, "integrations"],
      ["github.com, gitlab.com", "Cookie helper · Helper not found", "browser"],
      ["linear", `MCP server · ${sentences.consentNeeded}`, "integrations"],
      ["Nessa", sentences.managed, "integrations"],
      ["Repo butler", "App · Setup didn’t finish", "repo-butler"],
      ["sentry", `MCP server · ${sentences.notOffered}`, "integrations"],
      ["Student workspace", "App", "student-workspace"],
    ])
    expect(isWhole(listing)).toBe(true)
    const named = (name: string) => listing.cards.find((card) => card.name === name)
    expect(named("Repo butler")?.author).toBe("By butler.example.com · Version 0.1.0")
    expect(named("Repo butler")?.attention).toBe(true)
    expect(named("Student workspace")?.author).toBe("Local app · Version 1.3.0")
    expect(named("Nessa")?.author).toBe("By Nessa")
    expect(named("linear")?.attention).toBe(true)
    expect(named("sentry")?.attention).toBe(false)
    expect(named("Claude hooks")?.author).toBe("On this computer")
    expect(named("github.com, gitlab.com")?.author).toBe("On this computer")
    expect(
      [named("Nessa"), named("linear"), named("sentry")].map((card) => card?.place),
    ).toEqual(["managed", "remote", "local"])
  })

  it("[PLUGIN-017|unit|server-names-its-workspace] names the workspace on each MCP server's card and on no other", () => {
    const listing = pluginsListing(full, "Acme")
    const lines = new Map(listing.cards.map((card) => [card.name, cardLine(card)]))
    expect(lines.get("sentry")).toBe(`MCP server · ${sentences.notOffered} · Acme`)
    expect(lines.get("Nessa")).toBe(`${sentences.managed} · Acme`)
    expect(lines.get("Claude hooks")).toBe("Hooks")
    expect(lines.get("Student workspace")).toBe("App")
    const named = (name: string) => listing.cards.find((card) => card.name === name)
    expect(named("sentry")?.author).toBe("Acme")
    expect(named("Nessa")?.author).toBe("By Nessa")
    expect(
      searchPlugins(listing.cards, "acme").every((card) => card.kind === "mcpServer"),
    ).toBe(true)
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
    expect(searchPlugins(cards, "mcp off").map((card) => card.name)).toEqual(["sentry"])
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

  it("[PLUGIN-017|unit|page-follows-the-listing] takes focus back to the list only where it went with the page", () => {
    const opened = pluginsViewAfter({}, { kind: "open", id: "app:repo-butler" })
    expect(pluginsViewAfter(opened, { kind: "gone" })).toEqual({
      focus: { kind: "card", id: "app:repo-butler", onlyIfLost: true },
    })
    const listed = {}
    expect(pluginsViewAfter(listed, { kind: "gone" })).toBe(listed)
  })

  it("[PLUGIN-017|unit|chosen-again-lists] goes back to the list without moving focus when the page leaves or Plugins is chosen again", () => {
    const opened = pluginsViewAfter({}, { kind: "open", id: "hooks:claude" })
    expect(pluginsViewAfter(opened, { kind: "left" })).toEqual({})
    const back = pluginsViewAfter(opened, { kind: "back" })
    expect(pluginsViewAfter(back, { kind: "left" })).toBe(back)
  })

  const offering: PluginSources = {
    ...full,
    app: read([butler]),
    catalogue: { kind: "read", items: [labOffer, studentOffer, newerLabOffer] },
  }

  it("[PLUGIN-018|unit|add-through-setup-sheet] splits what could be added by who vouches for it", () => {
    const listing = pluginsListing(offering)
    expect(
      offerSections(listing.offers).map((section) => [
        section.title,
        section.cards.map((card) => [card.name, cardLine(card), card.author]),
      ]),
    ).toEqual([
      [
        "Made by Nessa",
        [
          [
            "Student workspace",
            "Courses and deadlines in one place.",
            "By Nessa · Version 0.1.0",
          ],
        ],
      ],
      [
        "From your team",
        [
          ["Lab notes", "App · Version 0.4.2", "Approved by your team · Version 0.4.2"],
          ["Lab notes", "App · Version 0.5.0", "Approved by your team · Version 0.5.0"],
        ],
      ],
    ])
    expect(listing.cards.every((card) => card.offer === undefined)).toBe(true)
    expect(listing.offers.every((card) => card.offer !== undefined)).toBe(true)
    expect(searchPlugins(listing.offers, "deadlines").map((card) => card.name)).toEqual([
      "Student workspace",
    ])
  })

  it("[PLUGIN-018|unit|add-through-setup-sheet] lists what an offered version asks for, in the setup sheet's words", () => {
    const student = pluginsListing(offering).offers.find(
      (card) => card.offer?.trust === "nessa",
    )
    expect(student?.parts).toEqual([
      { kind: "app", items: [{ name: "Student workspace", detail: "Version 0.1.0" }] },
      {
        kind: "askInNessa",
        items: [
          { name: "Open chats and web pages in Nessa’s window" },
          {
            name: "Read issues in all your projects",
            detail: "Only if you trust where it came from",
          },
          { name: "camera", detail: "This version of Nessa doesn’t know it" },
        ],
      },
      {
        kind: "askOnComputer",
        items: [{ name: "Show notifications" }],
      },
    ])
  })

  it("[PLUGIN-018|unit|add-through-setup-sheet] says how an add went by its card, drops a refusal once the plugin is installed, and keeps what is still true of an installed one", () => {
    const listing = pluginsListing(offering)
    const [card] = listing.offers
    const offer = card?.offer
    if (!card || !offer) throw new Error("nothing is offered")
    const installed = pluginsListing({
      ...offering,
      app: read([{ ...student, appId: offer.appId }]),
    })
    const add = { change: "add", appId: offer.appId, digest: offer.digest } as const
    const running = { ...noAppChanges, running: { seq: 1, ...add } }
    const refused = (installed: boolean) => ({
      ...noAppChanges,
      refused: {
        appId: offer.appId,
        change: add.change,
        digest: offer.digest,
        words: "Said",
        installed,
      },
    })
    const onOffer = { card: card.id, adding: false, words: "Said" }
    const onApp = { ...onOffer, card: `app:${offer.appId}` }
    expect(changeShown(listing, noAppChanges)).toBeUndefined()
    expect(changeShown(listing, running)).toEqual({ card: card.id, adding: true })
    expect(changeShown(listing, refused(false))).toEqual(onOffer)
    expect(changeShown(installed, refused(false))).toBeUndefined()
    expect(changeShown(installed, refused(true))).toEqual(onApp)
    expect(
      changeShown(installed, {
        ...noAppChanges,
        refused: { appId: offer.appId, change: "open", words: "Said", installed: false },
      }),
    ).toEqual(onApp)
    expect(
      changeShown(installed, {
        ...noAppChanges,
        running: { seq: 1, appId: offer.appId, change: "stop" },
      }),
    ).toBeUndefined()
  })

  const newer: AppOffer = { ...studentOffer, replaces: student.digest }
  const updating = (app: InstalledAppFacts, items: readonly AppOffer[]) =>
    pluginsListing({
      ...offering,
      app: read([app]),
      catalogue: { kind: "read", items },
    })

  it("[PLUGIN-020|unit|shipped-version-offered] says an update on the app it replaces, and never offers it to add", () => {
    const listing = updating(student, [newer])
    const card = listing.cards.find((each) => each.id === "app:student-workspace")
    expect(card?.update).toEqual({
      appId: newer.appId,
      digest: newer.digest,
      version: newer.version,
    })
    expect(cardLine(card!)).toBe("App · Update available")
    expect(listing.offers).toEqual([])
    for (const app of [absent, { kind: "unread" } as const, read([])])
      expect(
        pluginsListing({
          ...offering,
          app,
          catalogue: { kind: "read", items: [newer] },
        }).offers,
      ).toEqual([])
    for (const [app, items] of [
      [{ ...student, digest: newer.digest }, [newer]],
      [student, [studentOffer]],
      [student, [labOffer]],
    ] as const)
      expect(updating(app, items).cards.every((each) => each.update === undefined)).toBe(
        true,
      )
  })

  it("[PLUGIN-020|unit|update-refusal-said] draws an update on the installed app's card, and drops a refusal the listing answered", () => {
    const card = "app:student-workspace"
    const about = {
      appId: newer.appId,
      change: "update",
      digest: newer.digest,
    } as const
    const said = { card, adding: false, updates: true, words: "Said" }
    const before = updating(student, [newer])
    const after = updating({ ...student, digest: newer.digest }, [])
    expect(
      changeShown(before, { ...noAppChanges, running: { seq: 1, ...about } }),
    ).toEqual({ card, adding: true, updates: true })
    const refused = (gone?: true) => ({
      ...noAppChanges,
      refused: { ...about, words: "Said", installed: false, ...(gone ? { gone } : {}) },
    })
    for (const listing of [before, after])
      expect(changeShown(listing, refused())).toEqual(said)
    expect(changeShown(before, refused(true))).toEqual(said)
    expect(changeShown(after, refused(true))).toBeUndefined()
  })

  it("[PLUGIN-018|unit|catalogue-unread-said] says the catalogue's own sentence, apart from what is installed", () => {
    const listing = pluginsListing({ ...full, catalogue: catalogueUnread })
    expect(listing.catalogue).toEqual(catalogueUnread)
    expect(listing.offers).toEqual([])
    expect(isWhole(listing)).toBe(true)
  })

  it("[PLUGIN-018|unit|add-through-setup-sheet] names who vouched for an installed app by the trust it was installed under", () => {
    const authors = (["nessa", "team", "local"] as const).map(
      (trust) =>
        pluginsListing({ ...offering, app: read([{ ...student, trust }]) }).cards.find(
          (card) => card.name === "Student workspace",
        )?.author,
    )
    expect(authors).toEqual([
      "By Nessa · Version 1.3.0",
      "Approved by your team · Version 1.3.0",
      "Local app · Version 1.3.0",
    ])
  })

  it("[PLUGIN-018|unit|add-through-setup-sheet] follows an added plugin to its installed card, taking focus only where it was lost", () => {
    const id = `catalogue:student-workspace:${studentOffer.digest}`
    const before = pluginsListing(offering)
    const after = pluginsListing({ ...offering, app: read([student, butler]) })
    expect(addedPlugin(before, id)).toBeUndefined()
    expect(addedPlugin(after, id)?.id).toBe("app:student-workspace")
    expect(addedPlugin(after, "app:gone")).toBeUndefined()
    expect(addedPlugin(pluginsListing({ ...offering, catalogue: absent }), id)).toBe(
      undefined,
    )

    const adding = pluginsViewAfter({}, { kind: "add", id })
    expect(adding).toEqual({ adding: id })
    expect(pluginsViewAfter(adding, { kind: "added", id: "app:x" })).toEqual({
      focus: { kind: "card", id: "app:x", onlyIfLost: true },
    })
    const page = pluginsViewAfter(pluginsViewAfter({}, { kind: "open", id }), {
      kind: "add",
      id,
    })
    expect(page).toEqual({ opened: id, adding: id })
    expect(pluginsViewAfter(page, { kind: "added", id: "app:x" })).toEqual({
      opened: "app:x",
      focus: { kind: "heading", onlyIfLost: true },
    })
    expect(pluginsViewAfter(page, { kind: "back" })).toEqual({
      adding: id,
      focus: { kind: "card", id },
    })
  })
})

type Gateway = "first" | "second"

const offeredBy: Readonly<Record<Gateway, readonly AppOffer[]>> = {
  first: [studentOffer],
  second: [labOffer],
}

interface CatalogueWorld {
  readonly gateway: Gateway | undefined
  readonly reader: CatalogueReader<Gateway>
  readonly out: readonly { readonly ask: number; readonly to: Gateway }[]
  readonly asks: number
}

type CatalogueAction =
  | { readonly type: "replace"; readonly by: Gateway | undefined }
  | { readonly type: "ask" }
  | { readonly type: "answer" | "refuse"; readonly ask: number }

interface CatalogueModel {
  readonly after: typeof catalogueAfter<Gateway>
  readonly shown: typeof catalogueShown<Gateway>
}

function checkCatalogue(model: CatalogueModel) {
  return checkReachable<CatalogueWorld, CatalogueAction>({
    initial: { gateway: "first", reader: unaskedCatalogue, out: [], asks: 0 },
    actions: (world) => [
      ...(["first", "second", undefined] as const).map((by) => ({
        type: "replace" as const,
        by,
      })),
      { type: "ask" },
      ...world.out.flatMap(({ ask }) => [
        { type: "answer" as const, ask },
        { type: "refuse" as const, ask },
      ]),
    ],
    step: (world, action) => {
      if (action.type === "replace") return { ...world, gateway: action.by }
      if (action.type === "ask") {
        if (world.gateway === undefined || world.asks === 4) return undefined
        const ask = world.asks + 1
        return {
          ...world,
          asks: ask,
          out: [...world.out, { ask, to: world.gateway }],
          reader: model.after(world.reader, {
            type: "asked",
            source: world.gateway,
            ask,
          }),
        }
      }
      const asked = world.out.find(({ ask }) => ask === action.ask)
      if (!asked) return undefined
      return {
        ...world,
        out: world.out.filter(({ ask }) => ask !== action.ask),
        reader: model.after(world.reader, {
          type: "answered",
          ask: action.ask,
          reading:
            action.type === "answer"
              ? { kind: "read", items: offeredBy[asked.to] }
              : catalogueUnread,
        }),
      }
    },
    invariants: [
      {
        name: "ReplacedCatalogueDrawsNothing",
        check: ({ gateway, reader }) => {
          const shown: CatalogueReading = model.shown(reader, gateway)
          const drawn = pluginsListing({
            app: absent,
            mcpServer: absent,
            hooks: absent,
            cookieHelper: absent,
            catalogue: shown,
          }).offers.map((card) => card.offer?.appId)
          const own = gateway === undefined ? [] : offeredBy[gateway]
          return (
            (shown.kind === "absent") === (gateway === undefined) &&
            drawn.every((appId) => own.some((offer) => offer.appId === appId))
          )
        },
      },
    ],
    maxStates: 50_000,
  })
}

describe("The catalogue's reader (PLUGIN-018)", () => {
  it("[PLUGIN-018|property|catalogue-unread-said] draws nothing of a replaced gateway in any reachable state", () => {
    const result = checkCatalogue({ after: catalogueAfter, shown: catalogueShown })
    expect(result.violation).toBeUndefined()
    expect(result.truncated).toBe(false)
    expect(result.visited).toBeGreaterThan(100)
  })

  it.each<[string, CatalogueModel]>([
    [
      "a replaced gateway's answer stays drawn",
      {
        after: catalogueAfter,
        shown: (reader, source) =>
          source === undefined ? { kind: "absent" } : reader.reading,
      },
    ],
    [
      "a late answer is taken as the latest ask's",
      {
        after: (reader, event) =>
          event.type === "answered"
            ? { ...reader, reading: event.reading }
            : catalogueAfter(reader, event),
        shown: catalogueShown,
      },
    ],
  ])("catches a reader where %s", (_name, model) => {
    const result = checkCatalogue(model)
    expect(result.ok).toBe(false)
    expect(result.violation?.invariant).toBe("ReplacedCatalogueDrawsNothing")
  })
})
