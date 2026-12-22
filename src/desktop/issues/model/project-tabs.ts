export const leadTab = "lead"

export type ProjectTab =
  | { readonly kind: "tasks"; readonly id: "tasks"; readonly page: string | null }
  | { readonly kind: "task"; readonly id: string; readonly issueId: string }
  | { readonly kind: "chats"; readonly id: "chats"; readonly peek: string | null }
  | { readonly kind: "artifacts"; readonly id: "artifacts" }
  | { readonly kind: "history"; readonly id: "history" }
  | { readonly kind: "chat"; readonly id: string; readonly sessionId: string }
  | { readonly kind: "terminal"; readonly id: string; readonly terminalId: string }
  | BrowserTab
  | { readonly kind: "new"; readonly id: string; readonly query: string }

export interface BrowserTab {
  readonly kind: "browser"
  readonly id: string
  readonly url: string
  readonly title: string | null
  readonly private?: boolean
  readonly origin?: string
}

export type NewTabChoice =
  | { readonly kind: "lead" }
  | { readonly kind: "tasks" }
  | { readonly kind: "chats" }
  | { readonly kind: "artifacts" }
  | { readonly kind: "chat"; readonly sessionId: string }
  | { readonly kind: "terminal"; readonly terminalId: string }
  | { readonly kind: "browser"; readonly url: string }

export interface ProjectTabs {
  readonly tabs: readonly ProjectTab[]
  readonly front: string
}

export const noTabs: ProjectTabs = { tabs: [], front: leadTab }

export const taskTabId = (issueId: string) => `task:${issueId}`
export const chatTabId = (sessionId: string) => `chat:${sessionId}`
export const terminalTabId = (terminalId: string) => `terminal:${terminalId}`
export const browserTabId = (seq: number) => `web:${seq}`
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
      return { kind: "chats", id: "chats", peek: null }
    case "artifacts":
      return { kind: "artifacts", id: "artifacts" }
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

export function arrive(
  state: ProjectTabs,
  tab: ArrivingTab,
  seq: number,
  front: boolean,
): ProjectTabs {
  if (tab.kind === "page") {
    const opened = openBrowser(state, tab.url, seq)
    return front ? opened : { ...opened, front: state.front }
  }
  const id = chatTabId(tab.sessionId)
  const opened = ensure(state, { kind: "chat", id, sessionId: tab.sessionId })
  return front ? select(opened, id) : opened
}

export function openHistory(state: ProjectTabs): ProjectTabs {
  return select(ensure(state, { kind: "history", id: "history" }), "history")
}

export function browserMoved(
  state: ProjectTabs,
  id: string,
  url: string,
  title: string | null,
): ProjectTabs {
  const at = state.tabs.find((tab) => tab.id === id)
  if (at?.kind !== "browser" || (at.url === url && at.title === title)) return state
  return {
    ...state,
    tabs: state.tabs.map((tab) => (tab.id === id ? { ...at, url, title } : tab)),
  }
}

export function browserPrivacy(
  state: ProjectTabs,
  id: string,
  priv: boolean,
): ProjectTabs {
  const at = state.tabs.find((tab) => tab.id === id)
  if (at?.kind !== "browser" || (at.private === true) === priv) return state
  const { private: _was, ...rest } = at
  const next = priv ? { ...rest, private: true } : rest
  return { ...state, tabs: state.tabs.map((tab) => (tab.id === id ? next : tab)) }
}

export function close(state: ProjectTabs, id: string): ProjectTabs {
  if (!has(state, id)) return state
  return {
    tabs: state.tabs.filter((tab) => tab.id !== id),
    front: state.front === id ? neighbourOf(state.tabs, id) : state.front,
  }
}

export function followChat(state: ProjectTabs, sessionId: string): ProjectTabs {
  const id = chatTabId(sessionId)
  const next = ensure(state, { kind: "chat", id, sessionId })
  return next.front === id ? next : { ...next, front: id }
}

export function dropSession(state: ProjectTabs, sessionId: string): ProjectTabs {
  const closed = close(state, chatTabId(sessionId))
  if (chatsPeek(closed) !== sessionId) return closed
  return {
    ...closed,
    tabs: closed.tabs.map((tab) => (tab.kind === "chats" ? { ...tab, peek: null } : tab)),
  }
}

export function renameSession(state: ProjectTabs, from: string, to: string): ProjectTabs {
  const id = chatTabId(from)
  if (!has(state, id) || has(state, chatTabId(to))) return state
  return {
    tabs: state.tabs.map((tab) =>
      tab.id === id ? { kind: "chat", id: chatTabId(to), sessionId: to } : tab,
    ),
    front: state.front === id ? chatTabId(to) : state.front,
  }
}

export function chatSessions(state: ProjectTabs): readonly string[] {
  return state.tabs.flatMap((tab) =>
    tab.kind === "chat"
      ? [tab.sessionId]
      : tab.kind === "chats" && tab.peek
        ? [tab.peek]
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
