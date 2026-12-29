import {
  dayAt,
  inMemoryPublish,
  type PublishSeed,
} from "../../../publish/adapters/in-memory/in-memory-publish"
import type { HeldPage } from "../../../publish/adapters/in-memory/page-world"
import type {
  PageKind,
  PublishRules,
  PublishOffer,
  ReadyVersion,
} from "../../../publish/model/page"
import type { PageClash } from "../../../publish/model/clash"
import type { PagePerson } from "../../../publish/model/people"
import type { VisitDay } from "../../../publish/model/visits"
import { tripArtifacts } from "../../../workspace/sample"
import { LOCAL_GATEWAY_ID } from "../../../workspace/model/gateway-id"
import type { AccountKeyStanding, KeyDevice } from "../../model/account-key"
import type { ArtifactRef } from "../../model/artifact-ref"
import type { CopyState } from "../../model/copies"
import { CloudRefused } from "../../model/refusal"
import type { CloudSources } from "../../ui/cloud-sources"
import { askLasts, inMemoryAccountKey, sampleNumber } from "./in-memory-account-key"
import { inMemoryCopies, type CopySeed } from "./in-memory-copies"
import { inMemoryUsage } from "./in-memory-usage"
import type { StandInPorts, Weather } from "./stand-in"

const minute = 60_000
const hour = 60 * minute
const day = 24 * hour
const mebibyte = 1024 * 1024
const you = "Sam"
const ending = "-sam.nessa.page"
const mostPages = 10
const longestName = 30
const asleepComputer = "mac-mini"

interface Scene {
  readonly trip?: "unpublished" | "live" | "ready" | "down" | "clash" | "merged"
  readonly draft?: boolean
  readonly tripPrivate?: boolean
  readonly tripByLink?: boolean
  readonly waitingPerson?: boolean
  readonly building?: "here" | "not_here"
  readonly draftIsOld?: boolean
  readonly mergeFailed?: boolean
  readonly mergesQuietly?: boolean
  readonly full?: boolean
  readonly paid?: boolean
  readonly stopped?: "signed_out" | "paused"
  readonly pausedForEveryone?: boolean
  readonly key?:
    | "none"
    | "locked"
    | "asking"
    | "asked"
    | "servers"
    | "replaced"
    | "new_code"
    | "none_offered"
    | "locked_helped"
  readonly keeping?: boolean
  readonly notYours?: boolean
  readonly asleep?: boolean
  readonly unused?: boolean
  readonly notesPrivate?: boolean
  readonly notesCopy?: Exclude<CopyState, "off">
}

const otherDevices: readonly KeyDevice[] = [
  {
    deviceId: asleepComputer,
    name: "Mac mini",
    kind: "computer",
    here: false,
    opens: true,
    signedIn: true,
  },
  {
    deviceId: "phone",
    name: "iPhone",
    kind: "phone",
    here: false,
    opens: false,
    signedIn: true,
  },
]

const live: Scene = {}
const unpublished: Scene = { trip: "unpublished" }
const ready: Scene = { trip: "ready" }
const privateNotes: Scene = { notesPrivate: true }
const noCopies: Scene = { keeping: false, key: "none" }

const scenes = {
  "publish-chat": unpublished,
  "publish-new": unpublished,
  "publish-new-computer": { ...unpublished, key: "locked" },
  "publish-live": live,
  "publish-update": ready,
  "publish-versions": live,
  "publish-down": { trip: "down" },
  "publish-agent": unpublished,
  "publish-sign-in": { trip: "unpublished", stopped: "signed_out" },
  "people-list": live,
  "people-history": live,
  "doc-live": live,
  "doc-share": privateNotes,
  "build-builders": { draft: true, trip: "ready" },
  "build-draft": { draft: true, trip: "ready" },
  "build-merge": { trip: "clash" },
  "build-merge-quiet": { trip: "clash", mergesQuietly: true },
  "limits-usage": live,
  "limits-reached": { trip: "unpublished", full: true },
  "limits-paused": { trip: "unpublished", stopped: "paused" },
  "limits-paused-everyone": {
    trip: "unpublished",
    stopped: "paused",
    pausedForEveryone: true,
  },
  "limits-paid": { paid: true },
  "page-general": live,
  "page-delete": live,
  "page-visits": live,
  "page-doc": privateNotes,
  "library-all": live,
  "library-published": live,
  "library-synced": live,
  "library-asleep": { asleep: true },
  "library-copy": { asleep: true },
  "library-offer": noCopies,
  "library-password": noCopies,
  "library-offer-help": { ...noCopies, key: "none_offered" },
  "library-new-computer-help": { key: "locked_helped", asleep: true },
  "library-new-computer": { key: "locked", asleep: true },
  "library-approve": { key: "asked" },
  "app-unused": { unused: true },
  "app-unused-private": { unused: true, tripPrivate: true },
  "page-private": { tripPrivate: true },
  "page-by-link": { unused: true, tripByLink: true },
  "people-waiting": { tripPrivate: true, waitingPerson: true },
  "build-merged": { trip: "merged" },
  "build-member": { trip: "ready", building: "here" },
  "build-invited": { building: "not_here" },
  "build-draft-old": { trip: "ready", draft: true, draftIsOld: true },
  "build-merge-failed": { trip: "clash", mergeFailed: true },
  "library-copy-failed": { notesCopy: "failed" },
  "library-copy-waiting": { notesCopy: "waiting" },
  "library-asking": { key: "asking", asleep: true },
  "servers-allowed": { key: "servers" },
  "account-not-yours": { key: "servers", notYours: true },
  "key-replaced": { key: "replaced" },
  "key-new-code": { key: "new_code" },
} satisfies Record<string, Scene>

export const sampleCloudScenes: readonly string[] = Object.keys(scenes)

const weathers: Readonly<Record<string, Weather>> = {
  fine: { kind: "fine" },
  slow: { kind: "slow", ms: 1_500 },
  offline: { kind: "offline" },
  absent: { kind: "absent" },
  malformed: { kind: "malformed" },
  lost: { kind: "lost" },
  outage: { kind: "outage" },
  refused: { kind: "refused", refusal: { kind: "paused" } },
}

export const sampleCloudWeathers: readonly string[] = Object.keys(weathers)

const tripVersions = { unpublished: 3, live: 3, down: 3, ready: 4, clash: 4, merged: 5 }

export interface SampleCloudScene {
  readonly scene: Scene
  readonly weather: Weather
  readonly tripVersions: number
}

export function sampleCloudScene(search: string): SampleCloudScene | undefined {
  const query = new URLSearchParams(search)
  const name = query.get("cloud")
  if (name === null) return undefined
  const scene = picked<Scene>(scenes, name, "cloud")
  return {
    scene,
    weather: picked(weathers, query.get("cloudWeather") ?? "fine", "cloudWeather"),
    tripVersions: tripVersions[scene.trip ?? "live"],
  }
}

function picked<T>(table: Readonly<Record<string, T>>, name: string, query: string): T {
  const found = Object.hasOwn(table, name) ? table[name] : undefined
  if (found === undefined)
    throw new Error(
      `No sample is named ${query}=${name}. Pick one of: ${Object.keys(table).join(", ")}`,
    )
  return found
}

function stopOf({
  stopped,
  pausedForEveryone,
}: Scene): NonNullable<PublishSeed["stopped"]> {
  return stopped === "signed_out"
    ? { kind: "signed_out" }
    : { kind: "paused", ...(pausedForEveryone ? { forEveryone: true } : {}) }
}

export function sampleCloud(
  { scene, weather, tripVersions }: SampleCloudScene,
  given: StandInPorts,
  vaultHasCode?: () => boolean,
  keepCopy?: PublishSeed["keepCopy"],
): CloudSources {
  const ports: StandInPorts = { weather: () => weather, ...given }
  const now = ports.now()
  const paid = scene.paid ?? false
  const publish = inMemoryPublish(
    {
      you,
      ending,
      paid,
      ...(scene.stopped ? { stopped: stopOf(scene) } : {}),
      mostPages: paid ? null : mostPages,
      pages: publishedPages(scene, now),
      offers: offers(tripVersions),
      longestName,
      mergesQuietly: scene.mergesQuietly ?? false,
      ...(keepCopy ? { keepCopy } : {}),
    },
    ports,
  )
  const key = inMemoryAccountKey(
    accountKey(scene, now),
    ports,
    vaultHasCode,
    otherDevices,
  )
  const copies = inMemoryCopies(
    {
      keeping: scene.keeping ?? true,
      computers: [
        { computerId: LOCAL_GATEWAY_ID, name: "This Mac", here: true, awake: true },
        {
          computerId: asleepComputer,
          name: "Mac mini",
          here: false,
          awake: !scene.asleep,
        },
      ],
      artifacts: sampleCopies(scene, tripVersions, now),
    },
    key,
    ports,
  )
  return {
    publish,
    copies: scene.notYours
      ? { ...copies, standing: refusesOthers, change: refusesOthers }
      : copies,
    accountKey: scene.notYours ? { ...key, change: refusesOthers } : key,
    vaultHere: () => true,
    usage: inMemoryUsage(
      () => ({
        tier: paid ? "pro" : "free",
        publishing: scene.stopped === "paused" ? "paused" : "on",
        publishedPages: { used: publish.count(), most: paid ? null : mostPages },
        liveSeconds: { used: (12 * hour) / 1000, most: paid ? null : (20 * hour) / 1000 },
        storedBytes: {
          used: copies.isKeeping() ? 140 * mebibyte : 0,
          most: paid ? null : 250 * mebibyte,
        },
        readAt: ports.now(),
      }),
      [publish, copies],
      ports,
    ),
  }
}

async function refusesOthers(): Promise<never> {
  throw new CloudRefused({ kind: "not_your_account" })
}

const here = (artifactId: string): ArtifactRef => ({
  gatewayId: LOCAL_GATEWAY_ID,
  artifactId,
})

const openRules: PublishRules = {
  options: { copies: false, searchable: false },
  together: true,
  anyone: "edit",
}

function offers(tripVersions: number): readonly PublishOffer[] {
  const offer = (
    artifactId: string,
    name: string,
    kind: PageKind,
    addressName: string,
    version = 1,
  ): PublishOffer => ({
    artifact: here(artifactId),
    name,
    kind,
    version,
    address: { suggested: addressName, ending, longest: longestName },
    rules: openRules,
  })
  return [
    offer(tripArtifacts.trip, "Trip planner", "app", "trip-planner", tripVersions),
    offer(tripArtifacts.notes, "Lisbon notes", "doc", "lisbon-notes"),
    offer(tripArtifacts.sprint, "Sprint board", "app", "sprint-board"),
    offer(tripArtifacts.standup, "Standup notes", "doc", "standup-notes"),
    offer(tripArtifacts.duel, "Word duel", "app", "word-duel"),
    offer(tripArtifacts.potluck, "Potluck sign-up", "app", "potluck"),
    offer(tripArtifacts.reading, "Reading club", "doc", "reading-club"),
  ]
}

const owner: PagePerson = {
  personId: "you",
  name: you,
  role: "owner",
  state: "joined",
  here: true,
  revision: 1,
}

const person = (
  name: string,
  role: PagePerson["role"],
  more: Partial<PagePerson> = {},
): PagePerson => ({
  personId: name.toLowerCase(),
  name,
  role,
  state: "joined",
  here: true,
  revision: 1,
  ...more,
})

function publishedPages(scene: Scene, now: number): readonly HeldPage[] {
  const trip = scene.trip ?? "live"
  return [
    ...(trip === "unpublished" ? [] : [tripPage(scene, now)]),
    notesPage(scene, now),
    plainPage(tripArtifacts.sprint, "Sprint board", "app", "sprint-board", now - day, [
      owner,
      person("Maya", "edit", { here: false }),
    ]),
    plainPage(
      tripArtifacts.standup,
      "Standup notes",
      "doc",
      "standup-notes",
      now - 6 * day,
    ),
    plainPage(tripArtifacts.duel, "Word duel", "app", "word-duel", now - 14 * day),
    plainPage(tripArtifacts.potluck, "Potluck sign-up", "app", "potluck", now - 21 * day),
    plainPage(
      tripArtifacts.reading,
      "Reading club",
      "doc",
      "reading-club",
      now - 30 * day,
    ),
    ...(scene.full
      ? [
          plainPage(
            "wedding-seating",
            "Wedding seating",
            "app",
            "wedding-seating",
            now - 60 * day,
          ),
          plainPage(
            "moving-list",
            "Moving checklist",
            "doc",
            "moving-list",
            now - 61 * day,
          ),
          plainPage("quiz-night", "Quiz night", "app", "quiz-night", now - 90 * day),
          plainPage("bill-split", "Bill split", "app", "bill-split", now - 120 * day),
        ]
      : []),
  ]
}

function notesPage(scene: Scene, now: number): HeldPage {
  const held = plainPage(
    tripArtifacts.notes,
    "Lisbon notes",
    "doc",
    "lisbon-notes",
    now - 2 * hour,
    [
      owner,
      person("Maya", "edit"),
      person("Tom", "comment"),
      person("Priya", "edit"),
      person("Ken", "comment"),
      person("Rita", "view"),
    ],
  )
  return scene.notesPrivate
    ? {
        ...held,
        page: {
          ...held.page,
          ...privateAt("https://nessa.page/p/k7x2m9qp4t3w#lisbon-notes"),
        },
      }
    : held
}

function plainPage(
  artifactId: string,
  name: string,
  kind: PageKind,
  addressName: string,
  at: number,
  people: readonly PagePerson[] = [owner],
): HeldPage {
  return {
    page: {
      pageId: `page-${addressName}`,
      artifact: here(artifactId),
      name,
      kind,
      url: `https://${addressName}${ending}`,
      state: "live",
      access: "public",
      options: openRules.options,
      together: { on: true, anyone: "edit", change: 1 },
      change: 1,
      yourRole: "owner",
      serversCanRead: true,
    },
    releases: [
      { releaseId: `${addressName}-1`, version: 1, what: "First version", by: you, at },
    ],
    liveId: `${addressName}-1`,
    newest: { version: 1, what: "First version", at },
    people,
    clash: null,
    contents: [],
    visits: visits(at, [4]),
    refuses: [],
  }
}

function tripPage(scene: Scene, now: number): HeldPage {
  const base = plainPage(
    tripArtifacts.trip,
    "Trip planner",
    "app",
    "trip-planner",
    now - 29 * day,
    tripPeople(scene),
  )
  const mine: ReadyVersion = { version: 4, what: "Total cost per person", at: now }
  const last: ReadyVersion = {
    version: 3,
    what: "Added who books what",
    at: now - 2 * hour,
  }
  const draft = {
    releaseId: "trip-planner-draft",
    artifact: here(tripArtifacts.trip),
    version: 4,
    by: you,
    atMs: now - 5 * minute,
    url: `https://draft-trip-planner${ending}`,
    over: scene.draftIsOld ? "trip-planner-2" : "trip-planner-3",
  }
  const clash = scene.trip === "clash" || scene.trip === "merged"
  const newest =
    scene.trip === "merged"
      ? { version: 5, what: "Both changes together", at: now }
      : scene.trip === "ready" || clash
        ? mine
        : last
  const { artifact, ...away } = base.page
  return {
    ...base,
    page: {
      ...away,
      ...(scene.building === "not_here" || !artifact ? {} : { artifact }),
      state: scene.trip === "down" ? "down" : "live",
      change: 6,
      yourRole: scene.building ? "build" : "owner",
      ...(scene.tripPrivate
        ? privateAt("https://nessa.page/p/k3v9x2m7#trip-planner")
        : {}),
      ...(scene.tripByLink ? byLink : {}),
      ...(scene.draft ? { draft } : {}),
    },
    releases: [
      ...(clash
        ? [
            {
              releaseId: "trip-planner-4",
              what: "A map of the flat",
              by: "Maya",
              at: now - hour,
            },
          ]
        : []),
      { releaseId: "trip-planner-3", version: 3, what: last.what, by: you, at: last.at },
      {
        releaseId: "trip-planner-2",
        version: 2,
        what: "Votes on every idea",
        by: "Maya",
        at: now - day,
      },
      {
        releaseId: "trip-planner-1",
        version: 1,
        what: "First version",
        by: you,
        at: now - 29 * day,
      },
    ],
    liveId: clash ? "trip-planner-4" : "trip-planner-3",
    newest,
    clash: clash ? tripClash(scene, now, mine) : null,
    contents: scene.unused
      ? []
      : [
          { copyId: "copy-3", atMs: now - hour },
          { copyId: "copy-2", atMs: now - day, by: "Maya" },
          { copyId: "copy-1", atMs: now - 3 * day },
        ],
    visits: visits(
      now,
      [
        46, 38, 51, 29, 18, 22, 34, 12, 9, 14, 21, 17, 8, 11, 6, 9, 13, 7, 4, 10, 12, 5,
        3, 8, 6, 2, 4, 7, 3, 1,
      ],
    ),
    refuses: scene.building ? refusedToBuilder : [],
  }
}

const refusedToBuilder: HeldPage["refuses"] = [
  "make_public",
  "make_link_only",
  "make_private",
  "renew_link",
  "set_options",
  "set_together",
  "go_back_to_content",
  "take_down",
  "delete",
  "invite",
  "set_role",
  "remove_person",
  "let_servers_read",
]

function tripPeople(scene: Scene): readonly PagePerson[] {
  if (scene.building)
    return [person("Maya", "owner"), { ...owner, role: "build" }, person("Tom", "edit")]
  return [
    owner,
    person("Maya", scene.draft ? "build" : "edit"),
    person("Tom", "edit"),
    scene.waitingPerson
      ? person("Priya", "edit", {
          state: "waiting_for_key",
          here: false,
          checkCode: "7319",
        })
      : person("Priya", "comment", {
          state: "invited",
          here: false,
          email: "priya@example.com",
        }),
  ]
}

const linkOnlyAddress = "https://7fk2q9xw4c3m8r6t.nessa.page"

const byLink: Partial<HeldPage["page"]> = {
  access: "link",
  url: linkOnlyAddress,
  link: `${linkOnlyAddress}/_nessa/link/Zk3v9x2m7QpT4wLbN8sYcA#key=mO4T0dJ8lYxq2cV7nB1rKsWfZaEu5hGt3iPjL6vX9wQ`,
  options: { copies: false, searchable: false },
  serversCanRead: false,
}

const privateAt = (url: string): Partial<HeldPage["page"]> => ({
  access: "private",
  url,
  together: { on: true, change: 1 },
  serversCanRead: false,
})

function tripClash(scene: Scene, now: number, mine: ReadyVersion): PageClash {
  return {
    change: 1,
    theirs: { what: "A map of the flat", personId: "maya", by: "Maya", at: now - hour },
    yours: {
      ...(mine.what === undefined ? {} : { what: mine.what }),
      personId: "you",
      at: mine.at,
    },
    merge:
      scene.trip === "merged"
        ? { kind: "merged", version: 5 }
        : { kind: scene.mergeFailed ? "failed" : "not_started" },
  }
}

function visits(from: number, counts: readonly number[]): readonly VisitDay[] {
  return counts.map((opens, ago) => ({
    day: dayAt(from - ago * day),
    opens,
  }))
}

function sampleCopies(
  scene: Scene,
  tripVersion: number,
  now: number,
): readonly CopySeed[] {
  const own = (
    artifactId: string,
    name: string,
    kind: "page" | "document",
    ago: number,
    state?: CopySeed["state"],
    version = 1,
  ): CopySeed =>
    copy(here(artifactId), LOCAL_GATEWAY_ID, name, kind, now - ago, state, version)
  const away = (id: string, name: string, kind: "page" | "document", ago: number) =>
    copy(
      { gatewayId: asleepComputer, artifactId: id },
      asleepComputer,
      name,
      kind,
      now - ago,
    )
  return [
    own(
      tripArtifacts.trip,
      "trip-planner.html",
      "page",
      2 * minute,
      undefined,
      tripVersion,
    ),
    own(tripArtifacts.notes, "lisbon-notes.md", "document", 3 * minute, scene.notesCopy),
    own(tripArtifacts.sprint, "sprint-board.html", "page", day),
    own(tripArtifacts.standup, "standup-notes.md", "document", 6 * day),
    own(tripArtifacts.duel, "word-duel.html", "page", 14 * day, "only_here"),
    own(tripArtifacts.potluck, "potluck-sign-up.html", "page", 21 * day),
    own(tripArtifacts.reading, "reading-club.md", "document", 30 * day),
    away("7a1bbc20a1b2c3d4e5f60718293a4b5c", "tax-checklist.md", "document", 3 * hour),
    away("7a1bbc21a1b2c3d4e5f60718293a4b5c", "garden-plan.html", "page", 2 * day),
    away("7a1bbc22a1b2c3d4e5f60718293a4b5c", "recipe-box.md", "document", 9 * day),
  ]
}

function copy(
  artifact: ArtifactRef,
  computerId: string,
  name: string,
  kind: "page" | "document",
  copiedAt: number,
  state?: CopySeed["state"],
  version = 1,
): CopySeed {
  const title = name.replace(/\.\w+$/, "").replaceAll("-", " ")
  return {
    artifact,
    row: {
      computerId,
      name,
      kind,
      mimeType: kind === "page" ? "text/html" : "text/markdown",
      version,
      copiedAt,
    },
    text:
      kind === "page"
        ? `<!doctype html>\n<title>${title}</title>\n<h1>${title}</h1>\n`
        : `# ${title}\n\nA copy kept in Nessa Cloud.\n`,
    ...(state ? { state } : {}),
  }
}

function accountKey(scene: Scene, now: number): AccountKeyStanding {
  const devices = ["Mac mini", "Sam’s phone"]
  switch (scene.key) {
    case "none":
      return { kind: "none" }
    case "none_offered":
      return { kind: "none", nessaHelps: false }
    case "locked_helped":
      return { kind: "locked", version: 1, devices, nessaHelps: true }
    case "locked":
      return { kind: "locked", version: 1, devices }
    case "asking":
      return {
        kind: "waiting",
        version: 1,
        requestId: "request-1",
        devices,
        number: sampleNumber,
        confirmed: false,
        until: now + askLasts,
      }
    case "replaced":
      return { kind: "replaced", version: 2 }
    case "new_code":
      return { kind: "open", servers: "only_me", requests: [], codeWaits: true }
    case "asked":
    case "servers":
    case undefined:
      return {
        kind: "open",
        servers: scene.key === "servers" ? "servers" : "only_me",
        requests:
          scene.key === "asked"
            ? [
                {
                  requestId: "request-1",
                  name: "Sam’s new laptop",
                  number: sampleNumber,
                  at: now - minute,
                  until: now + askLasts,
                },
              ]
            : [],
      }
  }
}
