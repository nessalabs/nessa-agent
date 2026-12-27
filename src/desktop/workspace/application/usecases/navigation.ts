import { byRecency } from "../../model/workspace-index"
import { focusedPane } from "../../../split-panes/model/pane-layout"
import type { PaneRoom } from "../../../split-panes/model/pane-sizing"
import { chosen, fitted } from "../../../model/side-column"
import {
  clampColumn,
  foldToFit,
  sessionListLimits,
  sidebarLimits,
} from "../../model/window-fit"
import {
  channelOf,
  draftOf,
  sessionIn,
  keepShownFailures,
  listedSessions,
  sameContent,
  sessionOf,
  toggled,
  windowWidget,
  type ContentView,
  type WorkspaceState,
} from "../workspace-state"
import { closePane, createDraft, openBeside, openSession } from "./panes"

export function showContent(
  state: WorkspaceState,
  { content }: { content: ContentView },
): WorkspaceState {
  return sameContent(state.content, content)
    ? state
    : keepShownFailures({ ...state, content })
}

export function navigated(state: WorkspaceState): WorkspaceState {
  return showContent(state, { content: "panes" })
}

export function closeInFront(
  state: WorkspaceState,
  { draftId }: { draftId?: string },
): WorkspaceState {
  if (windowWidget(state.content)) return navigated(state)
  if (!state.panes) return state
  return closePane(state, { pane: state.panes.focused, draftId })
}

export function selectChannel(
  state: WorkspaceState,
  { channelId }: { channelId: string },
): WorkspaceState {
  if (!channelOf(state, channelId)) return state
  return toggleSessionList(
    { ...state, view: { channelId }, channelCreation: null },
    { open: true },
  )
}

export function projectChosen(now: WorkspaceState, before: WorkspaceState): boolean {
  const was = before.view.channelId
  return now.view.channelId !== was && channelOf(now, was) !== undefined
}

export function chatInFrontWent(now: WorkspaceState, before: WorkspaceState): boolean {
  const held = before.panes && sessionIn(focusedPane(before.panes))
  return (
    held != null &&
    Object.hasOwn(before.sessions, held) &&
    !Object.hasOwn(now.sessions, held)
  )
}

export function openChannel(
  state: WorkspaceState,
  {
    channelId,
    beside = false,
    draftId,
    room,
  }: { channelId: string; beside?: boolean; draftId?: string; room?: PaneRoom },
): WorkspaceState {
  const channel = channelOf(state, channelId)
  if (!channel) return state
  const disclosed = setChannelOpen(
    { ...state, view: { channelId }, channelCreation: null },
    channelId,
    true,
  )
  const off = channel.coordinatorOn === false
  const main = off ? undefined : channel.coordinatorConversationId
  const latest = main
    ? listedSessions(state).find((session) => session.id === main)
    : listedSessions(state)
        .filter(
          (session) =>
            session.channelId === channelId &&
            !(off && session.id === channel.coordinatorConversationId),
        )
        .sort(byRecency)[0]
  if (latest)
    return beside
      ? openBeside(disclosed, { sessionId: latest.id, room })
      : openSession(disclosed, { sessionId: latest.id })
  if (main && draftOf(state, main))
    return beside
      ? openBeside(disclosed, { sessionId: main, room })
      : openSession(disclosed, { sessionId: main })
  if (!draftId) return disclosed
  return createDraft(disclosed, {
    draftId: main ?? draftId,
    channelId,
    beside: beside ? "right" : undefined,
    room,
  })
}

export function revealSession(
  state: WorkspaceState,
  { sessionId }: { sessionId: string },
): WorkspaceState {
  const session = sessionOf(state, sessionId)
  const channel = session && channelOf(state, session.channelId)
  if (!session || !channel) return state
  return setChannelOpen(
    {
      ...toggleSidebar(state, { open: true }),
      view: { channelId: channel.id },
      tree: {
        ...state.tree,
        collapsedSections: toggled(
          state.tree.collapsedSections,
          channel.sectionId,
          false,
        ),
      },
    },
    channel.id,
    true,
  )
}

export function toggleSection(
  state: WorkspaceState,
  { sectionId }: { sectionId: string },
): WorkspaceState {
  const collapsed = state.tree.collapsedSections.includes(sectionId)
  return {
    ...state,
    tree: {
      ...state.tree,
      collapsedSections: toggled(state.tree.collapsedSections, sectionId, !collapsed),
    },
  }
}

export function toggleChatContextSection(
  state: WorkspaceState,
  { sectionId }: { sectionId: string },
): WorkspaceState {
  const folded = state.tree.chatContextFolded.includes(sectionId)
  return {
    ...state,
    tree: {
      ...state.tree,
      chatContextFolded: toggled(state.tree.chatContextFolded, sectionId, !folded),
    },
  }
}

function setChannelOpen(
  state: WorkspaceState,
  channelId: string,
  open: boolean,
): WorkspaceState {
  const expandedChannels = toggled(state.tree.expandedChannels, channelId, open)
  if (expandedChannels === state.tree.expandedChannels) return state
  return { ...state, tree: { ...state.tree, expandedChannels } }
}

export function toggleChannel(
  state: WorkspaceState,
  { channelId, open }: { channelId: string; open?: boolean },
): WorkspaceState {
  return setChannelOpen(
    state,
    channelId,
    open ?? !state.tree.expandedChannels.includes(channelId),
  )
}

export function toggleShowAll(
  state: WorkspaceState,
  { channelId }: { channelId: string },
): WorkspaceState {
  const all = state.tree.showAllChannels.includes(channelId)
  return {
    ...state,
    tree: {
      ...state.tree,
      showAllChannels: toggled(state.tree.showAllChannels, channelId, !all),
    },
  }
}

export function toggleSidebar(
  state: WorkspaceState,
  { open }: { open?: boolean } = {},
): WorkspaceState {
  const sidebar = chosen(state.chrome.sidebar, open)
  if (sidebar === state.chrome.sidebar) return state
  return { ...state, chrome: { ...state.chrome, sidebar } }
}

export function toggleSessionList(
  state: WorkspaceState,
  { open }: { open?: boolean } = {},
): WorkspaceState {
  const sessionList = chosen(state.chrome.sessionList, open)
  if (sessionList === state.chrome.sessionList) return state
  return { ...state, chrome: { ...state.chrome, sessionList } }
}

export function searchList(
  state: WorkspaceState,
  { query }: { query: string },
): WorkspaceState {
  if ((state.view.query ?? "") === query) return state
  return { ...state, view: { ...state.view, query } }
}

export function resizeSidebar(
  state: WorkspaceState,
  { width }: { width: number },
): WorkspaceState {
  const sidebarWidth = clampColumn(width, sidebarLimits)
  if (sidebarWidth === state.chrome.sidebarWidth) return state
  return { ...state, chrome: { ...state.chrome, sidebarWidth } }
}

export function resizeSessionList(
  state: WorkspaceState,
  { width }: { width: number },
): WorkspaceState {
  const sessionListWidth = clampColumn(width, sessionListLimits)
  if (sessionListWidth === state.chrome.sessionListWidth) return state
  return { ...state, chrome: { ...state.chrome, sessionListWidth } }
}

export function fitToWindow(
  state: WorkspaceState,
  {
    windowWidth,
    sidebarWidth,
    sessionListWidth: drawnListWidth,
    page = false,
  }: {
    windowWidth: number
    sidebarWidth: number
    sessionListWidth: number
    page?: boolean
  },
): WorkspaceState {
  const columns = page ? 1 : (state.panes?.columns.length ?? 1)
  const sessionListWidth = page ? 0 : drawnListWidth
  const hasList = sessionListWidth > 0
  const room = foldToFit(
    {
      sidebarOpen: state.chrome.sidebar.open,
      sessionListOpen: hasList && state.chrome.sessionList.open,
      sidebarWidth,
      sessionListWidth,
    },
    windowWidth,
    columns,
  )
  const sidebar = fitted(state.chrome.sidebar, room.sidebarOpen)
  const sessionList = hasList
    ? fitted(state.chrome.sessionList, room.sessionListOpen)
    : state.chrome.sessionList
  if (sidebar === state.chrome.sidebar && sessionList === state.chrome.sessionList)
    return state
  return { ...state, chrome: { ...state.chrome, sidebar, sessionList } }
}
