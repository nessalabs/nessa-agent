import {
  updateFor,
  type AppOffer,
  type CatalogueReading,
  type OfferTrust,
} from "../../installed-apps/model/app-catalogue"
import type { AppChanges } from "../../installed-apps/model/app-changes"
import { namedAsk } from "../../installed-apps/model/ask-words"
import {
  trustWords,
  unfinishedSetup,
  type Trust,
} from "../../installed-apps/model/setup-sheet"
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

export type PluginPartKind = PluginKind | "askInNessa" | "askOnComputer"

export const pluginKindWords: Readonly<
  Record<PluginKind, { readonly one: string; readonly many: string }>
> = {
  app: { one: "App", many: "Apps" },
  mcpServer: { one: "MCP server", many: "MCP servers" },
  hooks: { one: "Hooks", many: "Hooks" },
  cookieHelper: { one: "Cookie helper", many: "Cookie helpers" },
}

export const pluginPartWords: Readonly<Record<PluginPartKind, string>> = {
  app: pluginKindWords.app.many,
  mcpServer: pluginKindWords.mcpServer.many,
  hooks: pluginKindWords.hooks.many,
  cookieHelper: pluginKindWords.cookieHelper.many,
  askInNessa: "Asks for in Nessa",
  askOnComputer: "Asks for on this computer",
}

export const pluginOwners: Readonly<Record<Exclude<PluginKind, "app">, SettingsTabId>> = {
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
  readonly digest: string
  readonly source?: string
  readonly trust?: Trust
  readonly live: boolean
}

export type McpServersReading = { readonly kind: "absent" } | ListStanding

export interface HooksFacts {
  readonly agent: string
  readonly name: string
  readonly on: boolean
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
  readonly catalogue: CatalogueReading
}

export interface PluginPart {
  readonly name: string
  readonly detail?: string
  readonly place?: ServerPlace
}

export interface PluginParts {
  readonly kind: PluginPartKind
  readonly items: readonly PluginPart[]
}

export interface PluginOffer {
  readonly appId: string
  readonly digest: string
  readonly trust: OfferTrust
  readonly description?: string
}

export type PluginSettledBy =
  | { readonly kind: "tab"; readonly tab: SettingsTabId }
  | { readonly kind: "app"; readonly appId: string }

export interface PluginUpdate {
  readonly appId: string
  readonly digest: string
  readonly version: string
}

export interface PluginCard {
  readonly id: string
  readonly kind: PluginKind
  readonly name: string
  readonly says?: string
  readonly attention: boolean
  readonly author: string
  readonly settledBy?: PluginSettledBy
  readonly workspace?: string
  readonly place?: ServerPlace
  readonly parts: readonly PluginParts[]
  readonly offer?: PluginOffer
  readonly update?: PluginUpdate
}

export type CatalogueStanding =
  | { readonly kind: "absent" | "reading" | "read" }
  | { readonly kind: "unread"; readonly text: string }

export interface PluginsListing {
  readonly cards: readonly PluginCard[]
  readonly offers: readonly PluginCard[]
  readonly catalogue: CatalogueStanding
  readonly reading: readonly PluginKind[]
  readonly unread: readonly PluginKind[]
  readonly notes: readonly string[]
}

const onThisComputer = "On this computer"

const cardId = (kind: PluginKind, key: string) => `${kind}:${key}`

function card(
  kind: Exclude<PluginKind, "app">,
  key: string,
  fields: Omit<PluginCard, "id" | "kind" | "settledBy">,
): PluginCard {
  return {
    id: cardId(kind, key),
    kind,
    settledBy: { kind: "tab", tab: pluginOwners[kind] },
    ...fields,
  }
}

function appAuthor(trust: Trust | undefined, source: string | undefined): string {
  if (trust === "nessa") return "By Nessa"
  if (source !== undefined) return `By ${source}`
  return trust === "team" ? trustWords(trust) : "Local app"
}

function appParts(app: { readonly name: string; readonly version: string }): PluginParts {
  return { kind: "app", items: [{ name: app.name, detail: `Version ${app.version}` }] }
}

function appCard(app: InstalledAppFacts, catalogue: CatalogueReading): PluginCard {
  const update = catalogue.kind === "read" ? updateFor(app, catalogue.items) : undefined
  return {
    id: cardId("app", app.appId),
    kind: "app",
    settledBy: { kind: "app", appId: app.appId },
    name: app.name,
    ...(update
      ? { says: "Update available" }
      : app.live
        ? {}
        : { says: unfinishedSetup }),
    attention: !app.live,
    author: `${appAuthor(app.trust, app.source)} · Version ${app.version}`,
    parts: [],
    ...(update === undefined
      ? {}
      : {
          update: {
            appId: update.appId,
            digest: update.digest,
            version: update.version,
          },
        }),
  }
}

function askParts(
  kind: "askInNessa" | "askOnComputer",
  names: readonly string[],
): PluginParts[] {
  if (names.length === 0) return []
  return [
    {
      kind,
      items: names.map((name) => {
        const { label, caution } = namedAsk(name)
        return caution === undefined ? { name: label } : { name: label, detail: caution }
      }),
    },
  ]
}

const offerPrefix = "catalogue"

const offerId = ({ appId, digest }: { appId: string; digest: string }) =>
  `${offerPrefix}:${appId}:${digest}`

function offerCard(offer: AppOffer, isOneOfSeveral: boolean): PluginCard {
  return {
    id: offerId(offer),
    kind: "app",
    name: offer.name,
    ...(isOneOfSeveral ? { says: `Version ${offer.version}` } : {}),
    attention: false,
    author: `${appAuthor(offer.trust, undefined)} · Version ${offer.version}`,
    parts: [
      appParts(offer),
      ...askParts("askInNessa", offer.inNessa),
      ...askParts("askOnComputer", offer.onComputer),
    ],
    offer: {
      appId: offer.appId,
      digest: offer.digest,
      trust: offer.trust,
      ...(offer.description === undefined ? {} : { description: offer.description }),
    },
  }
}

function offerCards({ app, catalogue }: PluginSources): PluginCard[] {
  if (catalogue.kind !== "read") return []
  const installed = new Set(
    app.kind === "read" ? app.items.map((each) => each.appId) : [],
  )
  const offers = catalogue.items.filter(
    (offer) => offer.replaces === undefined && !installed.has(offer.appId),
  )
  const names = new Set<string>()
  const shared = new Set<string>()
  for (const { name } of offers) (names.has(name) ? shared : names).add(name)
  return offers.map((offer) => offerCard(offer, shared.has(offer.name)))
}

function offeredDetail(server: ListedRow["server"]): string {
  return server.enabled
    ? rowDetail(server)
    : `${rowDetail(server)} · ${sentences.notOffered}`
}

function serverCard(
  key: string,
  rows: readonly ListedRow[],
  author: string,
  workspace: string | undefined,
): PluginCard {
  const [first] = rows as [ListedRow, ...ListedRow[]]
  const shared = rows.length > 1
  const attention =
    !shared && first.server.enabled ? authorizationLabel(first.server) : undefined
  const name = serverLabel(first.server)
  const says = shared
    ? sentences.sharedCount(rows.length)
    : first.server.enabled
      ? attention
      : sentences.notOffered
  return card("mcpServer", key, {
    name,
    ...(says === undefined ? {} : { says }),
    attention: attention !== undefined,
    author,
    ...(workspace === undefined ? {} : { workspace }),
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
  workspace: string | undefined,
): PluginCard[] {
  const author = workspace ?? "On this gateway"
  return [
    ...groups.map((group) =>
      serverCard(`name:${group.name}`, group.rows, author, workspace),
    ),
    ...(managed.length === 0
      ? []
      : [serverCard("managed", managed, "By Nessa", workspace)]),
  ]
}

function hooksCard(hooks: HooksFacts): PluginCard {
  const name = `${hooks.name} hooks`
  return card("hooks", hooks.agent, {
    name,
    ...(hooks.on ? {} : { says: "Off" }),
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
    ...(helper.ready ? {} : { says: helper.state }),
    attention: !helper.ready,
    author: onThisComputer,
    parts: [{ kind: "cookieHelper", items: [{ name, detail: "Sign-in cookie helper" }] }],
  })
}

function cardsOf(
  sources: PluginSources,
  kind: PluginKind,
  workspace: string | undefined,
): PluginCard[] {
  switch (kind) {
    case "app":
      return sources.app.kind === "read"
        ? sources.app.items.map((app) => appCard(app, sources.catalogue))
        : []
    case "mcpServer":
      return sources.mcpServer.kind === "read"
        ? serverCards(sources.mcpServer.groups, sources.mcpServer.managed, workspace)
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

export function pluginsListing(
  sources: PluginSources,
  workspace?: string,
): PluginsListing {
  const unread = pluginKinds.filter((kind) => sources[kind].kind === "unread")
  return {
    cards: pluginKinds.flatMap((kind) => cardsOf(sources, kind, workspace)).sort(byName),
    offers: offerCards(sources).sort(byName),
    catalogue:
      sources.catalogue.kind === "unread"
        ? sources.catalogue
        : { kind: sources.catalogue.kind },
    reading: pluginKinds.filter((kind) => sources[kind].kind === "reading"),
    unread,
    notes: unreadNotes(sources, unread),
  }
}

export interface OfferSection {
  readonly trust: OfferTrust
  readonly title: string
  readonly cards: readonly PluginCard[]
}

const offerTitles: readonly (readonly [OfferTrust, string])[] = [
  ["nessa", "Made by Nessa"],
  ["team", "From your team"],
]

export function offerSections(offers: readonly PluginCard[]): readonly OfferSection[] {
  return offerTitles
    .map(([trust, title]) => ({
      trust,
      title,
      cards: offers.filter((card) => card.offer?.trust === trust),
    }))
    .filter((section) => section.cards.length > 0)
}

export function cardLine(card: PluginCard): string {
  if (card.offer?.description !== undefined) return card.offer.description
  const what =
    card.place === "managed" ? sentences.managed : pluginKindWords[card.kind].one
  return [what, card.says, card.workspace]
    .filter((each) => each !== undefined)
    .join(" · ")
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

function listedPlugin(listing: PluginsListing, id: string): PluginCard | undefined {
  return (
    listing.cards.find((each) => each.id === id) ??
    listing.offers.find((each) => each.id === id)
  )
}

export function addedPlugin(
  listing: PluginsListing,
  id: string | undefined,
): PluginCard | undefined {
  if (id === undefined || listedPlugin(listing, id) !== undefined) return undefined
  const [kind, appId] = id.split(":")
  if (kind !== offerPrefix || appId === undefined) return undefined
  return listing.cards.find((each) => each.id === cardId("app", appId))
}

export interface ChangeShown {
  readonly card: string
  readonly adding: boolean
  readonly updates?: true
  readonly words?: string
}

export function changeShown(
  listing: PluginsListing,
  { running, refused }: AppChanges,
): ChangeShown | undefined {
  if (running !== undefined) {
    const { appId, digest, change } = running
    if (digest === undefined) return undefined
    return change === "update"
      ? { card: cardId("app", appId), adding: true, updates: true }
      : { card: offerId({ appId, digest }), adding: true }
  }
  if (refused === undefined) return undefined
  const { appId, digest, change, gone, words } = refused
  const app = { card: cardId("app", appId), adding: false, words }
  if (change === "update") {
    const still = listedPlugin(listing, app.card)?.update?.digest === digest
    return gone && !still ? undefined : { ...app, updates: true }
  }
  if (digest === undefined || refused.installed) return app
  const card = offerId({ appId, digest })
  return addedPlugin(listing, card) ? undefined : { ...app, card }
}

export function shownPlugin(
  listing: PluginsListing,
  opened: string | undefined,
): PluginCard | undefined {
  if (opened === undefined) return undefined
  return listedPlugin(listing, opened) ?? addedPlugin(listing, opened)
}

export function isWhole(listing: PluginsListing): boolean {
  return listing.reading.length === 0 && listing.unread.length === 0
}

export type PluginsFocus = (
  { readonly kind: "heading" } | { readonly kind: "card"; readonly id: string }
) & { readonly onlyIfLost?: true }

export interface PluginsView {
  readonly opened?: string
  readonly adding?: string
  readonly focus?: PluginsFocus
}

export type PluginsViewEvent =
  | { readonly kind: "open"; readonly id: string }
  | { readonly kind: "add"; readonly id: string }
  | { readonly kind: "added"; readonly id: string }
  | { readonly kind: "back" }
  | { readonly kind: "gone" }
  | { readonly kind: "left" }

export function pluginsViewAfter(
  view: PluginsView,
  event: PluginsViewEvent,
): PluginsView {
  switch (event.kind) {
    case "open":
      return { opened: event.id, focus: { kind: "heading" } }
    case "add":
      return view.opened === undefined
        ? { adding: event.id }
        : { opened: view.opened, adding: event.id }
    case "added":
      return view.opened === undefined
        ? { focus: { kind: "card", id: event.id, onlyIfLost: true } }
        : { opened: event.id, focus: { kind: "heading", onlyIfLost: true } }
    case "back":
      return view.opened === undefined
        ? view
        : {
            ...(view.adding === undefined ? {} : { adding: view.adding }),
            focus: { kind: "card", id: view.opened },
          }
    case "gone":
      return view.opened === undefined
        ? view
        : { focus: { kind: "card", id: view.opened, onlyIfLost: true } }
    case "left":
      return view.opened === undefined ? view : {}
  }
}
