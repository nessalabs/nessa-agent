/**
 * Finding one's way: choosing what the session list shows, opening a channel
 * from the sidebar, folding and unfolding the sidebar's parts, and the side
 * columns themselves.
 */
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

/**
 * Shows the panes, the Agents overview or a widget in the content region.
 * Asking for the one already shown leaves it — a widget compared by value
 * (`sameContent`): the sidebar's Agents entry is a place to go, like a
 * channel, not a switch. A widget asked for over another replaces it.
 */
export function showContent(
  state: WorkspaceState,
  { content }: { content: ContentView },
): WorkspaceState {
  return sameContent(state.content, content)
    ? state
    : keepShownFailures({ ...state, content })
}

/**
 * Going somewhere — a session, a channel, a new session,
 * another pane — or changing the panes — closing, moving, evening them out —
 * is going to the panes: the one rule every way there follows, applied by
 * the store to each of them (`adapters/store/slice.ts`). The panes stay laid
 * out under the overview, so a change asked for while it is open is measured
 * against the room they really have.
 */
export function navigated(state: WorkspaceState): WorkspaceState {
  return showContent(state, { content: "panes" })
}

/**
 * Closing what is in front (⌘W): a widget over the panes goes, back to the
 * panes, and no pane beneath it closes; otherwise — over the panes, or over
 * the overview (ADR 238) — the focused pane closes (`closePane`, `draftId`
 * for the last).
 */
export function closeInFront(
  state: WorkspaceState,
  { draftId }: { draftId?: string },
): WorkspaceState {
  if (windowWidget(state.content)) return navigated(state)
  if (!state.panes) return state
  return closePane(state, { pane: state.panes.focused, draftId })
}

/**
 * Shows a channel's sessions in the list. Choosing a channel is asking to
 * see its sessions, so a list the person hid, or the window folded, is
 * shown again (`toggleSessionList`); they can hide it once more. The panes
 * are left as they are.
 */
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

/**
 * Whether the person chose another project between two states: the chosen
 * one changed while the one before is still listed. When the index drops
 * the chosen project (a cloud disconnected, a project deleted elsewhere),
 * the window falls back to another by itself (`indexLoaded`); nobody asked
 * for that one.
 */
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

/**
 * Opens a channel from the sidebar that lists sessions inline, in place or
 * beside: its coordinator's chat while that is on, begun or not; otherwise
 * its newest session, or a new session's home when it has none.
 */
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
  // Off, its coordinator's chat stays in the channel, but the channel never
  // opens at it: its newest other chat, or a new one.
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
  // A coordinator's chat not yet begun may be a draft already, shown in
  // another pane or kept for what was typed in it: that one opens.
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

/** Brings a session into view in the sidebar: open, its section and channel unfolded. */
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

/** Folds Chat context's section `sectionId`, or unfolds it, in every chat. */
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

/** Discloses a channel's sessions, or folds them; `open` says which, else it flips. */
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

/**
 * The person shows or hides the sidebar — `open`, else the other of what is
 * drawn. Their choice, so a fold the window made for room lifts with it.
 */
export function toggleSidebar(
  state: WorkspaceState,
  { open }: { open?: boolean } = {},
): WorkspaceState {
  const sidebar = chosen(state.chrome.sidebar, open)
  if (sidebar === state.chrome.sidebar) return state
  return { ...state, chrome: { ...state.chrome, sidebar } }
}

/** The person shows or hides the session list, as `toggleSidebar` does the sidebar. */
export function toggleSessionList(
  state: WorkspaceState,
  { open }: { open?: boolean } = {},
): WorkspaceState {
  const sessionList = chosen(state.chrome.sessionList, open)
  if (sessionList === state.chrome.sessionList) return state
  return { ...state, chrome: { ...state.chrome, sessionList } }
}

/** What the session list's search asks for, in the channel it lists. */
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

/**
 * Folds, for room, the side columns the person has open that a window this
 * wide cannot afford beside the panes — and lifts a fold once the room is
 * back, so a column the window folded returns on its own. What the person
 * chose is left as it is. Run when the window's width or the number of pane
 * columns changes, and when a page (Places, Shared with you) opens or
 * closes (`ColumnFit`). The widths are the ones drawn, which the layout
 * measured; a layout without a session list passes zero for it.
 *
 * A page (Places, Shared with you) is fitted as what it draws: the sidebar
 * beside one page, with no session list and no panes.
 */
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
  // What fits is asked of the columns the person has open.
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
  // A layout without the list leaves its fold as it was.
  const sessionList = hasList
    ? fitted(state.chrome.sessionList, room.sessionListOpen)
    : state.chrome.sessionList
  if (sidebar === state.chrome.sidebar && sessionList === state.chrome.sessionList)
    return state
  return { ...state, chrome: { ...state.chrome, sidebar, sessionList } }
}
