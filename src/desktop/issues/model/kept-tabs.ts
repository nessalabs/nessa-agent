import type { FilePart } from "../../workspace/model/transcript"
import { parkedKey, type ParkedTab } from "./parked-tabs"
import {
  arrivingTab,
  browserTabId,
  close,
  leadTab,
  taskTabId,
  viewTabId,
  type ProjectTab,
  type ProjectTabs,
} from "./project-tabs"
import type { PinnedSpaces } from "./pinned-spaces"
import { heldBack, letIn, onceAnywhere, type WaitingTab } from "./waiting-tabs"

export interface OpenTabs {
  readonly projects: Readonly<Record<string, ProjectTabs>>
  readonly parked: readonly ParkedTab[]
  readonly waiting: readonly WaitingTab[]
  readonly pinned: PinnedSpaces
  readonly opened: number
}

export const nothingKept: OpenTabs = {
  projects: {},
  parked: [],
  waiting: [],
  pinned: [],
  opened: 0,
}

const mostWaiting = 200

type Fields = Readonly<Record<string, unknown>>

function toKeep(tab: ProjectTab): Fields | null {
  switch (tab.kind) {
    case "browser": {
      if (tab.private === true || tab.url === "") return null
      const { kind, id, title, origin, cloud } = tab
      return { kind, id, url: cloud ?? tab.url, title, origin, cloud }
    }
    case "tasks":
      return { kind: tab.kind, page: tab.page }
    case "task":
      return { kind: tab.kind, issueId: tab.issueId }
    case "chat":
      return { kind: tab.kind, sessionId: tab.sessionId }
    case "artifact": {
      const { kind, gatewayId, sessionId, file } = tab
      return { kind, gatewayId, sessionId, file }
    }
    case "view":
      return { kind: tab.kind, appId: tab.appId, at: tab.at, title: tab.title }
    case "chats":
    case "artifacts":
    case "handoffs":
    case "history":
    case "workflows":
    case "bookmarks":
      return { kind: tab.kind }
    case "terminal":
    case "new":
      return null
  }
}

export function keptText({ waiting, pinned, opened, ...open }: OpenTabs): string {
  const { projects, parked } = letIn(open, waiting.slice(-mostWaiting))
  const aside = parked.flatMap(({ project, tab }) => {
    const kept = toKeep(tab)
    return kept ? [{ place: project, tab: kept }] : []
  })
  const holding = new Set(aside.map(({ place }) => place))
  const places = Object.entries(projects).flatMap(([place, all]) => {
    const kept = all.tabs
      .filter((tab) => toKeep(tab) === null)
      .reduce((left, tab) => close(left, tab.id), all)
    if (kept.tabs.length === 0 && !holding.has(place)) return []
    const front = kept.tabs.findIndex((tab) => tab.id === kept.front)
    return [{ place, front, tabs: kept.tabs.map(toKeep) }]
  })
  const left = new Set(places.map(({ place }) => place))
  return JSON.stringify({
    places,
    parked: aside,
    pinned: pinned.filter((space) => left.has(space)),
    opened,
  })
}

function fieldsOf(value: unknown): Fields {
  return typeof value === "object" && value !== null && !Array.isArray(value)
    ? (value as Fields)
    : {}
}

function field(from: Fields, name: string): unknown {
  return Object.hasOwn(from, name) ? from[name] : undefined
}

function textIn(from: Fields, name: string): string | undefined {
  const value = field(from, name)
  return typeof value === "string" ? value : undefined
}

function listIn(from: Fields, name: string): readonly unknown[] {
  const value = field(from, name)
  return Array.isArray(value) ? value : []
}

const pageNumber = (id: string): number => Number(/^web:(\d{1,15})$/.exec(id)?.[1] ?? 0)

function pageIn(from: Fields): ProjectTab | null {
  const url = textIn(from, "url")
  const seq = pageNumber(textIn(from, "id") ?? "")
  if (!url || seq === 0) return null
  const origin = textIn(from, "origin")
  const cloud = textIn(from, "cloud")
  return {
    kind: "browser",
    id: browserTabId(seq),
    url,
    title: textIn(from, "title") ?? null,
    ...(origin === undefined ? {} : { origin }),
    ...(cloud === undefined ? {} : { cloud }),
  }
}

function fileIn(from: Fields): FilePart | null {
  const artifactId = textIn(from, "artifactId")
  const name = textIn(from, "name")
  const digest = textIn(from, "digest")
  const mediaType = textIn(from, "mediaType")
  const title = textIn(from, "title")
  const version = field(from, "version")
  const size = field(from, "size")
  if (
    !artifactId ||
    name === undefined ||
    digest === undefined ||
    mediaType === undefined ||
    typeof version !== "number" ||
    typeof size !== "number"
  )
    return null
  return {
    kind: "file",
    artifactId,
    version,
    name,
    ...(title === undefined ? {} : { title }),
    digest,
    mediaType,
    size,
  }
}

function artifactIn(from: Fields): ProjectTab | null {
  const gatewayId = textIn(from, "gatewayId")
  const sessionId = textIn(from, "sessionId")
  const file = fileIn(fieldsOf(field(from, "file")))
  if (!gatewayId || !file) return null
  return arrivingTab({
    kind: "artifact",
    artifact: { gatewayId, file, ...(sessionId ? { sessionId } : {}) },
  })
}

function viewIn(from: Fields): ProjectTab | null {
  const appId = textIn(from, "appId")
  const title = textIn(from, "title")
  if (!appId || title === undefined) return null
  const view = { appId, at: textIn(from, "at") ?? null, title }
  return { kind: "view", id: viewTabId(view), ...view }
}

function tabIn(value: unknown): ProjectTab | null {
  const from = fieldsOf(value)
  const kind = textIn(from, "kind")
  switch (kind) {
    case "browser":
      return pageIn(from)
    case "tasks":
      return { kind, id: kind, page: textIn(from, "page") ?? null }
    case "task": {
      const issueId = textIn(from, "issueId")
      return issueId ? { kind, id: taskTabId(issueId), issueId } : null
    }
    case "chat": {
      const sessionId = textIn(from, "sessionId")
      return sessionId ? arrivingTab({ kind, sessionId }) : null
    }
    case "artifact":
      return artifactIn(from)
    case "view":
      return viewIn(from)
    case "chats":
      return { kind, id: kind, peek: null }
    case "artifacts":
      return { kind, id: kind }
    case "handoffs":
      return { kind, id: kind }
    case "history":
      return { kind, id: kind }
    case "workflows":
      return { kind, id: kind }
    case "bookmarks":
      return { kind, id: kind }
    default:
      return null
  }
}

function readable(value: unknown): ProjectTab | null {
  try {
    return tabIn(value)
  } catch {
    return null
  }
}

export function tabsKept(text: string | null): OpenTabs {
  if (text === null) return nothingKept
  let read: Fields
  try {
    read = fieldsOf(JSON.parse(text))
  } catch {
    return nothingKept
  }
  const taken = new Set<string>()
  const last = field(read, "opened")
  let opened = Number.isSafeInteger(last) ? Math.max(0, last as number) : 0
  const take = (place: string, value: unknown): ProjectTab | null => {
    const tab = readable(value)
    if (tab === null) return null
    const key = onceAnywhere(tab) ? tab.id : parkedKey(place, tab.id)
    if (taken.has(key)) return null
    taken.add(key)
    opened = Math.max(opened, pageNumber(tab.id))
    return tab
  }
  const projects = new Map<string, ProjectTabs>()
  for (const each of listIn(read, "places")) {
    const from = fieldsOf(each)
    const place = textIn(from, "place")
    if (!place || projects.has(place)) continue
    const tabs = listIn(from, "tabs").map((tab) => take(place, tab))
    const at = field(from, "front")
    const front = typeof at === "number" ? tabs[at]?.id : undefined
    projects.set(place, {
      tabs: tabs.filter((tab) => tab !== null),
      front: front ?? leadTab,
    })
  }
  const parked = listIn(read, "parked").flatMap((each): ParkedTab[] => {
    const from = fieldsOf(each)
    const project = textIn(from, "place")
    const tab = project ? take(project, field(from, "tab")) : null
    if (!project || !tab) return []
    if (!projects.has(project)) projects.set(project, { tabs: [], front: leadTab })
    return [{ key: parkedKey(project, tab.id), project, tab }]
  })
  const { open, waiting } = heldBack({ projects: Object.fromEntries(projects), parked })
  return {
    ...open,
    waiting,
    pinned: [
      ...new Set(
        listIn(read, "pinned").filter(
          (space): space is string => typeof space === "string" && projects.has(space),
        ),
      ),
    ],
    opened,
  }
}
