import {
  notesArtifactId,
  paneNotesId,
  sharedIds,
  stormReportId,
  tripArtifactId,
} from "./sample-ids"
import { useSyncExternalStore } from "react"
import type { ArtifactKind } from "../workspace/model/artifacts"

export type Role = "edit" | "comment" | "view"
export type Reach = "link" | "invited"
export type PublishStep =
  | "new"
  | "publishing"
  | "live"
  | "down"
  | "signin"
  | "full"
  | "paused"
  | "behind"
  | "merging"
  | "merged"
export type DialogTab = "link" | "people"
export type PageTab = "general" | "people" | "visits" | "versions" | "builders"
export type BrowserPage =
  | "join"
  | "app"
  | "view"
  | "offline"
  | "removed"
  | "gone"
  | "home"
  | "full"
  | "remix"
  | "doc-invite"
  | "doc-wait"
  | "doc-public"
  | "doc-denied"
  | "doc-removed"
  | "doc"
  | "web-locked"
  | "web"
  | "sample"
export type Where = "any" | "published" | "synced" | "here"
export type LibraryTab = "recents" | "artifacts" | "projects"
export type LibraryMode = "normal" | "asleep" | "locked"

export interface Version {
  readonly n: number
  readonly what: string
  readonly by: string
  readonly when: string
}

export interface Member {
  readonly id: string
  readonly name: string
  readonly role: Role | "owner"
  readonly here: boolean
  readonly kind?: "agent" | "guest"
  readonly invited?: boolean
}

export interface PublishedItem {
  readonly id: string
  readonly name: string
  readonly kind: "app" | "doc"
  readonly address: string
  readonly when: string
  readonly artifactId: string
}

export interface ArtifactTab {
  readonly id: string
  readonly kind: ArtifactKind
  readonly title: string
  readonly sessionId: string
}

export interface WebTab {
  readonly id: string
  readonly kind: "web"
  readonly title: string
  readonly page: string
}

export interface NewTab {
  readonly id: string
  readonly kind: "new"
  readonly title: string
  readonly picking: boolean
}

export type OpenTab = ArtifactTab | WebTab | NewTab

export interface OwnFolder {
  readonly id: string
  readonly name: string
  readonly place: string
  readonly holds: readonly string[]
}

export type Environment = "all" | "mac" | "box"

export interface MockState {
  readonly tabs: readonly OpenTab[]
  readonly front: string | null
  readonly beside: string | null
  readonly opened: number
  readonly tabChat: boolean
  readonly tabEditing: boolean
  readonly chatGone: boolean
  readonly made: readonly string[]
  readonly folders: readonly OwnFolder[]
  readonly folder: string | null
  readonly naming: string | null
  readonly page: string | null
  readonly plugin: string | null
  readonly plugins: readonly string[]
  readonly pluginAsks: Readonly<Record<string, boolean>>
  readonly pageTab: PageTab
  readonly environment: Environment
  readonly onlyHere: Readonly<Record<string, boolean>>
  readonly bareSettings: boolean
  readonly settingsPage: string
  readonly scene: string
  readonly dialog:
    | "app"
    | "doc"
    | "password"
    | "approve"
    | "approve-server"
    | "unlock"
    | "cloud-agent"
    | null
  readonly step: PublishStep
  readonly tab: DialogTab
  readonly address: string
  readonly reach: Reach
  readonly together: boolean
  readonly remix: boolean
  readonly live: number
  readonly versions: readonly Version[]
  readonly people: readonly Member[]
  readonly history: boolean
  readonly docRole: Role
  readonly docPublic: boolean
  readonly docAddress: string
  readonly docAsk: "public" | "private" | null
  readonly docServers: boolean | null
  readonly serversUnlock: boolean
  readonly docPeople: readonly Member[]
  readonly builders: readonly Member[]
  readonly draft: boolean
  readonly browser: BrowserPage | null
  readonly guest: string
  readonly published: readonly PublishedItem[]
  readonly paused: boolean
  readonly paid: boolean
  readonly deleting: string | null
  readonly erased: readonly string[]
  readonly keepCopies: boolean
  readonly library: LibraryMode
  readonly copyOpen: boolean
  readonly docLive: boolean
  readonly where: Where
  readonly libraryTab: LibraryTab
  readonly unsynced: readonly string[]
  readonly sample: string | null
}

export const you = "Saurav"

const versions: readonly Version[] = [
  { n: 3, what: "Added who books what", by: you, when: "2 h ago" },
  { n: 2, what: "Votes on every idea", by: "Maya", when: "Yesterday" },
  { n: 1, what: "First version", by: you, when: "Sunday" },
]

export const nextVersion: Version = {
  n: 4,
  what: "Total cost per person",
  by: you,
  when: "Just now",
}

const people: readonly Member[] = [
  { id: "saurav", name: you, role: "owner", here: true },
  { id: "maya", name: "Maya", role: "edit", here: true },
  { id: "tom", name: "Tom", role: "edit", here: true, kind: "guest" },
  { id: "priya", name: "Priya", role: "comment", here: false, kind: "guest" },
  { id: "agent", name: "Your agent", role: "edit", here: true, kind: "agent" },
]

const publishedSeven: readonly PublishedItem[] = [
  item("trip-planner", "Trip planner", "app", "2 h ago", tripArtifactId),
  item("lisbon-notes", "Lisbon notes", "doc", "2 h ago", notesArtifactId),
  item("sprint-board", "Sprint board", "app", "Monday", sharedIds.sprint),
  item("standup-notes", "Standup notes", "doc", "Last week", sharedIds.standup),
  item("word-duel", "Word duel", "app", "2 weeks ago", sharedIds.duel),
  item("potluck", "Potluck sign-up", "app", "3 weeks ago", sharedIds.potluck),
  item("reading-club", "Reading club", "doc", "Last month", sharedIds.reading),
]

const older: readonly PublishedItem[] = [
  item("wedding-seating", "Wedding seating", "app", "2 months ago"),
  item("moving-list", "Moving checklist", "doc", "2 months ago"),
  item("quiz-night", "Quiz night", "app", "3 months ago"),
]

function item(
  id: string,
  name: string,
  kind: PublishedItem["kind"],
  when: string,
  artifactId = id,
): PublishedItem {
  return { id, name, kind, address: `${id}-saurav.nessa.page`, when, artifactId }
}

const privateIds = { app: "q3v8n5wd2r7h", doc: "k7x2m9qp4t3w" } as const
export const privateAddressOf = (kind: PublishedItem["kind"], name: string) =>
  `nessa.page/p/${privateIds[kind]}#${name || "your-app"}`
export const privateHostOf = (kind: PublishedItem["kind"]) =>
  `${privateIds[kind]}.nessa.page`
export const publishLimit = 10
export const hoursLimit = 20
export const megabytesLimit = 500

export const liveApps = [
  { id: "trip-planner", when: "3 here now", hours: 9, people: ["Saurav", "Maya", "Tom"] },
  { id: "sprint-board", when: "Yesterday", hours: 3, people: ["Saurav", "Maya"] },
] as const

export const initial: MockState = {
  tabs: [],
  front: null,
  beside: null,
  opened: 0,
  tabChat: false,
  tabEditing: false,
  chatGone: false,
  made: [],
  folders: [],
  folder: null,
  naming: null,
  page: null,
  plugin: null,
  plugins: ["student", "github"],
  pluginAsks: {},
  pageTab: "general",
  environment: "all",
  onlyHere: {},
  bareSettings: false,
  settingsPage: "accounts",
  scene: "publish-chat",
  dialog: null,
  step: "new",
  tab: "link",
  address: "trip-planner",
  reach: "link",
  together: true,
  remix: false,
  live: 3,
  versions,
  people,
  history: false,
  docRole: "edit",
  docPublic: false,
  docAddress: "lisbon-notes",
  docAsk: null,
  docServers: null,
  serversUnlock: false,
  docPeople: [
    { id: "saurav", name: you, role: "owner", here: true },
    { id: "maya", name: "Maya", role: "edit", here: true },
    { id: "tom", name: "Tom", role: "comment", here: true },
    { id: "priya", name: "Priya", role: "edit", here: true },
    { id: "ken", name: "Ken", role: "comment", here: true },
    { id: "rita", name: "Rita", role: "view", here: true },
  ],
  builders: [
    { id: "saurav", name: you, role: "owner", here: true },
    { id: "maya", name: "Maya", role: "edit", here: true },
  ],
  draft: false,
  browser: null,
  guest: "",
  published: publishedSeven,
  paused: false,
  paid: false,
  deleting: null,
  erased: [],
  keepCopies: true,
  library: "normal",
  copyOpen: false,
  docLive: false,
  where: "any",
  libraryTab: "recents",
  unsynced: [paneNotesId, stormReportId],
  sample: null,
}

export const fullShelf: readonly PublishedItem[] = [
  ...publishedSeven.filter((each) => each.id !== "trip-planner"),
  ...older,
  item("bill-split", "Bill split", "app", "4 months ago"),
]

let state = initial
const listeners = new Set<() => void>()

export function mockState(): MockState {
  return state
}

export function setMock(change: Partial<MockState>): void {
  state = { ...state, ...change }
  for (const listener of listeners) listener()
}

export function onMock(listener: () => void): () => void {
  listeners.add(listener)
  return () => listeners.delete(listener)
}

export function useMock<T>(select: (state: MockState) => T): T {
  return useSyncExternalStore(onMock, () => select(state))
}

export const isLive = (each: MockState) =>
  each.step === "live" ||
  each.step === "behind" ||
  each.step === "merging" ||
  each.step === "merged"

export const newest = (each: MockState) => each.versions[0]?.n ?? 1

export const addressOf = (name: string) => `${name || "your-app"}-saurav.nessa.page`

export const roleNames: Readonly<Record<Role, string>> = {
  edit: "Can edit",
  comment: "Can comment",
  view: "Can view",
}

export const reachNames: Readonly<Record<Reach, string>> = {
  link: "Anyone with the link",
  invited: "Only people you add",
}
