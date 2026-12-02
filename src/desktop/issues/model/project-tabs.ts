export const leadTab = "lead"

export type ProjectTab =
  | { readonly kind: "tasks"; readonly id: "tasks"; readonly page: string | null }
  | { readonly kind: "task"; readonly id: string; readonly issueId: string }
  | { readonly kind: "chats"; readonly id: "chats"; readonly peek: string | null }
  | { readonly kind: "chat"; readonly id: string; readonly sessionId: string }
  | {
      readonly kind: "browser"
      readonly id: string
      readonly url: string
      readonly title: string | null
    }

export interface ProjectTabs {
  readonly tabs: readonly ProjectTab[]
  readonly front: string
}

export const noTabs: ProjectTabs = { tabs: [], front: leadTab }

export const taskTabId = (issueId: string) => `task:${issueId}`
export const chatTabId = (sessionId: string) => `chat:${sessionId}`
export const browserTabId = (seq: number) => `web:${seq}`

export function frontTab(state: ProjectTabs): ProjectTab | null {
  return state.tabs.find((tab) => tab.id === state.front) ?? null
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

export function toLead(state: ProjectTabs): ProjectTabs {
  return select(state, leadTab)
}

export function addTasks(state: ProjectTabs): ProjectTabs {
  const tasks = state.tabs.find((tab) => tab.kind === "tasks")
  return withTasks(state, tasks?.kind === "tasks" ? tasks.page : null)
}

export function addChats(state: ProjectTabs): ProjectTabs {
  const next = ensure(state, { kind: "chats", id: "chats", peek: null })
  return next.front === "chats" ? next : { ...next, front: "chats" }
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

export function addBrowser(state: ProjectTabs, seq: number, url: string): ProjectTabs {
  const id = browserTabId(seq)
  return { tabs: [...state.tabs, { kind: "browser", id, url, title: null }], front: id }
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
