import { useSyncExternalStore } from "react"
import type { ArtifactKind } from "../workspace/model/artifacts"

export type Role = "edit" | "comment" | "view"
export type Reach = "anyone" | "link" | "invited" | "me"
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
export type DialogTab = "link" | "people" | "builders" | "versions"
export type BrowserPage =
  | "join"
  | "app"
  | "view"
  | "offline"
  | "removed"
  | "gone"
  | "full"
  | "remix"
  | "doc-join"
  | "doc"
  | "web-locked"
  | "web"
  | "sample"
export type CloudShelf = "published" | "live" | "copies"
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
}

export interface PublishedItem {
  readonly id: string
  readonly name: string
  readonly kind: "app" | "doc"
  readonly address: string
  readonly when: string
}

export interface CloudCopy {
  readonly id: string
  readonly name: string
  readonly kind: "document" | "spreadsheet" | "video" | "image" | "page"
  readonly from: string
  readonly megabytes: number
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

export type OpenTab = ArtifactTab | WebTab

export type Environment = "all" | "mac" | "box"

export interface MockState {
  readonly tabs: readonly OpenTab[]
  readonly front: string | null
  readonly beside: string | null
  readonly tabChat: boolean
  readonly tabEditing: boolean
  readonly chatGone: boolean
  readonly environment: Environment
  readonly onlyHere: Readonly<Record<string, boolean>>
  readonly bareSettings: boolean
  readonly settingsPage: string
  readonly scene: string
  readonly dialog: "app" | "doc" | "password" | null
  readonly step: PublishStep
  readonly tab: DialogTab
  readonly address: string
  readonly reach: Reach
  readonly together: boolean
  readonly remix: boolean
  readonly live: number
  readonly versions: readonly Version[]
  readonly takingDown: boolean
  readonly people: readonly Member[]
  readonly history: boolean
  readonly docRole: Role
  readonly docPeople: readonly Member[]
  readonly builders: readonly Member[]
  readonly draft: boolean
  readonly browser: BrowserPage | null
  readonly guest: string
  readonly published: readonly PublishedItem[]
  readonly paused: boolean
  readonly keepCopies: boolean
  readonly library: LibraryMode
  readonly copyOpen: boolean
  readonly docLive: boolean
  readonly cloud: CloudShelf | null
  readonly cloudCopies: readonly CloudCopy[]
  readonly sample: PublishedItem | null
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
  item("trip-planner", "Trip planner", "app", "2 h ago"),
  item("lisbon-notes", "Lisbon notes", "doc", "2 h ago"),
  item("sprint-board", "Sprint board", "app", "Monday"),
  item("standup-notes", "Standup notes", "doc", "Last week"),
  item("word-duel", "Word duel", "app", "2 weeks ago"),
  item("potluck", "Potluck sign-up", "app", "3 weeks ago"),
  item("reading-club", "Reading club", "doc", "Last month"),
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
): PublishedItem {
  return { id, name, kind, address: `${id}-saurav.nessa.page`, when }
}

function copy(
  id: string,
  name: string,
  kind: CloudCopy["kind"],
  megabytes: number,
): CloudCopy {
  return { id, name, kind, megabytes, from: "MacBook Pro" }
}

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
  tabChat: false,
  tabEditing: false,
  chatGone: false,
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
  takingDown: false,
  people,
  history: false,
  docRole: "edit",
  docPeople: [
    { id: "saurav", name: you, role: "owner", here: true },
    { id: "maya", name: "Maya", role: "edit", here: true },
    { id: "tom", name: "Tom", role: "comment", here: true, kind: "guest" },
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
  keepCopies: true,
  library: "normal",
  copyOpen: false,
  docLive: false,
  cloud: null,
  cloudCopies: [
    copy("lisbon-notes", "Lisbon notes", "document", 4),
    copy("research", "Adr and spec research", "document", 3),
    copy("cells", "Cells study sheet", "spreadsheet", 38),
    copy("panes", "Pane layout notes", "document", 5),
    copy("launch", "Launch clip", "video", 61),
    copy("photos", "Alfama flat", "image", 29),
  ],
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
  anyone: "Anyone, and search engines",
  link: "Anyone with the link",
  invited: "People I invite",
  me: "Only me",
}
