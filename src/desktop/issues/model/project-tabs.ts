import { encodeId } from "../../model/id-encoding"
import {
  firstArtifactChoices,
  type ArtifactChoices,
} from "../../workspace/model/chat-details"
import { artifactIdentity, type ArtifactKey } from "../../workspace/model/artifacts"
import type { ChatFate } from "../../workspace/model/session-lifecycle"
import type { FilePart } from "../../workspace/model/transcript"

export const leadTab = "lead"

export type ProjectTab =
  | { readonly kind: "tasks"; readonly id: "tasks"; readonly page: string | null }
  | { readonly kind: "task"; readonly id: string; readonly issueId: string }
  | { readonly kind: "chats"; readonly id: "chats"; readonly peek: string | null }
  | { readonly kind: "artifacts"; readonly id: "artifacts" }
  | { readonly kind: "handoffs"; readonly id: "handoffs" }
  | { readonly kind: "history"; readonly id: "history" }
  | { readonly kind: "workflows"; readonly id: "workflows" }
  | { readonly kind: "bookmarks"; readonly id: "bookmarks" }
  | { readonly kind: "chat"; readonly id: string; readonly sessionId: string }
  | { readonly kind: "terminal"; readonly id: string; readonly terminalId: string }
  | BrowserTab
  | ArtifactTab
  | ViewTab
  | { readonly kind: "new"; readonly id: string; readonly query: string }

export interface BrowserTab {
  readonly kind: "browser"
  readonly id: string
  readonly url: string
  readonly title: string | null
  readonly private?: boolean
  readonly origin?: string
  readonly cloud?: string
}

export interface AppView {
  readonly appId: string
  readonly at: string | null
  readonly title: string
}

export interface ViewTab extends AppView {
  readonly kind: "view"
  readonly id: string
}

export interface OpenedArtifact {
  readonly gatewayId: string
  readonly sessionId?: string
  readonly file: FilePart
}

export interface ArtifactTab extends OpenedArtifact {
  readonly kind: "artifact"
  readonly id: string
  readonly choices: ArtifactChoices
  readonly chat: ArtifactChat
  readonly gone: boolean
}

export interface ArtifactChat {
  readonly sessionId: string | null
  readonly shown: boolean
  readonly fate: ChatFate | null
}

export type ChatStanding = "there" | "deleted" | "unlisted" | "unknown"

export type NewTabChoice =
  | { readonly kind: "lead" }
  | { readonly kind: "tasks" }
  | { readonly kind: "chats" }
  | { readonly kind: "artifacts" }
  | { readonly kind: "handoffs" }
  | { readonly kind: "workflows" }
  | { readonly kind: "chat"; readonly sessionId: string }
  | { readonly kind: "terminal"; readonly terminalId: string }
  | { readonly kind: "browser"; readonly url: string }
  | { readonly kind: "view"; readonly view: AppView }

export interface ProjectTabs {
  readonly tabs: readonly ProjectTab[]
  readonly front: string
}

export const noTabs: ProjectTabs = { tabs: [], front: leadTab }

export const taskTabId = (issueId: string) => `task:${issueId}`
export const chatTabId = (sessionId: string) => `chat:${sessionId}`
export const terminalTabId = (terminalId: string) => `terminal:${terminalId}`
export const browserTabId = (seq: number) => `web:${seq}`
export const artifactTabId = (key: ArtifactKey) => `artifact:${artifactIdentity(key)}`
export const viewTabId = ({ appId, at }: AppView) =>
  `view:${encodeURIComponent(appId)}:${at === null ? "" : `at:${encodeId(at)}`}`
export const newTabId = (seq: number) => `new:${seq}`

export function frontTab(state: ProjectTabs): ProjectTab | null {
  return state.tabs.find((tab) => tab.id === state.front) ?? null
}

export function shownFront(state: ProjectTabs, leadless: boolean): ProjectTab | null {
  return frontTab(state) ?? (leadless ? (state.tabs.at(-1) ?? null) : null)
}

function has(state: ProjectTabs, id: string): boolean {
  return state.tabs.some((tab) => tab.id === id)
}

function ensure(state: ProjectTabs, tab: ProjectTab): ProjectTabs {
  return has(state, tab.id) ? state : { ...state, tabs: [...state.tabs, tab] }
}

function withTasks(state: ProjectTabs, page: string | null): ProjectTabs {
  const tasks: ProjectTab = { kind: "tasks", id: "tasks", page }
  const tabs = has(state, "tasks")
    ? state.tabs.map((tab) => (tab.id === "tasks" ? tasks : tab))
    : [...state.tabs, tasks]
  return { tabs, front: "tasks" }
}

export function neighbourOf(tabs: readonly ProjectTab[], id: string): string {
  const at = tabs.findIndex((tab) => tab.id === id)
  if (at < 0) return leadTab
  return tabs[at + 1]?.id ?? tabs[at - 1]?.id ?? leadTab
}

export function select(state: ProjectTabs, id: string): ProjectTabs {
  if (id !== leadTab && !has(state, id)) return state
  return state.front === id ? state : { ...state, front: id }
}

export function moveTab(state: ProjectTabs, id: string, index: number): ProjectTabs {
  const from = state.tabs.findIndex((tab) => tab.id === id)
  if (from < 0) return state
  const to = Math.max(0, Math.min(state.tabs.length - 1, index))
  if (to === from) return state
  const rest = state.tabs.filter((tab) => tab.id !== id)
  return { ...state, tabs: [...rest.slice(0, to), state.tabs[from], ...rest.slice(to)] }
}

export function toLead(state: ProjectTabs): ProjectTabs {
  return select(state, leadTab)
}

export function chatsPeek(state: ProjectTabs): string | null {
  const chats = state.tabs.find((tab) => tab.kind === "chats")
  return chats?.kind === "chats" ? chats.peek : null
}

export function peekChat(state: ProjectTabs, sessionId: string | null): ProjectTabs {
  if (state.front !== "chats" || chatsPeek(state) === sessionId) return state
  return {
    ...state,
    tabs: state.tabs.map((tab) =>
      tab.kind === "chats" ? { ...tab, peek: sessionId } : tab,
    ),
  }
}

export interface ChatPick {
  readonly sessionId: string
  readonly lead: boolean
  readonly inTab: boolean
}

export function pickChat(from: ProjectTabs, pick: ChatPick): ProjectTabs {
  if (from.front !== "chats") return from
  const state = pick.inTab ? from : peekChat(from, null)
  if (pick.lead) return pick.inTab ? state : toLead(state)
  const id = chatTabId(pick.sessionId)
  if (has(state, id)) return pick.inTab ? state : select(state, id)
  const chat: ProjectTab = { kind: "chat", id, sessionId: pick.sessionId }
  const at = state.tabs.findIndex((tab) => tab.id === "chats")
  if (pick.inTab)
    return {
      ...state,
      tabs: [...state.tabs.slice(0, at + 1), chat, ...state.tabs.slice(at + 1)],
    }
  return { tabs: state.tabs.map((tab) => (tab.id === "chats" ? chat : tab)), front: id }
}

export function openTask(state: ProjectTabs, issueId: string): ProjectTabs {
  return withTasks(state, issueId)
}

export function taskTab(state: ProjectTabs, issueId: string): ProjectTabs {
  return ensure(state, { kind: "task", id: taskTabId(issueId), issueId })
}

export function backToList(state: ProjectTabs): ProjectTabs {
  return withTasks(state, null)
}

export function addNewTab(state: ProjectTabs, seq: number): ProjectTabs {
  const id = newTabId(seq)
  return { tabs: [...state.tabs, { kind: "new", id, query: "" }], front: id }
}

export function typeInNewTab(state: ProjectTabs, id: string, query: string): ProjectTabs {
  const at = state.tabs.findIndex((tab) => tab.id === id && tab.kind === "new")
  const tab = state.tabs[at]
  if (!tab || tab.kind !== "new" || tab.query === query) return state
  const tabs = [...state.tabs]
  tabs[at] = { ...tab, query }
  return { ...state, tabs }
}

function chosenTab(
  state: ProjectTabs,
  choice: Exclude<NewTabChoice, { kind: "lead" }>,
  seq: number,
): ProjectTab {
  switch (choice.kind) {
    case "tasks": {
      const tasks = state.tabs.find((tab) => tab.kind === "tasks")
      return {
        kind: "tasks",
        id: "tasks",
        page: tasks?.kind === "tasks" ? tasks.page : null,
      }
    }
    case "chats":
    case "artifacts":
    case "handoffs":
    case "workflows":
      return tabOfList(choice.kind)
    case "chat":
      return {
        kind: "chat",
        id: chatTabId(choice.sessionId),
        sessionId: choice.sessionId,
      }
    case "terminal":
      return {
        kind: "terminal",
        id: terminalTabId(choice.terminalId),
        terminalId: choice.terminalId,
      }
    case "browser":
      return { kind: "browser", id: browserTabId(seq), url: choice.url, title: null }
    case "view":
      return viewTabOf(choice.view)
  }
}

export function fromNewTab(
  state: ProjectTabs,
  id: string,
  choice: NewTabChoice,
  seq: number,
): ProjectTabs {
  const at = state.tabs.findIndex((tab) => tab.id === id)
  if (state.tabs[at]?.kind !== "new") return state
  if (choice.kind === "lead") return toLead(close(state, id))
  const tab = chosenTab(state, choice, seq)
  if (has(state, tab.id)) return select(close(state, id), tab.id)
  return { tabs: state.tabs.map((each, i) => (i === at ? tab : each)), front: tab.id }
}

export function addPage(
  state: ProjectTabs,
  url: string,
  seq: number,
  priv: boolean,
  origin?: string,
): ProjectTabs {
  return ensure(state, {
    kind: "browser",
    id: browserTabId(seq),
    url,
    title: null,
    ...(priv ? { private: true } : {}),
    ...(origin === undefined ? {} : { origin }),
  })
}

export function openBrowser(
  state: ProjectTabs,
  url: string,
  seq: number,
  priv = false,
  origin?: string,
): ProjectTabs {
  const existing = state.tabs.find(
    (tab) =>
      tab.kind === "browser" &&
      tab.url === url &&
      (tab.private === true) === priv &&
      tab.origin === origin,
  )
  if (existing) return select(state, existing.id)
  return select(addPage(state, url, seq, priv, origin), browserTabId(seq))
}

export type ArrivingTab =
  | { readonly kind: "page"; readonly url: string }
  | { readonly kind: "chat"; readonly sessionId: string }
  | { readonly kind: "artifact"; readonly artifact: OpenedArtifact }
  | { readonly kind: "view"; readonly view: AppView }
  | { readonly kind: "terminal"; readonly terminalId: string }
  | { readonly kind: "artifacts" }
  | { readonly kind: "chats" }

const viewTabOf = (view: AppView): ViewTab => ({
  ...view,
  kind: "view",
  id: viewTabId(view),
})

function artifactTabOf(artifact: OpenedArtifact): ArtifactTab {
  return {
    ...artifact,
    kind: "artifact",
    id: artifactTabId({
      gatewayId: artifact.gatewayId,
      artifactId: artifact.file.artifactId,
    }),
    choices: firstArtifactChoices,
    chat:
      artifact.sessionId === undefined
        ? { sessionId: null, shown: false, fate: "deleted" }
        : { sessionId: artifact.sessionId, shown: false, fate: null },
    gone: false,
  }
}

export function arrivingTab(tab: Exclude<ArrivingTab, { kind: "page" }>): ProjectTab {
  switch (tab.kind) {
    case "chat":
      return { kind: "chat", id: chatTabId(tab.sessionId), sessionId: tab.sessionId }
    case "artifact":
      return artifactTabOf(tab.artifact)
    case "view":
      return viewTabOf(tab.view)
    case "terminal":
      return {
        kind: "terminal",
        id: terminalTabId(tab.terminalId),
        terminalId: tab.terminalId,
      }
    case "artifacts":
    case "chats":
      return tabOfList(tab.kind)
  }
}

export function arrive(
  state: ProjectTabs,
  tab: ArrivingTab,
  seq: number,
  front: boolean,
  from: string | null = null,
): ProjectTabs {
  const passing = state.tabs.find((each) => each.id === from && each.kind === "new")
  if (passing) {
    const at = state.tabs.indexOf(passing)
    const before = close(state, passing.id)
    const after = arrive(before, tab, seq, front)
    const added = after.tabs.find((each) => !has(before, each.id))
    return added ? moveTab(after, added.id, at) : after
  }
  if (tab.kind === "page") {
    const opened = openBrowser(state, tab.url, seq)
    return front ? opened : { ...opened, front: state.front }
  }
  const arriving = arrivingTab(tab)
  const opened =
    arriving.kind === "view" && has(state, arriving.id)
      ? {
          ...state,
          tabs: state.tabs.map((each) => (each.id === arriving.id ? arriving : each)),
        }
      : ensure(state, arriving)
  return front ? select(opened, arriving.id) : opened
}

export type ListTab =
  "chats" | "artifacts" | "handoffs" | "history" | "bookmarks" | "workflows"

function tabOfList(list: ListTab): ProjectTab {
  switch (list) {
    case "chats":
      return { kind: list, id: list, peek: null }
    case "artifacts":
      return { kind: list, id: list }
    case "handoffs":
      return { kind: list, id: list }
    case "history":
      return { kind: list, id: list }
    case "workflows":
      return { kind: list, id: list }
    case "bookmarks":
      return { kind: list, id: list }
  }
}

export function openList(state: ProjectTabs, list: ListTab): ProjectTabs {
  return select(ensure(state, tabOfList(list)), list)
}

export function openArtifact(state: ProjectTabs, artifact: OpenedArtifact): ProjectTabs {
  const tab = artifactTabOf(artifact)
  const { id } = tab
  const front = frontTab(state)
  const passing = front?.kind === "new" || front?.kind === "artifacts" ? front.id : null
  if (has(state, id)) return select(passing ? close(state, passing) : state, id)
  return {
    tabs: passing
      ? state.tabs.map((each) => (each.id === passing ? tab : each))
      : [...state.tabs, tab],
    front: id,
  }
}

function withArtifact(
  state: ProjectTabs,
  id: string,
  next: (tab: ArtifactTab) => ArtifactTab,
): ProjectTabs {
  const at = state.tabs.find((tab) => tab.id === id)
  if (at?.kind !== "artifact") return state
  const tab = next(at)
  if (tab === at) return state
  return { ...state, tabs: state.tabs.map((each) => (each === at ? tab : each)) }
}

export function readArtifact(
  state: ProjectTabs,
  id: string,
  choices: Partial<ArtifactChoices>,
): ProjectTabs {
  return withArtifact(state, id, (tab) => ({
    ...tab,
    choices: { ...tab.choices, ...choices },
  }))
}

export function artifactSeen(
  state: ProjectTabs,
  id: string,
  file: FilePart,
): ProjectTabs {
  return withArtifact(state, id, (tab) =>
    tab.file.name === file.name &&
    tab.file.title === file.title &&
    tab.file.version === file.version &&
    tab.file.digest === file.digest
      ? tab
      : { ...tab, file },
  )
}

export function artifactGone(state: ProjectTabs, id: string): ProjectTabs {
  return withArtifact(state, id, (tab) => (tab.gone ? tab : { ...tab, gone: true }))
}

export function chatStanding(tab: ArtifactTab, held: boolean): ChatStanding {
  const { fate } = tab.chat
  if (held) return "there"
  if (fate === null) return "unknown"
  return fate === "deleted" || (fate === "missing" && hasNewChat(tab))
    ? "deleted"
    : "unlisted"
}

export function chatFateLearned(
  state: ProjectTabs,
  id: string,
  sessionId: string,
  fate: ChatFate,
): ProjectTabs {
  return withArtifact(state, id, (tab) =>
    tab.chat.sessionId !== sessionId || tab.chat.fate === fate
      ? tab
      : { ...tab, chat: { ...tab.chat, fate } },
  )
}

export function showArtifactChat(
  state: ProjectTabs,
  id: string,
  held: boolean,
  fresh: string,
): ProjectTabs {
  return withArtifact(state, id, (tab) => {
    if (tab.chat.shown) return tab
    const standing = chatStanding(tab, held)
    if (standing === "there") return { ...tab, chat: { ...tab.chat, shown: true } }
    return standing === "deleted" && !tab.gone
      ? { ...tab, chat: { sessionId: fresh, shown: true, fate: null } }
      : tab
  })
}

export function hideArtifactChat(state: ProjectTabs, id: string): ProjectTabs {
  return withArtifact(state, id, (tab) =>
    tab.chat.shown ? { ...tab, chat: { ...tab.chat, shown: false } } : tab,
  )
}

export function hasNewChat(tab: ArtifactTab): boolean {
  return tab.chat.sessionId !== null && tab.chat.sessionId !== tab.sessionId
}

export function browserMoved(
  state: ProjectTabs,
  id: string,
  url: string,
  title: string | null,
  cloud?: string,
): ProjectTabs {
  const at = state.tabs.find((tab) => tab.id === id)
  if (
    at?.kind !== "browser" ||
    (at.url === url && at.title === title && at.cloud === cloud)
  )
    return state
  const { cloud: _was, ...rest } = at
  const next = { ...rest, url, title, ...(cloud === undefined ? {} : { cloud }) }
  return { ...state, tabs: state.tabs.map((tab) => (tab.id === id ? next : tab)) }
}

export function browserPrivacy(
  state: ProjectTabs,
  id: string,
  priv: boolean,
): ProjectTabs {
  const at = state.tabs.find((tab) => tab.id === id)
  if (at?.kind !== "browser" || (at.private === true) === priv) return state
  const { private: _was, cloud: _private, ...rest } = at
  const next = priv ? { ...at, private: true } : { ...rest, url: "", title: null }
  return { ...state, tabs: state.tabs.map((tab) => (tab.id === id ? next : tab)) }
}

export function close(state: ProjectTabs, id: string): ProjectTabs {
  if (!has(state, id)) return state
  return {
    tabs: state.tabs.filter((tab) => tab.id !== id),
    front: state.front === id ? neighbourOf(state.tabs, id) : state.front,
  }
}

export function handOn(state: ProjectTabs, id: string, to: ProjectTab): ProjectTabs {
  if (id === to.id) return select(state, id)
  if (has(state, to.id)) return select(close(state, id), to.id)
  if (!has(state, id)) return select(ensure(state, to), to.id)
  return { tabs: state.tabs.map((tab) => (tab.id === id ? to : tab)), front: to.id }
}

export function followChat(state: ProjectTabs, sessionId: string): ProjectTabs {
  const id = chatTabId(sessionId)
  const next = ensure(state, { kind: "chat", id, sessionId })
  return next.front === id ? next : { ...next, front: id }
}

export function dropSession(state: ProjectTabs, sessionId: string): ProjectTabs {
  const closed = close(state, chatTabId(sessionId))
  if (!chatSessions(closed).includes(sessionId)) return closed
  return {
    ...closed,
    tabs: closed.tabs.map((tab) =>
      tab.kind === "chats" && tab.peek === sessionId
        ? { ...tab, peek: null }
        : tab.kind === "artifact" && tab.chat.sessionId === sessionId
          ? { ...tab, chat: { ...tab.chat, shown: false, fate: null } }
          : tab,
    ),
  }
}

export function renameSession(state: ProjectTabs, from: string, to: string): ProjectTabs {
  const id = chatTabId(from)
  const besideOne = state.tabs.some(
    (tab) => tab.kind === "artifact" && tab.chat.sessionId === from,
  )
  const beside = besideOne
    ? {
        ...state,
        tabs: state.tabs.map((tab) =>
          tab.kind === "artifact" && tab.chat.sessionId === from
            ? { ...tab, chat: { ...tab.chat, sessionId: to } }
            : tab,
        ),
      }
    : state
  if (!has(beside, id) || has(beside, chatTabId(to))) return beside
  return {
    tabs: beside.tabs.map((tab) =>
      tab.id === id ? { kind: "chat", id: chatTabId(to), sessionId: to } : tab,
    ),
    front: beside.front === id ? chatTabId(to) : beside.front,
  }
}

export function chatSessions(state: ProjectTabs): readonly string[] {
  return state.tabs.flatMap((tab) =>
    tab.kind === "chat"
      ? [tab.sessionId]
      : tab.kind === "chats" && tab.peek
        ? [tab.peek]
        : tab.kind === "artifact" && tab.chat.shown && tab.chat.sessionId !== null
          ? [tab.chat.sessionId]
          : [],
  )
}

export function followTerminal(state: ProjectTabs, terminalId: string): ProjectTabs {
  const id = terminalTabId(terminalId)
  const next = ensure(state, { kind: "terminal", id, terminalId })
  return next.front === id ? next : { ...next, front: id }
}

export function dropTerminal(state: ProjectTabs, terminalId: string): ProjectTabs {
  return close(state, terminalTabId(terminalId))
}

export function terminalTabs(state: ProjectTabs): readonly string[] {
  return state.tabs.flatMap((tab) => (tab.kind === "terminal" ? [tab.terminalId] : []))
}

export function portable(tab: ProjectTab): boolean {
  return tab.kind === "browser" || tab.kind === "chat" || tab.kind === "terminal"
}

export function borrowsPanes(tab: ProjectTab | null | undefined): boolean {
  return tab?.kind === "chats" || tab?.kind === "artifact"
}
